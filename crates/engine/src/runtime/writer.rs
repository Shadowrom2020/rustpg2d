//! Files the game writes beside the frame: a save game's text, its thumbnail and photo mode's
//! pictures are made whole on the main thread (the world serialised, the screen read back) and
//! handed to one writer thread, which encodes the pictures and writes the files one after the
//! other, in the order they were handed over (`Documentation/architecture.md`, *Work beside the
//! frame*). The simulation never waits for it, except where it reads what was written: loading a
//! save, listing the saves, `status`, quitting, and `Game::save_game` (the API: it returns once
//! the file is written; the player's saves go through `save_beside`) (see [`Writer::wait`]).
//!
//! Each file is written whole ([`crate::sys::write`]: beside it, then renamed over it), so a game
//! closed or killed while a save is written leaves the old file or the new one, never half of one.
//! The web has no threads: there the same work is done at once, in the frame that asked for it.

use std::path::PathBuf;

use crate::imageio::Rgba;

/// Work for the writer.
pub(super) enum Job {
    /// Bytes written whole to `path`; `what` names it in a failure ("the save quick").
    File { path: PathBuf, bytes: Vec<u8>, what: String },
    /// A screen grab (RGBA, rows bottom-up) made into a save's thumbnail and written to `path`.
    Thumbnail { path: PathBuf, w: u32, h: u32, bytes: Vec<u8> },
    /// A screen grab (RGBA, rows bottom-up) encoded as a PNG and handed to the player as `name`
    /// in the first of `dirs` that takes it.
    Photo { name: String, dirs: Vec<PathBuf>, w: u32, h: u32, bytes: Vec<u8> },
}

/// What came of a job, for the main thread to say.
#[derive(Debug, PartialEq)]
pub(super) enum Done {
    /// A file could not be written: the message for the player.
    Failed(String),
    /// A photo: where it went, or why it could not be saved.
    Photo(Result<String, String>),
}

impl Job {
    /// Does the job (on the writer thread, or at once on the web): `None` when there is nothing
    /// to say.
    fn run(self) -> Option<Done> {
        // (`RUSTPG2D_PERF`: what the writer took, beside the frame: `[perf] save step=beside_KIND`.)
        let watch = crate::perf::Watch::start();
        let kind = match &self {
            Job::File { .. } => "beside_file",
            Job::Thumbnail { .. } => "beside_thumbnail",
            Job::Photo { .. } => "beside_photo",
        };
        let done = self.run_now();
        crate::perf::step("save", kind, watch.total(), "");
        done
    }

    fn run_now(self) -> Option<Done> {
        match self {
            Job::File { path, bytes, what } => crate::sys::write(&path, &bytes).err().map(|e| {
                eprintln!("[game] writing {what} ({}): {e}", path.display());
                Done::Failed(format!("Save failed: {e}"))
            }),
            Job::Thumbnail { path, w, h, bytes } => {
                let img = super::thumbs::thumbnail(w, h, &bytes);
                // (A save without its picture still loads: the failure is only logged.)
                if let Err(e) = img.encode().and_then(|png| crate::sys::write(&path, &png).map_err(Into::into)) {
                    eprintln!("[game] thumbnail {}: {e}", path.display());
                }
                None
            }
            Job::Photo { name, dirs, w, h, bytes } => {
                let mut img = Rgba::new(w, h);
                // (Rows come bottom-up from the read-back.)
                for y in 0..h {
                    let row = ((h - 1 - y) * w * 4) as usize;
                    for x in 0..w {
                        let i = row + (x * 4) as usize;
                        if let Some(px) = bytes.get(i..i + 3) {
                            img.set(x as i32, y as i32, [px[0], px[1], px[2], 255]);
                        }
                    }
                }
                let saved = img.encode().map_err(|e| e.to_string()).and_then(|png| {
                    let mut last = String::from("no folder to save it in");
                    for dir in &dirs {
                        match crate::sys::give_player(&dir.join(&name), &png) {
                            Ok(place) => return Ok(place),
                            Err(e) => last = e.to_string(),
                        }
                    }
                    Err(last)
                });
                if let Err(e) = &saved {
                    eprintln!("[game] photo {name}: {e}");
                }
                Some(Done::Photo(saved))
            }
        }
    }
}

/// The writer: one thread, made when the first job comes, ended (its jobs done) when the game is.
#[derive(Default)]
pub(super) struct Writer {
    #[cfg(not(target_arch = "wasm32"))]
    thread: Option<native::Thread>,
    /// What came of jobs done at once (the web, or no thread could be made).
    done: Vec<Done>,
}

impl Writer {
    /// Hands `job` over: natively to the thread (in order after the ones before), on the web
    /// done at once.
    pub(super) fn send(&mut self, job: Job) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.thread.is_none() {
                self.thread = native::Thread::start();
            }
            let job = match &self.thread {
                Some(t) => match t.send(job) {
                    Ok(()) => return,
                    Err(job) => job,
                },
                None => job,
            };
            // (No thread: the work is done here, as on the web.)
            self.done.extend(job.run());
        }
        #[cfg(target_arch = "wasm32")]
        self.done.extend(job.run());
    }

    /// What finished since the last call, in order.
    pub(super) fn finished(&mut self) -> Vec<Done> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(t) = &self.thread {
            self.done.extend(t.finished());
        }
        std::mem::take(&mut self.done)
    }

    /// Waits until every job handed over is done (its file written or failed): before reading
    /// what was written, and when the game ends.
    pub(super) fn wait(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(t) = &self.thread {
            t.wait();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::sync::{Arc, Condvar, Mutex};

    use super::{Done, Job};

    /// The thread, the jobs not yet done (a count with its signal) and what came of them.
    pub(super) struct Thread {
        jobs: Option<Sender<Job>>,
        done: Receiver<Done>,
        left: Arc<(Mutex<usize>, Condvar)>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl Thread {
        /// `None` when the system gives no thread (the work is then done at once).
        pub(super) fn start() -> Option<Thread> {
            let (jobs, rx) = channel::<Job>();
            let (tx, done) = channel::<Done>();
            let left = Arc::new((Mutex::new(0usize), Condvar::new()));
            let count = left.clone();
            let handle = std::thread::Builder::new()
                .name("rustpg2d-writer".into())
                .spawn(move || {
                    for job in rx {
                        if let Some(d) = job.run() {
                            let _ = tx.send(d);
                        }
                        let (n, signal) = &*count;
                        let mut n = n.lock().unwrap_or_else(|p| p.into_inner());
                        *n = n.saturating_sub(1);
                        signal.notify_all();
                    }
                })
                .map_err(|e| eprintln!("[game] no writer thread ({e}): files are written at once"))
                .ok()?;
            Some(Thread { jobs: Some(jobs), done, left, handle: Some(handle) })
        }

        /// Hands `job` over; gives it back when the thread is gone.
        pub(super) fn send(&self, job: Job) -> Result<(), Job> {
            let Some(jobs) = &self.jobs else { return Err(job) };
            *self.left.0.lock().unwrap_or_else(|p| p.into_inner()) += 1;
            jobs.send(job).map_err(|e| {
                let mut n = self.left.0.lock().unwrap_or_else(|p| p.into_inner());
                *n = n.saturating_sub(1);
                e.0
            })
        }

        pub(super) fn finished(&self) -> Vec<Done> {
            self.done.try_iter().collect()
        }

        pub(super) fn wait(&self) {
            let (n, signal) = &*self.left;
            let mut n = n.lock().unwrap_or_else(|p| p.into_inner());
            while *n > 0 {
                n = signal.wait(n).unwrap_or_else(|p| p.into_inner());
            }
        }
    }

    impl Drop for Thread {
        /// The jobs handed over are done before the game is gone (closing waits for a save).
        fn drop(&mut self) {
            self.jobs = None;
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rustpg2d_writer_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Files are written in the order handed over (the last of the same path wins), whole, and
    /// `wait` returns once they are.
    #[test]
    fn jobs_are_written_in_order_and_waited_for() {
        let dir = scratch("order");
        let mut w = Writer::default();
        for k in 0..20u32 {
            w.send(Job::File { path: dir.join("slot.ron"), bytes: format!("save {k}").into_bytes(), what: "test".into() });
        }
        w.send(Job::Thumbnail { path: dir.join("slot.png"), w: 4, h: 4, bytes: vec![200; 64] });
        w.wait();
        assert_eq!(std::fs::read_to_string(dir.join("slot.ron")).unwrap(), "save 19");
        let png = std::fs::read(dir.join("slot.png")).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        assert!(!dir.join("slot.ron.tmp").exists(), "nothing is left beside the file");
        assert!(w.finished().is_empty(), "nothing to say when all went well");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A write that fails is said, and the game goes on; a photo says where it went, the second
    /// folder when the first can't be written.
    #[test]
    fn failures_are_said_and_photos_fall_back() {
        let dir = scratch("fail");
        // (A file where a folder should be: nothing can be written under it.)
        std::fs::write(dir.join("blocked"), b"x").unwrap();
        let mut w = Writer::default();
        w.send(Job::File { path: dir.join("blocked").join("quick.ron"), bytes: b"x".to_vec(), what: "the save quick".into() });
        w.send(Job::Photo { name: "p.png".into(), dirs: vec![dir.join("blocked").join("pics"), dir.join("photos")], w: 2, h: 2, bytes: vec![9; 16] });
        w.wait();
        let done = w.finished();
        assert!(matches!(&done[0], Done::Failed(m) if m.starts_with("Save failed")), "{done:?}");
        assert_eq!(done[1], Done::Photo(Ok(dir.join("photos").join("p.png").display().to_string())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Dropping the writer finishes what it was handed (the game closed right after a save).
    #[test]
    fn dropping_waits_for_the_jobs() {
        let dir = scratch("drop");
        let mut w = Writer::default();
        let big = vec![7u8; 8 << 20];
        w.send(Job::File { path: dir.join("big.ron"), bytes: big.clone(), what: "test".into() });
        drop(w);
        assert_eq!(std::fs::read(dir.join("big.ron")).unwrap().len(), big.len());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
