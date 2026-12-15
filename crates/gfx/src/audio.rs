//! Sounds: load a WAV or Ogg Vorbis file's bytes, play it (once or looped), change its loudness,
//! stop it. A sound can play several times at once; stopping and loudness reach all of them
//! (the behaviour of macroquad's mixer, which the engine's `audio.rs` was written for).
//!
//! The mixer is kira's. The sound device is opened with the first sound that is loaded; without
//! one (or when it can't be opened) sounds load and stay silent.
//!
//! A sound is either decoded whole ([`load_sound_from_bytes`]: short effects, ready to play
//! without a delay) or streamed ([`stream_sound_from_bytes`]: music and other long sounds, which
//! keep only their file's bytes and are decoded a little ahead of what is heard, by kira on a
//! thread of each playing; loops repeat to the frame, the same as a decoded one).

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::sound::{FromFileError, PlaybackState};
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Tween};

use crate::Error;

/// What a sound plays from.
enum Data {
    /// Decoded whole: a frame two `f32`s.
    Decoded(Box<StaticSoundData>),
    /// The file's bytes, decoded while it plays.
    Streamed(Arc<[u8]>),
}

/// One playing of a sound.
enum Playing {
    Decoded(StaticSoundHandle),
    Streamed(StreamingSoundHandle<FromFileError>),
}

impl Playing {
    fn state(&self) -> PlaybackState {
        match self {
            Playing::Decoded(h) => h.state(),
            Playing::Streamed(h) => h.state(),
        }
    }

    fn stop(&mut self) {
        match self {
            Playing::Decoded(h) => h.stop(Tween::default()),
            Playing::Streamed(h) => h.stop(Tween::default()),
        }
    }

    fn set_volume(&mut self, volume: Decibels) {
        match self {
            Playing::Decoded(h) => h.set_volume(volume, Tween::default()),
            Playing::Streamed(h) => h.set_volume(volume, Tween::default()),
        }
    }

    /// Whether it still plays; a streamed one's decoding errors (a file damaged past its
    /// headers) are said here.
    fn alive(&mut self) -> bool {
        if let Playing::Streamed(h) = self {
            while let Some(e) = h.pop_error() {
                crate::logging::write("warn", &format!("[audio] a streamed sound: {e}"));
            }
        }
        self.state() != PlaybackState::Stopped
    }
}

struct Entry {
    data: Data,
    playing: Vec<Playing>,
    /// The part a loop repeats (seconds from the start; `None` = to the end); `None` = all of it.
    region: Option<(f64, Option<f64>)>,
}

struct Mixer {
    /// `None`: no sound device.
    manager: Option<AudioManager<DefaultBackend>>,
    sounds: HashMap<u64, Entry>,
}

static MIXER: Mutex<Option<Mixer>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);

fn with_mixer<R>(f: impl FnOnce(&mut Mixer) -> R) -> R {
    let mut m = MIXER.lock().unwrap_or_else(|e| e.into_inner());
    let mixer = m.get_or_insert_with(|| Mixer { manager: open_device(), sounds: HashMap::new() });
    f(mixer)
}

/// Opens the sound device. (One that panics while it is opened counts as none.)
fn open_device() -> Option<AudioManager<DefaultBackend>> {
    std::panic::catch_unwind(|| AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())).ok().and_then(|r| r.map_err(|e| crate::logging::write("warn", &format!("[audio] no sound device: {e}"))).ok())
}

struct Handle(u64);

impl Drop for Handle {
    fn drop(&mut self) {
        if let Ok(mut m) = MIXER.lock() {
            if let Some(mixer) = m.as_mut() {
                if let Some(mut e) = mixer.sounds.remove(&self.0) {
                    for h in &mut e.playing {
                        h.stop();
                    }
                }
            }
        }
    }
}

/// A loaded sound. Clones are the same sound; it is freed (and stops) with the last one.
#[derive(Clone)]
pub struct Sound(Arc<Handle>);

impl std::fmt::Debug for Sound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sound(#{})", self.0 .0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlaySoundParams {
    pub looped: bool,
    /// 0 = silent, 1 = as recorded.
    pub volume: f32,
}

impl Default for PlaySoundParams {
    fn default() -> PlaySoundParams {
        PlaySoundParams { looped: false, volume: 1.0 }
    }
}

/// Loudness as kira counts it: decibels, with everything below a thousandth silent.
fn decibels(volume: f32) -> Decibels {
    if volume <= 0.001 {
        Decibels::SILENCE
    } else {
        Decibels(20.0 * volume.log10())
    }
}

/// Decodes a sound file's bytes (WAV or Ogg Vorbis) whole. Ready at once; a future because the
/// engine awaits it.
pub async fn load_sound_from_bytes(data: &[u8]) -> Result<Sound, Error> {
    let decoded = StaticSoundData::from_cursor(Cursor::new(data.to_vec())).map_err(|e| Error::File(format!("sound: {e}")))?;
    Ok(add(Data::Decoded(Box::new(decoded))))
}

/// A sound streamed from a file's bytes (WAV or Ogg Vorbis): only the bytes are held, and each
/// playing decodes them a little ahead of what is heard. The headers are read here (well under a
/// millisecond), so a file that can't be opened says so now.
pub fn stream_sound_from_bytes(data: Vec<u8>) -> Result<Sound, Error> {
    let bytes: Arc<[u8]> = data.into();
    StreamingSoundData::from_cursor(Cursor::new(bytes.clone())).map_err(|e| Error::File(format!("sound: {e}")))?;
    Ok(add(Data::Streamed(bytes)))
}

fn add(data: Data) -> Sound {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    with_mixer(|m| m.sounds.insert(id, Entry { data, playing: Vec::new(), region: None }));
    Sound(Arc::new(Handle(id)))
}

/// What the mixer holds, for `RUSTPG_PERF`'s memory lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// Sounds decoded whole and the bytes of their samples (a frame two `f32`s; samples shared by
    /// sounds counted once).
    pub decoded: usize,
    pub decoded_bytes: usize,
    /// Sounds streamed and the bytes of their files.
    pub streamed: usize,
    pub streamed_bytes: usize,
}

/// What the loaded sounds hold. The mixer's own buffers (and a streamed sound's few frames decoded
/// ahead while it plays) are not counted.
pub fn sounds_held() -> Held {
    let m = MIXER.lock().unwrap_or_else(|e| e.into_inner());
    let Some(m) = m.as_ref() else { return Held::default() };
    let mut seen = std::collections::HashSet::new();
    let mut held = Held::default();
    for e in m.sounds.values() {
        match &e.data {
            Data::Decoded(d) => {
                held.decoded += 1;
                if seen.insert(d.frames.as_ptr() as usize) {
                    held.decoded_bytes += std::mem::size_of_val(&d.frames[..]);
                }
            }
            Data::Streamed(b) => {
                held.streamed += 1;
                if seen.insert(b.as_ptr() as usize) {
                    held.streamed_bytes += b.len();
                }
            }
        }
    }
    held
}

/// Starts the sound (again, beside the times it already plays).
pub fn play_sound(sound: &Sound, params: PlaySoundParams) {
    play_id(sound.0 .0, params);
}

fn play_id(id: u64, params: PlaySoundParams) {
    with_mixer(|m| {
        let (Some(manager), Some(e)) = (m.manager.as_mut(), m.sounds.get_mut(&id)) else { return };
        e.playing.retain_mut(Playing::alive);
        let volume = decibels(params.volume);
        // (The part a loop repeats: the same for both kinds.)
        let region = params.looped.then_some(match e.region {
            Some((from, Some(to))) if to > from => (from, Some(to)),
            Some((from, _)) => (from, None),
            None => (0.0, None),
        });
        let started = match &e.data {
            Data::Decoded(d) => {
                let data = d.volume(volume);
                let data = match region {
                    Some((from, Some(to))) => data.loop_region(from..to),
                    Some((from, None)) => data.loop_region(from..),
                    None => data,
                };
                manager.play(data).map(Playing::Decoded).map_err(|e| e.to_string())
            }
            Data::Streamed(bytes) => match StreamingSoundData::from_cursor(Cursor::new(bytes.clone())) {
                Ok(data) => {
                    let data = data.volume(volume);
                    let data = match region {
                        Some((from, Some(to))) => data.loop_region(from..to),
                        Some((from, None)) => data.loop_region(from..),
                        None => data,
                    };
                    manager.play(data).map(Playing::Streamed).map_err(|e| e.to_string())
                }
                Err(e) => Err(e.to_string()),
            },
        };
        match started {
            Ok(h) => e.playing.push(h),
            Err(err) => crate::logging::write("warn", &format!("[audio] {err}")),
        }
    });
}

/// Whether the sound is heard now (some playing of it not stopped). Opens no sound device.
pub fn is_playing(sound: &Sound) -> bool {
    let mut m = MIXER.lock().unwrap_or_else(|e| e.into_inner());
    m.as_mut().and_then(|mixer| mixer.sounds.get_mut(&sound.0 .0)).is_some_and(|e| {
        e.playing.retain_mut(Playing::alive);
        !e.playing.is_empty()
    })
}

/// The part of the sound a loop repeats: from `from` seconds to `to` (`None` = the end); what
/// comes before `from` plays once, as an intro. `from` 0 and no `to` = all of it. Loops
/// started from then on take it.
pub fn set_loop_region(sound: &Sound, from: f64, to: Option<f64>) {
    with_mixer(|m| {
        let Some(e) = m.sounds.get_mut(&sound.0 .0) else { return };
        let region = (from > 0.0 || to.is_some()).then_some((from.max(0.0), to));
        if e.region == region {
            return;
        }
        e.region = region;
    });
}

/// Stops every playing of the sound.
pub fn stop_sound(sound: &Sound) {
    with_mixer(|m| {
        if let Some(e) = m.sounds.get_mut(&sound.0 .0) {
            for mut h in e.playing.drain(..) {
                h.stop();
            }
        }
    });
}

/// How many playings of sounds are heard now (a loop counts while it repeats; one stopping
/// doesn't): what a script checks to know that everything is silent. Opens no sound device.
pub fn playing() -> usize {
    let m = MIXER.lock().unwrap_or_else(|e| e.into_inner());
    m.as_ref().map_or(0, |mixer| mixer.sounds.values().map(|e| e.playing.iter().filter(|h| matches!(h.state(), PlaybackState::Playing | PlaybackState::Resuming)).count()).sum())
}

/// Sets the loudness of every playing of the sound.
pub fn set_sound_volume(sound: &Sound, volume: f32) {
    with_mixer(|m| {
        if let Some(e) = m.sounds.get_mut(&sound.0 .0) {
            for h in &mut e.playing {
                h.set_volume(decibels(volume));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::backend::{Backend, Renderer};

    type Slot = Arc<Mutex<Option<Renderer>>>;

    /// A sound device of the test's own: the mixer's output is read back instead of heard.
    struct Capture(Slot);

    impl Backend for Capture {
        type Settings = Slot;
        type Error = ();

        fn setup(slot: Slot, _: usize) -> Result<(Self, u32), ()> {
            Ok((Capture(slot), 44_100))
        }

        fn start(&mut self, r: Renderer) -> Result<(), ()> {
            *self.0.lock().unwrap() = Some(r);
            Ok(())
        }
    }

    /// A stereo tone as a 16-bit WAV: `frames` long at 44.1 kHz.
    fn tone_wav(frames: usize) -> Vec<u8> {
        let data_len = (frames * 4) as u32;
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&44_100u32.to_le_bytes());
        out.extend_from_slice(&(44_100u32 * 4).to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for i in 0..frames {
            let t = i as f32 / 44_100.0;
            for v in [(t * 440.0 * std::f32::consts::TAU).sin() * 0.5, (t * 330.0 * std::f32::consts::TAU).sin() * 0.25] {
                out.extend_from_slice(&((v * i16::MAX as f32) as i16).to_le_bytes());
            }
        }
        out
    }

    /// `seconds` of the mixer's output with the file looped over `region` (seconds), decoded whole
    /// or streamed.
    fn mixed(bytes: &[u8], region: (f64, f64), streamed: bool, seconds: f64) -> Vec<f32> {
        let slot: Slot = Default::default();
        let mut m = AudioManager::<Capture>::new(AudioManagerSettings { backend_settings: slot.clone(), ..AudioManagerSettings::default() }).unwrap();
        if streamed {
            let data: Arc<[u8]> = bytes.into();
            m.play(StreamingSoundData::from_cursor(Cursor::new(data)).unwrap().loop_region(region.0..region.1)).unwrap();
        } else {
            m.play(StaticSoundData::from_cursor(Cursor::new(bytes.to_vec())).unwrap().loop_region(region.0..region.1)).unwrap();
        }
        let mut r = slot.lock().unwrap().take().unwrap();
        let mut out = vec![0.0f32; (seconds * 44_100.0) as usize * 2];
        for c in out.chunks_mut(512) {
            if streamed {
                // (The stream's thread decodes ahead; a real device asks as slowly, 11.6 ms for these
                // 512 frames.)
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            r.on_start_processing();
            r.process(c, 2);
        }
        out
    }

    #[test]
    fn a_streamed_loop_plays_the_same_frames_as_a_decoded_one() {
        // Three seconds looped from 0.5 s to 2.25 s: an intro, then the loop repeated four times.
        let wav = tone_wav(44_100 * 3);
        // Frames that differ between the two (a stream whose thread fell behind, the machine busy
        // with other tests, plays silence for a moment: up to three tries).
        let differ = |bytes: &[u8], region: (f64, f64), seconds: f64| {
            let a = mixed(bytes, region, false, seconds);
            assert!(a.iter().any(|v| v.abs() > 0.01), "something was heard");
            (0..3).map(|_| mixed(bytes, region, true, seconds).iter().zip(&a).filter(|(x, y)| (*x - *y).abs() > 1e-5).count()).find(|&n| n == 0).unwrap_or(usize::MAX)
        };
        assert_eq!(differ(&wav, (0.5, 2.25), 8.0), 0, "the streamed loop repeats to the frame");
        // The example's ambience (Ogg Vorbis), where the stream seeks back inside the file.
        let ogg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project/sounds/amb_birds.ogg");
        if let Ok(bytes) = std::fs::read(ogg) {
            assert_eq!(differ(&bytes, (5.0, 12.5), 25.0), 0, "the streamed Ogg loop repeats to the frame");
        }
    }

    #[test]
    fn streamed_sounds_hold_their_bytes_and_broken_ones_are_refused() {
        assert!(stream_sound_from_bytes(b"RIFF\0\0\0\0WAVEnothing here".to_vec()).is_err());
        let wav = tone_wav(4410);
        let streamed = stream_sound_from_bytes(wav.clone()).unwrap();
        let decoded = poll(load_sound_from_bytes(&wav)).unwrap();
        let held = sounds_held();
        // (Other tests may hold sounds at the same time: at least these.)
        assert!(held.streamed >= 1 && held.streamed_bytes >= wav.len(), "{held:?}");
        assert!(held.decoded >= 1 && held.decoded_bytes >= 4410 * 8, "{held:?}");
        assert!(!is_playing(&streamed));
        drop((streamed, decoded));
    }

    fn poll<F: std::future::Future>(f: F) -> F::Output {
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match std::pin::pin!(f).poll(&mut cx) {
            std::task::Poll::Ready(v) => v,
            std::task::Poll::Pending => panic!("loading a sound completes at once"),
        }
    }
}
