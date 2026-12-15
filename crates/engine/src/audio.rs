//! Sound effects and looping music: WAV or Ogg Vorbis files, decoded and mixed by kira (through
//! `gfx::audio`). A file is checked before it reaches the decoder, and a file in another format is
//! reported by name (Opus, FLAC, MP3) so the creator knows what to convert.
//!
//! **When sounds are decoded.** Loading the project reads only each file's headers (its format and
//! length: a broken file is said then); a sound goes to the mixer the first time it plays. Short
//! WAV files are decoded whole then (well under a millisecond each); Ogg Vorbis files and long
//! WAV files (music, ambience) are streamed: only their bytes are held and kira decodes them a
//! little ahead of what is heard, a loop repeating to the frame as a decoded one does. A streamed
//! sound that no longer plays and isn't the music or an ambience loop is let go again.
//!
//! **Gapless music.** Music loops are prepared here (`loop_ready`): resampled to 44.1 kHz and
//! stretched to a whole number of 4096-frame buffers (tracks under 30 s are repeated first, so the
//! stretch stays below 0.32 %, about 5 cents), then handed to the mixer as a WAV. That shape was
//! needed by macroquad's mixer (quad-snd), which left a short silence where a loop of another
//! length wrapped (see `rain_samples`); kira loops any length, and the prepared loops play the
//! same. Long sound files are prepared in a background thread when the project loads; any other
//! sound is prepared the first time it is played as music.

use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use gfx::audio::{load_sound_from_bytes, play_sound, set_loop_region, set_sound_volume, stop_sound, stream_sound_from_bytes, PlaySoundParams, Sound};

use crate::project::Project;

/// Polls a future once. Loading a sound (`gfx::audio`) completes immediately.
fn poll_now<F: Future>(f: F) -> Option<F::Output> {
    let mut cx = Context::from_waker(Waker::noop());
    match pin!(f).poll(&mut cx) {
        Poll::Ready(v) => Some(v),
        Poll::Pending => None,
    }
}

/// WAV files longer than this are streamed, not decoded whole (about three seconds of 16-bit
/// stereo; decoding one this long takes about half a millisecond).
const STREAM_WAV_BYTES: usize = 256 * 1024;

/// Whether a sound file's bytes are streamed rather than decoded whole: every Ogg Vorbis file
/// (decoding one takes 2 ms for a fanfare to 55 ms for a long track, opening its stream well
/// under one) and long WAV files.
fn streamed(bytes: &[u8]) -> bool {
    bytes.starts_with(b"OggS") || bytes.len() > STREAM_WAV_BYTES
}

/// A sound file's bytes handed to the mixer: streamed or decoded whole ([`streamed`]). The
/// error says what is wrong with the file.
fn to_mixer(bytes: Vec<u8>) -> Result<Sound, String> {
    check_format(&bytes)?;
    // (The decoders panic on some malformed files; don't take the game down.)
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if streamed(&bytes) {
            stream_sound_from_bytes(bytes).map_err(|e| e.to_string())
        } else {
            poll_now(load_sound_from_bytes(&bytes)).ok_or("loading did not complete".to_string())?.map_err(|e| e.to_string())
        }
    }))
    .map_err(|_| "could not be decoded".to_string())?
}

/// One sound file made ready to be listened to (an editor's preview of a sound, without loading
/// every sound of the project): the sound (streamed when it is long) and its length in seconds
/// (0 when the file doesn't say). The error says what is wrong with the file.
pub fn load_one(path: &std::path::Path) -> Result<(Sound, f32), String> {
    let bytes = crate::sys::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let seconds = header_frames(&bytes).map_or(0.0, |(rate, _, frames)| if rate == 0 { 0.0 } else { frames as f32 / rate as f32 });
    Ok((to_mixer(bytes)?, seconds))
}

/// Checks that the bytes are a format the mixer decodes (WAV or Ogg Vorbis); the error names
/// a format it recognizes but can't play.
fn check_format(bytes: &[u8]) -> Result<(), String> {
    let has = |pat: &[u8]| bytes[..bytes.len().min(512)].windows(pat.len()).any(|w| w == pat);
    if bytes.len() < 12 {
        return Err("not a WAV or Ogg Vorbis file".into());
    }
    if &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        return Ok(());
    }
    if &bytes[..4] == b"OggS" {
        return if has(b"\x01vorbis") {
            Ok(())
        } else if has(b"OpusHead") {
            Err("Ogg Opus isn't supported: convert it to Ogg Vorbis".into())
        } else if has(b"\x7fFLAC") {
            Err("Ogg FLAC isn't supported: convert it to Ogg Vorbis or WAV".into())
        } else {
            Err("an Ogg file without a Vorbis stream".into())
        };
    }
    if &bytes[..3] == b"ID3" || (bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0) {
        return Err("MP3 isn't supported: convert it to Ogg Vorbis or WAV".into());
    }
    if &bytes[..4] == b"fLaC" {
        return Err("FLAC isn't supported: convert it to Ogg Vorbis or WAV".into());
    }
    Err("not a WAV or Ogg Vorbis file".into())
}

/// Gapless loops prepared in the background: sound id → WAV bytes (empty: the sound already is
/// one), or why it failed.
type Prepared = Arc<Mutex<HashMap<String, Result<Vec<u8>, String>>>>;

/// How a sound loops as music.
enum Loop {
    /// Its length is whole mixer buffers already: it loops cleanly as it is.
    Whole,
    /// Its gapless version (resampled, stretched; streamed from its WAV bytes).
    Stretched(Sound),
    /// No gapless loop could be made: plays as it is.
    Plain,
}

/// A sound file of the project, its headers checked when the project loaded.
struct SoundFile {
    path: PathBuf,
    /// Its own volume (0..1).
    volume: f32,
    /// Streamed rather than decoded whole ([`streamed`]): let go again when no longer heard.
    streamed: bool,
}

/// A sound as the mixer has it, made the first time it plays.
enum Made {
    Ready(Sound),
    /// It couldn't be made (said once, in `errors`): it stays silent.
    Broken,
}

/// Seconds a music track takes to fade out or in ([`Audio::fade_music_to`]).
pub const MUSIC_FADE: f32 = 0.8;

/// Seconds between two looks for streamed sounds no longer heard ([`Audio::let_go`]).
const LET_GO_EVERY: f32 = 1.0;

pub struct Audio {
    /// The project's sound files by id (only those whose headers could be read).
    files: HashMap<String, SoundFile>,
    /// The sounds handed to the mixer so far, by id.
    made: RefCell<HashMap<String, Made>>,
    /// Gapless loops of sounds played as music, made on first use.
    loops: HashMap<String, Loop>,
    prepared: Prepared,
    music: Option<String>,
    /// The music's fade (0..1) and the track it fades out for ([`Audio::fade_music_to`]).
    music_gain: f32,
    music_next: Option<String>,
    /// The sound last started by [`Audio::play_preview`] (the editor's Play button).
    preview: Option<String>,
    /// The part each sound's loops repeat ([`crate::defs::SoundDef::loop_region`]), by id.
    regions: HashMap<String, (f64, Option<f64>)>,
    /// What is wrong with sound files: said when the project loads (a file whose headers can't be
    /// read) or the first time one plays (one that can't be decoded), each once.
    errors: RefCell<Vec<String>>,
    pub enabled: bool,
    /// Player options (0..1): effects and music volume, master already applied.
    effects: f32,
    music_vol: f32,
    /// Ambience loops playing (sound id -> its loudness now, 0..1 before the sound's own volume
    /// and the ambience option; `set_ambient` moves it towards the wanted one).
    ambient: HashMap<String, f32>,
    /// The built-in rain loop (made on first use) and its volume (0 = stopped).
    rain: Option<Sound>,
    rain_vol: f32,
    /// Player option (0..1): environmental sounds (rain), master applied.
    ambience: f32,
    /// The last sound effects started (also while muted): `status()` for automated tests.
    recent: RefCell<std::collections::VecDeque<String>>,
    /// Sound effects started since the game last asked ([`Audio::take_heard`]: its captions).
    heard: RefCell<Vec<String>>,
    /// Pitched / panned versions of sounds (`play_with`), by `id@pitch/pan`; `None`: couldn't
    /// be made, the sound plays as it is.
    variants: HashMap<String, Option<Sound>>,
    /// The track fading out under a crossfade (*Play music* with a fade time): id, its gain.
    music_out: Option<(String, f32)>,
    /// Seconds the current crossfade / fade-in takes (0 = the usual [`MUSIC_FADE`]).
    fade_secs: f32,
    /// A music effect (fanfare) playing: its id and the seconds left; the music is ducked.
    effect: Option<(String, f32)>,
    /// How loud the music is under music effects (0..1).
    duck: f32,
    /// Lengths of sounds in seconds (music effects), read with the headers.
    lengths: HashMap<String, f32>,
    /// Seconds since streamed sounds no longer heard were last let go.
    since_let_go: f32,
}

impl Audio {
    /// What the sounds hold, for `RUSTPG_PERF`'s memory lines: `sounds=N sounds_mb=N streamed=N
    /// streamed_mb=N music_prepared_mb=N` (the sounds the mixer has: those played so far, the
    /// gapless loops, the pitched and panned variants, the rain; the samples of those decoded
    /// whole; how many of them are streamed and their files' bytes; and the gapless loops
    /// prepared beside the game as WAV bytes, waiting to be handed to the mixer).
    pub fn held(&self) -> String {
        let h = gfx::audio::sounds_held();
        let prepared: usize = self.prepared.lock().map_or(0, |p| p.values().map(|r| r.as_ref().map_or(0, Vec::len)).sum());
        let mb = crate::perf::mb;
        format!("sounds={} sounds_mb={:.1} streamed={} streamed_mb={:.1} music_prepared_mb={:.1}", h.decoded + h.streamed, mb(h.decoded_bytes), h.streamed, mb(h.streamed_bytes), mb(prepared))
    }

    /// No sounds and muted: for an editor without a window (its UI tests).
    pub fn silent() -> Audio {
        Audio {
            files: HashMap::new(),
            made: RefCell::default(),
            loops: HashMap::new(),
            prepared: Prepared::default(),
            music: None,
            preview: None,
            regions: HashMap::new(),
            errors: RefCell::default(),
            enabled: false,
            effects: 1.0,
            music_vol: 1.0,
            music_gain: 1.0,
            music_next: None,
            ambient: HashMap::new(),
            rain: None,
            rain_vol: 0.0,
            ambience: 1.0,
            recent: Default::default(),
            heard: Default::default(),
            variants: HashMap::new(),
            music_out: None,
            fade_secs: 0.0,
            effect: None,
            duck: 1.0,
            lengths: HashMap::new(),
            since_let_go: 0.0,
        }
    }

    /// Reads the headers of all sounds of the project: nothing is decoded yet, each sound goes to
    /// the mixer the first time it plays (without a sound device they stay silent; muted
    /// (`RUSTPG_MUTE`), nothing goes to the mixer at all).
    pub fn load(project: &Project) -> Audio {
        let mut a = Audio::silent();
        a.enabled = std::env::var_os("RUSTPG_MUTE").is_none();
        // (Read side by side: the game starts this beside its pictures and models, `Game::new`.)
        let todo: Vec<usize> = (0..project.db.sounds.len()).collect();
        let read = |&i: &usize| -> Result<(f32, bool, bool), String> {
            let bytes = crate::sys::read(&project.path(&project.db.sounds[i].file)).map_err(|e| e.to_string())?;
            check_format(&bytes)?;
            let (rate, _, frames) = header_frames(&bytes).ok_or("its headers can't be read")?;
            let seconds = if rate == 0 { 0.0 } else { frames as f32 / rate as f32 };
            Ok((seconds, streamed(&bytes), likely_music(&bytes)))
        };
        let checked = crate::render::loading::run_side_by_side(&todo, crate::render::loading::threads_now(), &read);
        let mut long = Vec::new();
        for (def, res) in project.db.sounds.iter().zip(checked) {
            let path = project.path(&def.file);
            match res {
                Ok((seconds, streamed, music)) => {
                    if music {
                        long.push((def.id.clone(), path.clone()));
                    }
                    a.lengths.insert(def.id.clone(), seconds);
                    a.files.insert(def.id.clone(), SoundFile { path, volume: def.volume.clamp(0.0, 1.0), streamed });
                }
                Err(e) => a.errors.get_mut().push(format!("{}: {e}", path.display())),
            }
        }
        for e in a.errors.get_mut().iter() {
            eprintln!("[audio] {e}");
        }
        a.regions = project.db.sounds.iter().map(|d| (d.id.clone(), d.loop_region())).collect();
        if a.enabled && !long.is_empty() {
            // Long files are likely music: make their loops in the background.
            let out = a.prepared.clone();
            std::thread::spawn(move || {
                for (id, path) in long {
                    let res = crate::sys::read(&path).map_err(|e| e.to_string()).and_then(|b| loop_ready(&b));
                    out.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id, res);
                }
            });
        }
        a
    }

    /// What is wrong with the project's sound files, as far as known: those whose headers
    /// couldn't be read, and those that couldn't be decoded when they first played.
    pub fn errors(&self) -> Vec<String> {
        self.errors.borrow().clone()
    }

    /// The sound of `id` as the mixer has it and its volume, handed to the mixer now if it wasn't
    /// yet (a short WAV decoded, anything else streamed). `None`: no such sound, or it can't be
    /// decoded (said the first time).
    fn sound(&self, id: &str) -> Option<(Sound, f32)> {
        let f = self.files.get(id)?;
        if let Some(m) = self.made.borrow().get(id) {
            return match m {
                Made::Ready(s) => Some((s.clone(), f.volume)),
                Made::Broken => None,
            };
        }
        let t0 = crate::sys::now_secs();
        let made = crate::sys::read(&f.path).map_err(|e| e.to_string()).and_then(to_mixer);
        // (How long the first play of a sound waits for it: the frame it starts in.)
        crate::perf::say(&format!("sound_made id={id} streamed={} ms={:.2}", f.streamed as u8, (crate::sys::now_secs() - t0) * 1000.0));
        match made {
            Ok(s) => {
                // (The part its loops repeat: the stretched gapless loop takes it too.)
                if let Some((from, to)) = self.regions.get(id) {
                    set_loop_region(&s, *from, *to);
                }
                self.made.borrow_mut().insert(id.to_string(), Made::Ready(s.clone()));
                Some((s, f.volume))
            }
            Err(e) => {
                let line = format!("{}: {e}", f.path.display());
                eprintln!("[audio] {line}");
                self.errors.borrow_mut().push(line);
                self.made.borrow_mut().insert(id.to_string(), Made::Broken);
                None
            }
        }
    }

    /// The sound of `id` if the mixer already has it (stopping or changing the loudness of one
    /// that never played makes nothing).
    fn made_sound(&self, id: &str) -> Option<(Sound, f32)> {
        let f = self.files.get(id)?;
        match self.made.borrow().get(id)? {
            Made::Ready(s) => Some((s.clone(), f.volume)),
            Made::Broken => None,
        }
    }

    /// Lets the streamed sounds go that are no longer heard and aren't the music, an ambience
    /// loop, the music effect or the preview (they come back, read again, when they next play).
    /// Sounds decoded whole stay: they are short.
    fn let_go(&mut self) {
        let mut keep: Vec<&str> = self.ambient.keys().map(String::as_str).collect();
        keep.extend(self.music.as_deref());
        keep.extend(self.music_next.as_deref());
        keep.extend(self.music_out.as_ref().map(|(id, _)| id.as_str()));
        keep.extend(self.effect.as_ref().map(|(id, _)| id.as_str()));
        keep.extend(self.preview.as_deref());
        let files = &self.files;
        self.made.get_mut().retain(|id, m| match m {
            Made::Ready(s) => !files.get(id).is_some_and(|f| f.streamed) || keep.contains(&id.as_str()) || gfx::audio::is_playing(s),
            Made::Broken => true,
        });
    }

    /// The gapless loop of a sound, made (or taken from the background thread) on first use.
    fn gapless(&mut self, id: &str) -> &Loop {
        if !self.loops.contains_key(id) {
            let ready = self.prepared.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(id);
            let wav = match ready {
                Some(r) => r,
                None => self.files.get(id).ok_or_else(|| "no file".to_string()).and_then(|f| crate::sys::read(&f.path).map_err(|e| e.to_string())).and_then(|b| loop_ready(&b)),
            };
            let made = match wav {
                Ok(w) if w.is_empty() => Loop::Whole,
                Ok(w) => stream_sound_from_bytes(w).map_or(Loop::Plain, |stretched| {
                    // (Stretched by less than a third of a percent: the same seconds.)
                    if let Some((from, to)) = self.regions.get(id) {
                        set_loop_region(&stretched, *from, *to);
                    }
                    Loop::Stretched(stretched)
                }),
                Err(e) => {
                    eprintln!("[audio] {id}: no gapless loop ({e}); it loops as it is");
                    Loop::Plain
                }
            };
            self.loops.insert(id.to_string(), made);
        }
        &self.loops[id]
    }

    /// The sound playing as music if the mixer has it: its gapless loop if one was made.
    fn music_sound(&self) -> Option<(Sound, f32)> {
        self.loop_sound(self.music.as_ref()?)
    }

    /// `status()`: how the music loops: `whole` (its length already is whole mixer buffers),
    /// `stretched` (a gapless loop was made), `plain` (it couldn't be: it may have a gap), `-`.
    pub fn music_loop_status(&self) -> &'static str {
        match self.music.as_ref().and_then(|id| self.loops.get(id)) {
            None => "-",
            Some(Loop::Whole) => "whole",
            Some(Loop::Stretched(_)) => "stretched",
            Some(Loop::Plain) => "plain",
        }
    }

    pub fn has(&self, id: &str) -> bool {
        self.files.contains_key(id)
    }

    /// Plays a sound effect once (unknown or empty ids are ignored).
    pub fn play(&self, id: &str) {
        self.note(id);
        if !self.enabled {
            return;
        }
        if let Some((s, vol)) = self.sound(id) {
            play_sound(&s, PlaySoundParams { looped: false, volume: vol * self.effects });
        }
    }

    /// Notes a sound effect started (also muted): `recent` for `status()`, `heard` for captions.
    fn note(&self, id: &str) {
        if id.is_empty() {
            return;
        }
        let mut r = self.recent.borrow_mut();
        if r.len() >= 6 {
            r.pop_front();
        }
        r.push_back(id.to_string());
        let mut h = self.heard.borrow_mut();
        // (Kept short if nobody asks: a game without captions.)
        if h.len() >= 32 {
            h.remove(0);
        }
        h.push(id.to_string());
    }

    /// The sound effects started since the last call (their captions show).
    pub fn take_heard(&self) -> Vec<String> {
        std::mem::take(&mut *self.heard.borrow_mut())
    }

    /// The last sound effects started, oldest first (`status()` prints them as `sounds=`).
    pub fn recent(&self) -> Vec<String> {
        self.recent.borrow().iter().cloned().collect()
    }

    /// Plays a sound once as a preview (the editor): the previous preview stops first.
    pub fn play_preview(&mut self, id: &str) {
        self.stop_preview();
        if self.has(id) {
            self.play(id);
            self.preview = Some(id.to_string());
        }
    }

    /// Stops the preview (and the music, if it is the same sound).
    pub fn stop_preview(&mut self) {
        if let Some(id) = self.preview.take() {
            self.stop(&id);
        }
    }

    /// Stops every playback of a sound, as preview, effect or music.
    pub fn stop(&mut self, id: &str) {
        if let Some((s, _)) = self.made_sound(id) {
            stop_sound(&s);
        }
        if self.music.as_deref() == Some(id) {
            self.stop_music();
        }
        if self.preview.as_deref() == Some(id) {
            self.preview = None;
        }
    }

    /// The sound started as a preview, if one was (a short effect may have ended by itself).
    pub fn previewing(&self) -> Option<&str> {
        self.preview.as_deref()
    }

    /// Applies the player's volume options (also to the music that is playing).
    pub fn set_volumes(&mut self, effects: f32, music: f32) {
        self.effects = effects.clamp(0.0, 1.0);
        self.music_vol = music.clamp(0.0, 1.0);
        if let Some((s, vol)) = self.music_sound() {
            set_sound_volume(&s, vol * self.music_vol * self.music_gain * self.duck);
        }
    }

    /// Plays a sound effect once at `volume` (times its own), `pitch` (1 = as it is, 2 = an
    /// octave higher and twice as fast) and `pan` (-1 left .. 1 right). Pitched or panned
    /// versions are made once and kept; where they can't be made the sound plays as it is.
    pub fn play_with(&mut self, id: &str, volume: f32, pitch: f32, pan: f32) {
        let (pitch, pan) = ((pitch.clamp(0.25, 4.0) * 100.0).round() / 100.0, (pan.clamp(-1.0, 1.0) * 20.0).round() / 20.0);
        if (pitch - 1.0).abs() < 0.001 && pan.abs() < 0.001 {
            self.play_at(id, volume.max(0.0));
            return;
        }
        if volume <= 0.0 {
            return;
        }
        self.note(id);
        if !self.enabled {
            return;
        }
        let Some(f) = self.files.get(id) else { return };
        let vol = f.volume;
        let key = format!("{id}@{pitch}/{pan}");
        if !self.variants.contains_key(&key) {
            // (Kept small: a script that picks random pitches mustn't fill the memory.)
            if self.variants.len() >= 64 {
                self.variants.clear();
            }
            let made = crate::sys::read(&f.path).ok().and_then(|b| decode(&b).ok()).and_then(|pcm| {
                let wav = wav_bytes_channels(&pitch_pan(&pcm, pitch, pan), MIX_RATE, 2);
                poll_now(load_sound_from_bytes(&wav)).and_then(|r| r.ok())
            });
            self.variants.insert(key.clone(), made);
        }
        let v = volume * vol * self.effects;
        match self.variants.get(&key) {
            Some(Some(s)) => play_sound(s, PlaySoundParams { looped: false, volume: v.min(1.0) }),
            _ => {
                if let Some((s, _)) = self.sound(id) {
                    play_sound(&s, PlaySoundParams { looped: false, volume: v.min(1.0) });
                }
            }
        }
    }

    /// A sound's length in seconds (0 when unknown), read with the headers when the project
    /// loaded (or from its file once).
    pub fn length(&mut self, id: &str) -> f32 {
        if let Some(l) = self.lengths.get(id) {
            return *l;
        }
        let l = self.files.get(id).and_then(|f| crate::sys::read(&f.path).ok()).and_then(|b| header_frames(&b)).map_or(0.0, |(rate, _, frames)| if rate == 0 { 0.0 } else { frames as f32 / rate as f32 });
        self.lengths.insert(id.to_string(), l);
        l
    }

    /// Plays a music effect (a fanfare) once: the music ducks under it and comes back after.
    /// Returns its length in seconds.
    pub fn play_music_effect(&mut self, id: &str) -> f32 {
        // The same fanfare already playing (several levels at once) just goes on.
        if let Some((now, left)) = &self.effect {
            if now == id {
                return *left;
            }
        }
        let len = if self.has(id) { self.length(id) } else { 0.0 };
        self.note(id);
        if let Some((old, _)) = self.effect.take() {
            if let Some((s, _)) = self.made_sound(&old) {
                stop_sound(&s);
            }
        }
        if self.enabled {
            if let Some((s, vol)) = self.sound(id) {
                play_sound(&s, PlaySoundParams { looped: false, volume: vol * self.music_vol });
            }
        }
        if self.has(id) || !self.enabled {
            self.effect = Some((id.to_string(), len));
        }
        len
    }

    /// `status()`: the music effect playing, `id:seconds left`, and how loud the music is under
    /// it (`-` when none and the music is back).
    pub fn music_effect_status(&self) -> String {
        match &self.effect {
            Some((id, left)) => format!("{id}:{left:.1}@{:.2}", self.duck),
            None if self.duck < 1.0 => format!("-@{:.2}", self.duck),
            None => "-".into(),
        }
    }

    /// Crossfades the music to `id` over `seconds` (0 = at once): the playing track fades out
    /// while the new one fades in.
    pub fn crossfade_music(&mut self, id: &str, seconds: f32) {
        if seconds <= 0.0 || self.music.as_deref() == Some(id) || self.music.is_none() {
            self.fade_secs = 0.0;
            self.play_music(id);
            return;
        }
        // A track still fading out from an earlier crossfade stops now.
        if let Some((out, _)) = self.music_out.take() {
            if let Some((s, _)) = self.loop_sound(&out) {
                stop_sound(&s);
            }
        }
        self.music_next = None;
        let old = self.music.take().unwrap_or_default();
        self.music_out = Some((old, self.music_gain));
        self.fade_secs = seconds;
        self.music_gain = 0.0;
        if id.is_empty() {
            return;
        }
        self.music = Some(id.to_string());
        if self.enabled && self.has(id) {
            self.start_loop(id, 0.0);
        }
    }

    /// Starts the looping sound of `id` (music, ambience: its gapless loop, made first) at
    /// `volume`, handing it to the mixer if it wasn't yet.
    fn start_loop(&mut self, id: &str, volume: f32) {
        self.gapless(id);
        let s = match self.loops.get(id) {
            Some(Loop::Stretched(s)) => Some(s.clone()),
            _ => self.sound(id).map(|(s, _)| s),
        };
        if let Some(s) = s {
            play_sound(&s, PlaySoundParams { looped: true, volume });
        }
    }

    /// Switches the looping music at once; `""` stops it. Re-requesting the current track keeps it
    /// playing (a fade in progress is ended).
    pub fn play_music(&mut self, id: &str) {
        self.music_next = None;
        if self.music.as_deref() == Some(id) {
            self.music_gain = 1.0;
            if let Some((s, vol)) = self.music_sound() {
                set_sound_volume(&s, vol * self.music_vol);
            }
            return;
        }
        self.music_gain = 1.0;
        self.stop_music();
        if id.is_empty() {
            return;
        }
        // (Muted, the track is still noted, for `status`; nothing plays.)
        self.music = Some(id.to_string());
        let Some(vol) = self.files.get(id).filter(|_| self.enabled).map(|f| f.volume) else { return };
        self.start_loop(id, vol * self.music_vol);
    }

    /// Fades the music over to `id` (`""` = silence): the current track fades out over
    /// [`MUSIC_FADE`] seconds, then `id` starts and fades in ([`Audio::tick_music`] moves it on).
    /// Asking for the track that is fading out brings it back.
    pub fn fade_music_to(&mut self, id: &str) {
        let now = self.music.as_deref().unwrap_or("");
        if now == id {
            self.music_next = None;
        } else if self.music_next.as_deref() != Some(id) {
            self.music_next = Some(id.to_string());
        }
    }

    /// Moves a music fade on by `dt` seconds (once a frame); now and then lets the streamed
    /// sounds go that are no longer heard.
    pub fn tick_music(&mut self, dt: f32) {
        self.since_let_go += dt;
        if self.since_let_go >= LET_GO_EVERY {
            self.since_let_go = 0.0;
            self.let_go();
        }
        // A music effect ducks the music quickly and lets it come back over a second.
        let duck_before = self.duck;
        if let Some((_, left)) = &mut self.effect {
            *left -= dt;
            self.duck = (self.duck - dt / 0.25).max(0.0);
            if *left <= 0.0 {
                self.effect = None;
            }
        } else if self.duck < 1.0 {
            self.duck = (self.duck + dt).min(1.0);
        }
        let ducking = self.duck != duck_before;
        let crossing = self.music_out.is_some();
        if let Some((out, gain)) = &mut self.music_out {
            *gain -= dt / self.fade_secs.max(0.01);
            let (out, g) = (out.clone(), *gain);
            if g <= 0.0 {
                if let Some((s, _)) = self.loop_sound(&out).filter(|_| self.enabled) {
                    stop_sound(&s);
                }
                self.music_out = None;
            } else if let Some((s, vol)) = self.loop_sound(&out).filter(|_| self.enabled) {
                set_sound_volume(&s, vol * self.music_vol * g * self.duck);
            }
        }
        let step = dt / if self.fade_secs > 0.0 { self.fade_secs } else { MUSIC_FADE };
        if self.music_gain >= 1.0 && self.music_next.is_none() {
            self.fade_secs = 0.0;
        }
        if let Some(next) = self.music_next.clone() {
            self.music_gain -= step;
            if self.music_gain <= 0.0 || self.music.is_none() {
                self.music_next = None;
                self.stop_music();
                self.music_gain = 0.0;
                if !next.is_empty() {
                    let play = self.enabled && self.has(&next);
                    self.music = Some(next.clone());
                    // (Silent at first: it fades in.)
                    if play {
                        self.start_loop(&next, 0.0);
                    }
                }
            }
        } else if self.music_gain < 1.0 {
            self.music_gain = (self.music_gain + step).min(1.0);
        } else if !ducking && !crossing {
            return;
        }
        if let Some((s, vol)) = self.music_sound().filter(|_| self.enabled) {
            set_sound_volume(&s, vol * self.music_vol * self.music_gain.max(0.0) * self.duck);
        }
    }

    /// `status()`: the track fading in, `>next` while one fades out for it, `<old:gain` while a
    /// crossfade fades the old one out.
    pub fn music_fade_status(&self) -> String {
        let out = self.music_out.as_ref().map_or(String::new(), |(id, g)| format!("<{id}:{g:.2}"));
        match &self.music_next {
            Some(n) => format!("{:.2}>{n}{out}", self.music_gain),
            None => format!("{:.2}{out}", self.music_gain),
        }
    }

    pub fn stop_music(&mut self) {
        if let Some((s, _)) = self.music_sound() {
            stop_sound(&s);
        }
        if let Some((out, _)) = self.music_out.take() {
            if let Some((s, _)) = self.loop_sound(&out) {
                stop_sound(&s);
            }
        }
        self.music = None;
    }

    pub fn current_music(&self) -> Option<&str> {
        self.music.as_deref()
    }

    /// Plays a sound effect once at `gain` (0..1) of its volume: footsteps of characters
    /// farther away.
    pub fn play_at(&self, id: &str, gain: f32) {
        if gain <= 0.0 {
            return;
        }
        self.note(id);
        if !self.enabled {
            return;
        }
        if let Some((s, vol)) = self.sound(id) {
            play_sound(&s, PlaySoundParams { looped: false, volume: vol * self.effects * gain.min(1.0) });
        }
    }

    /// The looping sound of `id` if the mixer has it (its gapless loop if one was made).
    fn loop_sound(&self, id: &str) -> Option<(Sound, f32)> {
        match self.loops.get(id) {
            Some(Loop::Stretched(s)) => Some((s.clone(), self.files.get(id)?.volume)),
            _ => self.made_sound(id),
        }
    }

    /// Moves the ambience loops towards `wanted` (sound id -> loudness 0..1) over `dt` seconds:
    /// loops fade in and out over half a second, start when wanted and stop once silent.
    pub fn set_ambient(&mut self, wanted: &HashMap<String, f32>, dt: f32) {
        const RATE: f32 = 2.0; // full loudness per second
        let mut ids: Vec<String> = self.ambient.keys().chain(wanted.keys()).cloned().collect();
        ids.sort();
        ids.dedup();
        // (Muted, the loudness still follows the zones, for `status`; nothing plays.)
        let play = self.enabled;
        for id in ids {
            let Some(vol) = self.files.get(&id).map(|f| f.volume) else { continue };
            let goal = wanted.get(&id).copied().unwrap_or(0.0).clamp(0.0, 1.0);
            let now = self.ambient.get(&id).copied();
            let next = match now {
                Some(v) => v + (goal - v).clamp(-RATE * dt, RATE * dt),
                None if goal > 0.0 => 0.0,
                None => continue,
            };
            if now.is_none() && play {
                self.start_loop(&id, next * vol * self.ambience);
            }
            if next <= 0.0 && goal <= 0.0 {
                if let Some((s, _)) = self.loop_sound(&id).filter(|_| play) {
                    stop_sound(&s);
                }
                self.ambient.remove(&id);
                continue;
            }
            if let Some((s, vol)) = self.loop_sound(&id).filter(|_| play) {
                set_sound_volume(&s, next * vol * self.ambience);
            }
            self.ambient.insert(id, next);
        }
    }

    /// `status()`: the ambience loops playing and their loudness (`id:0.42`).
    pub fn ambient_status(&self) -> Vec<String> {
        let mut v: Vec<String> = self.ambient.iter().map(|(id, l)| format!("{id}:{l:.2}")).collect();
        v.sort();
        v
    }

    /// The player's ambience volume (Options › Ambience volume), also for the playing rain and
    /// the ambience loops.
    pub fn set_ambience_volume(&mut self, v: f32) {
        self.ambience = v.clamp(0.0, 1.0);
        for (id, l) in &self.ambient {
            if let Some((s, vol)) = self.loop_sound(id) {
                set_sound_volume(&s, l * vol * self.ambience);
            }
        }
        if let (Some(s), true) = (&self.rain, self.rain_vol > 0.0) {
            set_sound_volume(s, self.rain_vol * self.ambience);
        }
    }

    /// The built-in rain loop at `volume` (0..1, before the ambience volume; 0 stops it).
    pub fn set_rain(&mut self, volume: f32) {
        let v = if self.enabled { volume.clamp(0.0, 1.0) } else { 0.0 };
        if (v - self.rain_vol).abs() < 0.01 {
            return;
        }
        if v <= 0.0 {
            if let Some(s) = &self.rain {
                stop_sound(s);
            }
            self.rain_vol = 0.0;
            return;
        }
        if self.rain.is_none() {
            let bytes = wav_bytes(&rain_samples(), MIX_RATE);
            self.rain = poll_now(load_sound_from_bytes(&bytes)).and_then(|r| r.ok());
        }
        let Some(s) = &self.rain else { return };
        if self.rain_vol <= 0.0 {
            play_sound(s, PlaySoundParams { looped: true, volume: v * self.ambience });
        } else {
            set_sound_volume(s, v * self.ambience);
        }
        self.rain_vol = v;
    }

    /// Volume of the rain loop (0 = not playing).
    pub fn rain_volume(&self) -> f32 {
        self.rain_vol
    }
}

/// The sample rate music loops are prepared at (that of macroquad's mixer until 0.35).
pub const MIX_RATE: u32 = 44_100;
/// Frames macroquad's mixer (quad-snd, until 0.35) filled per pass on Linux: loops are whole buffers.
pub const MIX_BUFFER_FRAMES: usize = 4096;

/// About six seconds of rain that loop seamlessly: filtered noise (the hiss) with soft drop
/// ticks, at the mixer's own rate.
///
/// - The length is a whole number of mixer buffers: quad-snd rewinds a looped sound that ends
///   inside a buffer but writes the rest at the buffer's start again, leaving the end of that
///   buffer silent — a short gap at every loop. Sounds start at a buffer boundary, so a length
///   of whole buffers always ends on one (and smaller power-of-two buffers divide it too).
/// - The extra tail fades into the start with an equal-power crossfade: the two noises are
///   unrelated, so a linear fade would dip in loudness at every loop.
pub fn rain_samples() -> Vec<f32> {
    let rate = MIX_RATE;
    let n = MIX_BUFFER_FRAMES * 65;
    let fade = rate as usize;
    let mut seed = 0x1234_5678u32;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    };
    let (mut low, mut high, mut drop, mut drop_env) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut raw = Vec::with_capacity(n + fade);
    for _ in 0..n + fade {
        let w = rnd();
        low += (w - low) * 0.18; // body of the hiss
        high = 0.8 * (high + w - low) * 0.5; // a little brightness
        if rnd() > 0.9975 {
            drop_env = 0.6 + 0.4 * rnd().abs();
        }
        drop = drop * 0.6 + rnd() * drop_env;
        drop_env *= 0.993;
        raw.push(low * 0.55 + high * 0.25 + drop * 0.12);
    }
    // Crossfade the extra tail into the beginning so the loop has no seam.
    let mut out: Vec<f32> = raw[..n].to_vec();
    for i in 0..fade {
        let t = i as f32 / fade as f32 * std::f32::consts::FRAC_PI_2;
        out[i] = out[i] * t.sin() + raw[n + i] * t.cos();
    }
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
    out.iter().map(|v| v / peak * 0.6).collect()
}

/// Encodes mono 16-bit PCM samples (-1..1) as a WAV file.
pub fn wav_bytes(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    wav_bytes_channels(samples, sample_rate, 1)
}

/// Encodes interleaved 16-bit PCM samples (-1..1) with `channels` channels as a WAV file.
pub fn wav_bytes_channels(samples: &[f32], sample_rate: u32, channels: u16) -> Vec<u8> {
    let data_len = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2 * channels as u32).to_le_bytes());
    out.extend_from_slice(&(2 * channels).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
    }
    out
}

/// A sound at another pitch (1 = as it is; resampled, so it also plays faster or slower) and
/// pan (-1 left .. 1 right, equal power; a stereo sound is balanced), as interleaved stereo at
/// the mixer's rate.
pub fn pitch_pan(pcm: &Pcm, pitch: f32, pan: f32) -> Vec<f32> {
    let ch = pcm.channels.max(1) as usize;
    let n = pcm.frames();
    if n == 0 || pcm.rate == 0 {
        return Vec::new();
    }
    let step = pitch.max(0.01) as f64 * pcm.rate as f64 / MIX_RATE as f64;
    let out_frames = (n as f64 / step).floor() as usize;
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    // (Centre = both at full: a mono sound keeps its loudness.)
    let (gl, gr) = (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2);
    let at = |frame: usize, c: usize| pcm.samples[frame.min(n - 1) * ch + c.min(ch - 1)];
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let pos = i as f64 * step;
        let (k, f) = (pos.floor() as usize, (pos - pos.floor()) as f32);
        let s = |c: usize| at(k, c) * (1.0 - f) + at(k + 1, c) * f;
        let (l, r) = (s(0), s(1));
        out.push((l * gl.min(1.0)).clamp(-1.0, 1.0));
        out.push((r * gr.min(1.0)).clamp(-1.0, 1.0));
    }
    out
}

/// Decoded audio: interleaved samples (-1..1).
#[derive(Clone, Debug, PartialEq)]
pub struct Pcm {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl Pcm {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1) as usize
    }
}

/// Whether a sound file is long enough to be music (its loop prepared in the background at
/// load): Ogg Vorbis over 64 KiB (several seconds), WAV over 1 MiB (about six seconds of stereo).
/// (Told by the bytes, not the file's name and size: an exported game's files are in its pack.)
fn likely_music(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"OggS") {
        bytes.len() > 64 * 1024
    } else {
        bytes.len() > 1024 * 1024
    }
}

/// Decodes WAV (8 / 16 / 24 / 32-bit PCM, 32-bit float) or Ogg Vorbis.
pub fn decode(bytes: &[u8]) -> Result<Pcm, String> {
    check_format(bytes)?;
    if &bytes[..4] == b"OggS" {
        let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let (rate, channels) = (r.ident_hdr.audio_sample_rate, r.ident_hdr.audio_channels as u16);
        let mut samples = Vec::new();
        while let Some(p) = r.read_dec_packet_itl().map_err(|e| e.to_string())? {
            samples.extend(p.iter().map(|&v| v as f32 / 32768.0));
        }
        return Ok(Pcm { rate, channels, samples });
    }
    let (format, channels, rate, bits, data) = wav_parts(bytes)?;
    let samples: Vec<f32> = match (format, bits) {
        (1, 8) => data.iter().map(|&b| (b as f32 - 128.0) / 128.0).collect(),
        (1, 16) => data.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c) as f32 / 32768.0).collect(),
        (1, 24) => data.as_chunks::<3>().0.iter().map(|c| (i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8) as f32 / 8_388_608.0).collect(),
        (1, 32) => data.as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c) as f32 / 2_147_483_648.0).collect(),
        (3, 32) => data.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect(),
        _ => return Err(format!("WAV format {format} with {bits} bits isn't supported")),
    };
    Ok(Pcm { rate, channels, samples })
}

/// A WAV file's format (1 = PCM, 3 = float), channels, rate, bits per sample and its samples'
/// bytes: the chunks walked for "fmt " and "data", nothing decoded.
fn wav_parts(bytes: &[u8]) -> Result<(u16, u16, u32, u16, &[u8]), String> {
    let (mut fmt, mut data) = (None, None);
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        // (Checked: a corrupt length must not overflow on 32-bit targets.)
        let Some(end) = at.checked_add(8).and_then(|s| s.checked_add(len)) else { break };
        let body = &bytes[at + 8..end.min(bytes.len())];
        match id {
            b"fmt " => fmt = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        let Some(next) = end.checked_add(len % 2) else { break };
        at = next;
    }
    let (fmt, data) = (fmt.ok_or("WAV without a fmt chunk")?, data.ok_or("WAV without a data chunk")?);
    if fmt.len() < 16 {
        return Err("bad WAV fmt chunk".into());
    }
    let u16_at = |i: usize| u16::from_le_bytes([fmt[i], fmt[i + 1]]);
    let mut format = u16_at(0);
    if format == 0xFFFE && fmt.len() >= 26 {
        format = u16_at(24); // WAVE_FORMAT_EXTENSIBLE: the sub-format's first two bytes
    }
    Ok((format, u16_at(2).max(1), u32::from_le_bytes(fmt[4..8].try_into().unwrap()), u16_at(14), data))
}

/// Rate, channels and length in frames read from the headers without decoding: a WAV's data
/// size, an Ogg Vorbis stream's last granule position.
fn header_frames(bytes: &[u8]) -> Option<(u32, u16, u64)> {
    if bytes.starts_with(b"OggS") {
        if bytes.len() < 64 {
            return None;
        }
        let id = bytes.windows(7).position(|w| w == b"\x01vorbis")?;
        let h = bytes.get(id + 7..id + 16)?;
        let (channels, rate) = (h[4] as u16, u32::from_le_bytes(h[5..9].try_into().ok()?));
        // The last page: the final granule position is the stream's length in frames.
        let last = bytes.windows(4).rposition(|w| w == b"OggS")?;
        let granule = u64::from_le_bytes(bytes.get(last + 6..last + 14)?.try_into().ok()?);
        return Some((rate, channels, granule));
    }
    // A WAV: its data's length, in a format `decode` reads.
    check_format(bytes).ok()?;
    let (format, channels, rate, bits, data) = wav_parts(bytes).ok()?;
    matches!((format, bits), (1, 8 | 16 | 24 | 32) | (3, 32)).then_some((rate, channels, (data.len() / (channels as usize * bits as usize / 8)) as u64))
}

/// Tracks shorter than this are repeated before stretching (a smaller pitch change).
const MIN_LOOP_SECS: f32 = 30.0;

/// A loop that quad-snd plays without a gap: at the mixer's rate, a whole number of mixer
/// buffers long (at most two channels). Short loops are repeated to at least `MIN_LOOP_SECS`
/// first. The stretch is a linear resampling that wraps around, so the loop point stays seamless.
pub fn gapless_loop(pcm: &Pcm) -> Pcm {
    let ch = pcm.channels.clamp(1, 2) as usize;
    let src_ch = pcm.channels.max(1) as usize;
    let n = pcm.frames();
    if n == 0 || pcm.rate == 0 {
        return Pcm { rate: MIX_RATE, channels: ch as u16, samples: Vec::new() };
    }
    let secs = n as f64 / pcm.rate as f64;
    let repeats = if secs < MIN_LOOP_SECS as f64 { (MIN_LOOP_SECS as f64 / secs).ceil() as usize } else { 1 };
    let total = n * repeats;
    let target = ((total as f64 * MIX_RATE as f64 / pcm.rate as f64 / MIX_BUFFER_FRAMES as f64).ceil() as usize).max(1) * MIX_BUFFER_FRAMES;
    let at = |frame: usize, c: usize| pcm.samples[(frame % n) * src_ch + c];
    let mut samples = Vec::with_capacity(target * ch);
    let step = total as f64 / target as f64;
    for i in 0..target {
        let pos = i as f64 * step;
        let (j, f) = (pos.floor() as usize, (pos - pos.floor()) as f32);
        for c in 0..ch {
            samples.push(at(j, c) * (1.0 - f) + at(j + 1, c) * f);
        }
    }
    Pcm { rate: MIX_RATE, channels: ch as u16, samples }
}

/// A sound file's gapless loop as WAV bytes, or empty bytes when the file already is one (a WAV
/// or Ogg at the mixer's rate, whole buffers long, at least `MIN_LOOP_SECS`).
pub fn loop_ready(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if header_frames(bytes).is_some_and(|(rate, channels, frames)| rate == MIX_RATE && (1..=2).contains(&channels) && frames > 0 && frames % MIX_BUFFER_FRAMES as u64 == 0) {
        return Ok(Vec::new());
    }
    let pcm = decode(bytes)?;
    if pcm.rate == MIX_RATE && pcm.channels <= 2 && pcm.frames() % MIX_BUFFER_FRAMES == 0 && pcm.frames() > 0 {
        return Ok(Vec::new());
    }
    let l = gapless_loop(&pcm);
    if l.samples.is_empty() {
        return Err("no audio".into());
    }
    Ok(wav_bytes_channels(&l.samples, l.rate, l.channels))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project in the temp folder with these sound files (id, the file's bytes): `sounds/ID.wav`.
    fn project_with(name: &str, files: &[(&str, Vec<u8>)]) -> Project {
        let root = std::env::temp_dir().join(format!("rustpg_audio_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sounds")).unwrap();
        let mut db = crate::defs::Database::default();
        for (id, bytes) in files {
            std::fs::write(root.join(format!("sounds/{id}.wav")), bytes).unwrap();
            db.sounds.push(crate::defs::SoundDef { id: id.to_string(), file: format!("sounds/{id}.wav"), volume: 1.0, caption: String::new(), loop_from: 0.0, loop_to: 0.0 });
        }
        Project { root, config: crate::project::ProjectConfig::new("T"), db }
    }

    /// An Ogg file whose headers look right and whose audio is noise: found out only when it is
    /// decoded.
    fn damaged_ogg() -> Vec<u8> {
        let mut b = b"OggS\0\x02".to_vec();
        b.extend_from_slice(&[0u8; 22]);
        b.extend_from_slice(b"\x01vorbis\0\0\0\0\x02\x44\xac\0\0");
        b.extend((0..400u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8));
        b
    }

    #[test]
    fn sounds_are_made_when_first_played_not_when_loaded() {
        // (Silent samples: the test may run where a sound device is.)
        let click = wav_bytes(&vec![0.0; 2205], 22_050);
        let song = wav_bytes(&vec![0.0; 300_000], 44_100);
        let p = project_with("lazy", &[("click", click), ("song", song), ("broken", b"RIFF\0\0\0\0WAVEjunk".to_vec()), ("damaged", damaged_ogg())]);
        let mut a = Audio::load(&p);
        a.enabled = true;
        // Only the headers were read: nothing decoded, the broken file said at once.
        assert!(a.made.borrow().is_empty(), "nothing is handed to the mixer when the project loads");
        assert!(a.has("click") && a.has("song") && a.has("damaged") && !a.has("broken"));
        assert_eq!(a.errors().len(), 1, "{:?}", a.errors());
        assert!((a.length("click") - 0.1).abs() < 1e-3, "the length comes from the headers");
        assert!(!a.files["click"].streamed && a.files["song"].streamed, "a short WAV is decoded whole, a long one streamed");
        // Asked for, a sound is made (and noted, as every effect).
        a.play("click");
        assert!(matches!(a.made.borrow().get("click"), Some(Made::Ready(_))));
        assert_eq!(a.recent(), vec!["click".to_string()]);
        assert!(gfx::audio::sounds_held().decoded >= 1);
        // A file damaged past its headers: said the first time, silent after, no panic.
        a.play("damaged");
        a.play("damaged");
        assert!(matches!(a.made.borrow().get("damaged"), Some(Made::Broken)));
        assert_eq!(a.errors().len(), 2, "said once: {:?}", a.errors());
        // A streamed sound stays while it is the music and is let go after.
        assert!(a.sound("song").is_some());
        assert!(gfx::audio::sounds_held().streamed >= 1);
        a.music = Some("song".into());
        a.let_go();
        assert!(a.made.borrow().contains_key("song"), "the music is kept");
        a.music = None;
        a.let_go();
        assert!(!a.made.borrow().contains_key("song"), "a streamed sound no longer heard is let go");
        assert!(a.made.borrow().contains_key("click"), "short sounds decoded whole stay");
        let _ = std::fs::remove_dir_all(&p.root);
    }

    #[test]
    fn muted_nothing_is_decoded() {
        let p = project_with("muted", &[("click", wav_bytes(&vec![0.0; 2205], 22_050)), ("song", wav_bytes(&vec![0.0; 300_000], 44_100))]);
        let mut a = Audio::load(&p);
        a.enabled = false;
        a.play("click");
        a.play_at("click", 0.5);
        a.play_with("click", 1.0, 1.5, 0.3);
        a.play_music("song");
        a.play_music_effect("click");
        a.set_ambient(&HashMap::from([("song".to_string(), 1.0)]), 0.1);
        a.tick_music(2.0);
        assert!(a.made.borrow().is_empty() && a.loops.is_empty() && a.variants.is_empty(), "muted, nothing goes to the mixer");
        assert_eq!((a.current_music(), a.recent().len()), (Some("song"), 4), "but what was asked for is followed");
        let _ = std::fs::remove_dir_all(&p.root);
    }

    #[test]
    fn pitch_and_pan_make_a_stereo_version() {
        // A mono second at 22.05 kHz.
        let pcm = Pcm { rate: 22_050, channels: 1, samples: (0..22_050).map(|i| (i as f32 * 0.05).sin() * 0.5).collect() };
        let same = pitch_pan(&pcm, 1.0, 0.0);
        assert_eq!(same.len() / 2, 44_100, "resampled to the mixer's rate, stereo");
        assert!(same.chunks(2).all(|f| (f[0] - f[1]).abs() < 1e-6), "centred: both sides alike");
        let high = pitch_pan(&pcm, 2.0, 0.0);
        assert_eq!(high.len() / 2, 22_050, "an octave up plays in half the time");
        let left = pitch_pan(&pcm, 1.0, -1.0);
        assert!(left.chunks(2).all(|f| f[1].abs() < 1e-6) && left.chunks(2).any(|f| f[0].abs() > 0.1), "panned left: the right side is silent");
    }

    #[test]
    fn music_fades_over_to_another_track_and_back() {
        // (Silent: nothing plays, but the tracks and the fade are followed.)
        let mut a = Audio::silent();
        a.play_music("peace");
        a.fade_music_to("battle");
        a.tick_music(MUSIC_FADE / 2.0);
        assert_eq!((a.current_music(), a.music_fade_status()), (Some("peace"), "0.50>battle".to_string()));
        a.tick_music(MUSIC_FADE / 2.0 + 0.01);
        assert_eq!(a.current_music(), Some("battle"), "the new track starts silent");
        assert!(a.music_gain < 0.05);
        a.tick_music(MUSIC_FADE);
        assert_eq!(a.music_fade_status(), "1.00");
        // Wanted back while fading out: it comes back up, no switch.
        a.fade_music_to("peace");
        a.tick_music(MUSIC_FADE / 4.0);
        a.fade_music_to("battle");
        a.tick_music(MUSIC_FADE);
        assert_eq!((a.current_music(), a.music_fade_status()), (Some("battle"), "1.00".to_string()));
        // At once (a map's music): no fade.
        a.play_music("peace");
        assert_eq!((a.current_music(), a.music_fade_status()), (Some("peace"), "1.00".to_string()));
    }

    /// quad-snd's mixing of one looped sound, as it is (0.2.8): buffers of `MIX_BUFFER_FRAMES`
    /// stereo frames; after a rewind the rest is written from the buffer's start again.
    fn quad_snd_mix(data: &[f32], buffers: usize) -> Vec<f32> {
        let mut out = Vec::new();
        let mut pos = 0usize;
        for _ in 0..buffers {
            let mut buffer = vec![0.0f32; MIX_BUFFER_FRAMES * 2];
            let mut remainder = buffer.len();
            loop {
                let chunk = &data[pos.min(data.len())..];
                let chunk = &chunk[..remainder.min(chunk.len())];
                pos += remainder;
                for (b, s) in buffer.iter_mut().zip(chunk) {
                    *b += s;
                }
                remainder -= chunk.len();
                if remainder > 0 {
                    pos = 0;
                    continue;
                }
                break;
            }
            out.extend(buffer);
        }
        out
    }

    #[test]
    fn rain_loop_survives_quad_snds_mixer() {
        let stereo = |m: &[f32]| m.iter().flat_map(|&v| [v, v]).collect::<Vec<f32>>();
        let rain = stereo(&rain_samples());
        let n = rain.len() / (MIX_BUFFER_FRAMES * 2);
        let mixed = quad_snd_mix(&rain, 2 * n + 3);
        let ideal: Vec<f32> = rain.iter().cycle().take(mixed.len()).copied().collect();
        assert_eq!(mixed, ideal, "the rain loops exactly through the mixer");
        // A loop that ends inside a buffer (like the old 6 s at 22 050 Hz, resampled) gets a gap.
        let odd = &rain[..rain.len() - 3000];
        let mixed = quad_snd_mix(odd, n + 2);
        let silent = mixed.chunks(2).skip(odd.len() / 2).take(MIX_BUFFER_FRAMES).filter(|f| f[0] == 0.0).count();
        assert!(silent > 1000, "the mixer bug this avoids: {silent} silent frames after the loop point");
    }

    #[test]
    fn rain_loops_without_a_click() {
        let s = rain_samples();
        assert_eq!(s.len() % MIX_BUFFER_FRAMES, 0, "whole mixer buffers (quad-snd's loop gap)");
        assert!((5.9..6.2).contains(&(s.len() as f32 / MIX_RATE as f32)));
        // At the mixer's rate: loading doesn't resample (which could change the length).
        let wav = wav_bytes(&s, MIX_RATE);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 44_100);
        let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((0.59..=0.61).contains(&peak), "normalized: {peak}");
        // Loudness stays even across the loop point (no dip after it): RMS of 50 ms windows over
        // two passes.
        let two: Vec<f32> = s.iter().chain(s.iter()).copied().collect();
        let rms: Vec<f32> = two.chunks(1102).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        let avg = rms.iter().sum::<f32>() / rms.len() as f32;
        let low = rms.iter().cloned().fold(f32::MAX, f32::min);
        assert!(low > avg * 0.8, "no loudness dip: lowest {low} vs average {avg}");
        // The end flows into the start like any two neighbouring samples do.
        let step = |a: f32, b: f32| (a - b).abs();
        let typical = s.windows(2).map(|w| step(w[0], w[1])).sum::<f32>() / s.len() as f32;
        assert!(step(s[s.len() - 1], s[0]) < typical * 6.0, "seam {} vs typical {typical}", step(s[s.len() - 1], s[0]));
    }

    /// A stereo test tone: `secs` long at `rate`, left and right different.
    fn tone(rate: u32, secs: f32) -> Pcm {
        let n = (rate as f32 * secs) as usize;
        let samples = (0..n).flat_map(|i| {
            let t = i as f32 / rate as f32;
            [(t * 440.0 * std::f32::consts::TAU).sin() * 0.5, (t * 220.0 * std::f32::consts::TAU).sin() * 0.25]
        });
        Pcm { rate, channels: 2, samples: samples.collect() }
    }

    #[test]
    fn music_loops_fill_whole_buffers() {
        // 61.3 s at 44.1 kHz: stretched by less than one buffer.
        let long = tone(MIX_RATE, 61.3);
        let l = gapless_loop(&long);
        assert_eq!((l.rate, l.channels, l.frames() % MIX_BUFFER_FRAMES), (MIX_RATE, 2, 0));
        let stretch = l.frames() as f32 / long.frames() as f32;
        assert!((1.0..1.0016).contains(&stretch), "stretch {stretch}");
        // 22.05 kHz, 7 s: resampled and repeated to at least 30 s (5 times).
        let short = tone(22_050, 7.0);
        let l = gapless_loop(&short);
        assert_eq!(l.frames() % MIX_BUFFER_FRAMES, 0);
        let secs = l.frames() as f32 / MIX_RATE as f32;
        assert!((35.0..35.1).contains(&secs), "{secs} s");
        // Mono stays mono; already whole buffers at 44.1 kHz needs nothing.
        let mono = Pcm { rate: MIX_RATE, channels: 1, samples: vec![0.1; MIX_BUFFER_FRAMES * 800] };
        assert!(loop_ready(&wav_bytes(&mono.samples, MIX_RATE)).unwrap().is_empty());
        let odd = wav_bytes(&mono.samples[..MIX_BUFFER_FRAMES * 800 - 77], MIX_RATE);
        let wav = loop_ready(&odd).unwrap();
        let back = decode(&wav).unwrap();
        assert_eq!((back.channels, back.frames()), (1, MIX_BUFFER_FRAMES * 800));
    }

    #[test]
    fn music_loops_play_gapless_through_quad_snds_mixer() {
        // A 41.7 s track (not whole buffers): the mixer leaves a gap; its gapless loop has none.
        let pcm = tone(MIX_RATE, 41.7);
        let mixed = quad_snd_mix(&pcm.samples, pcm.frames() / MIX_BUFFER_FRAMES + 2);
        let silent = mixed.chunks(2).skip(pcm.frames()).take(MIX_BUFFER_FRAMES).filter(|f| f[0] == 0.0 && f[1] == 0.0).count();
        // (It ends 3962 frames into a buffer: the buffer's last 134 frames stay silent.)
        assert!(silent >= 134, "the gap: {silent} silent frames");
        let l = gapless_loop(&pcm);
        let bufs = l.frames() / MIX_BUFFER_FRAMES;
        let mixed = quad_snd_mix(&l.samples, 2 * bufs + 3);
        let ideal: Vec<f32> = l.samples.iter().cycle().take(mixed.len()).copied().collect();
        assert_eq!(mixed, ideal, "the loop repeats exactly");
        // The seam is as smooth as the rest: the step from the last frame to the first.
        let steps: Vec<f32> = l.samples.chunks(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).collect();
        let max = steps.iter().cloned().fold(0.0f32, f32::max);
        assert!((l.samples[0] - l.samples[l.samples.len() - 2]).abs() <= max * 1.01);
    }

    #[test]
    fn decodes_wav_formats_and_ogg() {
        let mono = wav_bytes(&[0.0, 0.5, -0.5], 22_050);
        let p = decode(&mono).unwrap();
        assert_eq!((p.rate, p.channels, p.samples.len()), (22_050, 1, 3));
        assert!((p.samples[1] - 0.5).abs() < 1e-3);
        let st = wav_bytes_channels(&[0.25, -0.25, 0.5, -0.5], 48_000, 2);
        assert_eq!(decode(&st).unwrap().frames(), 2);
        assert_eq!(header_frames(&st), Some((48_000, 2, 2)), "a WAV's length from its headers, nothing decoded");
        assert!(decode(b"RIFF\0\0\0\0WAVEnope").is_err());
        // The example's music (Ogg Vorbis) decodes and is already whole buffers long.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project/sounds/music_village.ogg");
        if let Ok(b) = std::fs::read(root) {
            let p = decode(&b).unwrap();
            assert_eq!((p.rate, p.channels, p.frames() % MIX_BUFFER_FRAMES), (MIX_RATE, 2, 0));
            assert!(loop_ready(&b).unwrap().is_empty());
            assert_eq!(header_frames(&b), Some((MIX_RATE, 2, p.frames() as u64)), "the Ogg header tells the length");
        }
    }

    #[test]
    fn wav_header() {
        let w = wav_bytes(&[0.0, 1.0, -1.0], 22050);
        assert_eq!(check_format(&w), Ok(()));
        assert_eq!(w.len(), 44 + 6);
        assert_eq!(&w[46..48], &i16::MAX.to_le_bytes());
    }

    #[test]
    fn formats_are_told_apart() {
        assert!(check_format(b"definitely not audio").is_err());
        let ogg = |body: &[u8]| [b"OggS\0\x02", &[0u8; 22][..], b"\x01\x1e", &[0u8; 30][..], body].concat();
        assert_eq!(check_format(&ogg(b"\x01vorbis\0\0\0\0")), Ok(()));
        assert!(check_format(&ogg(b"OpusHead\x01")).unwrap_err().contains("Opus"));
        assert!(check_format(&ogg(b"\x7fFLAC\x01")).unwrap_err().contains("FLAC"));
        assert!(check_format(&ogg(b"\x80theora")).unwrap_err().contains("without a Vorbis"));
        assert!(check_format(b"ID3\x04\0\0\0\0\0\0\0\0").unwrap_err().contains("MP3"));
        assert!(check_format(&[&[0xFF, 0xFB, 0x90, 0x00][..], &[0u8; 20][..]].concat()).unwrap_err().contains("MP3"));
        assert!(check_format(b"fLaC\0\0\0\x22\0\0\0\0\0").unwrap_err().contains("FLAC"));
    }
}
