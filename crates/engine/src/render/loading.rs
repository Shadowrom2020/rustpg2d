//! Loading beside the frame: a queue of things to read and make from their files (a 3D model
//! parsed, its texture downsized and reduced), worked off by threads of the standard library,
//! and handed to the main thread whole. What the queue makes is plain CPU data: only the main thread makes textures from
//! it (gfx's graphics context lives on the main thread and refuses any other).
//!
//! A thing asked for is made once: asked while the queue still waits for it, the asker makes it
//! itself; asked while a worker makes it, the asker waits for that worker. A failure is handed
//! over like a success (the error), so whoever installs it says it once.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// Whether the game loads only what is asked for (`RUSTPG_LOAD=asked`: the engine's play tests, each
/// a game of its own for a few seconds): no model beside the frame for a map that may come
/// ([`super::model::Models::lazy`]), and of a texture nothing has drawn yet only its size read
/// (`super::waiting_picture`). What is drawn is the same, made in the frame that first asks for it.
pub fn only_asked() -> bool {
    std::env::var("RUSTPG_LOAD").is_ok_and(|v| v == "asked")
}

/// What makes a thing from its key (reading its files): the error says why not.
pub type Work<K, V> = Arc<dyn Fn(&K) -> Result<V, String> + Send + Sync>;

struct State<K, V> {
    /// Waiting, in order.
    todo: VecDeque<K>,
    /// Being made now (by a worker or by someone who asked).
    busy: HashSet<K>,
    /// Made by a worker and not handed over yet.
    done: HashMap<K, Result<V, String>>,
    /// The owner is gone: workers stop after what they are making.
    stop: bool,
    /// Background workers still running.
    workers: usize,
    /// Things made in all (tests).
    made: u64,
}

struct Inner<K, V> {
    state: Mutex<State<K, V>>,
    changed: Condvar,
    work: Work<K, V>,
}

impl<K, V> Inner<K, V> {
    fn lock(&self) -> MutexGuard<'_, State<K, V>> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The queue (see the module's notes). Dropping it stops its workers after what they are making.
pub struct Loader<K, V> {
    inner: Arc<Inner<K, V>>,
}

impl<K: Clone + Eq + Hash + Send + Sync + 'static, V: Send + 'static> Loader<K, V> {
    pub fn new(work: Work<K, V>) -> Self {
        let state = State { todo: VecDeque::new(), busy: HashSet::new(), done: HashMap::new(), stop: false, workers: 0, made: 0 };
        Loader { inner: Arc::new(Inner { state: Mutex::new(state), changed: Condvar::new(), work }) }
    }

    /// Makes `key` here, a panic of the maker caught (a broken file must not take the game down).
    fn make(work: &Work<K, V>, key: &K) -> Result<V, String> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(key))).unwrap_or_else(|_| Err("its file made the reader fail".into()))
    }

    /// Adds `keys` at the end of the queue (those queued, being made or made already are left).
    pub fn queue(&self, keys: impl IntoIterator<Item = K>) {
        let mut s = self.inner.lock();
        for k in keys {
            if !s.busy.contains(&k) && !s.done.contains_key(&k) && !s.todo.contains(&k) {
                s.todo.push_back(k);
            }
        }
        drop(s);
        self.inner.changed.notify_all();
    }

    /// Puts `keys` first in the queue, in their order (those being made or made already are left).
    pub fn queue_first(&self, keys: &[K]) {
        let mut s = self.inner.lock();
        for k in keys.iter().rev() {
            if !s.busy.contains(k) && !s.done.contains_key(k) {
                s.todo.retain(|q| q != k);
                s.todo.push_front(k.clone());
            }
        }
        drop(s);
        self.inner.changed.notify_all();
    }

    /// `key` made: taken from a worker that made it (or waiting for the one making it), else made
    /// here now (out of the queue).
    pub fn take(&self, key: &K) -> Result<V, String> {
        let mut s = self.inner.lock();
        loop {
            if let Some(r) = s.done.remove(key) {
                return r;
            }
            if !s.busy.contains(key) {
                break;
            }
            s = self.inner.changed.wait(s).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        s.todo.retain(|k| k != key);
        s.busy.insert(key.clone());
        drop(s);
        let r = Self::make(&self.inner.work, key);
        let mut s = self.inner.lock();
        s.busy.remove(key);
        s.made += 1;
        drop(s);
        self.inner.changed.notify_all();
        r
    }

    /// `keys` made, side by side on up to `threads` threads of the standard library: the queue's workers' results taken, those a worker is making waited
    /// for, the rest made now. In the order of `keys`.
    pub fn take_many(&self, keys: &[K], threads: usize) -> Vec<(K, Result<V, String>)> {
        // Claimed here: out of the queue, marked busy.
        let mut s = self.inner.lock();
        let mut mine = Vec::new();
        for k in keys {
            if !s.busy.contains(k) && !s.done.contains_key(k) && !mine.contains(k) {
                s.todo.retain(|q| q != k);
                s.busy.insert(k.clone());
                mine.push(k.clone());
            }
        }
        drop(s);
        let made = run_side_by_side(&mine, threads, &|k| Self::make(&self.inner.work, k));
        let mut s = self.inner.lock();
        for (k, r) in mine.iter().zip(made) {
            s.busy.remove(k);
            s.made += 1;
            s.done.insert(k.clone(), r);
        }
        drop(s);
        self.inner.changed.notify_all();
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for k in keys {
            if seen.insert(k.clone()) {
                out.push((k.clone(), self.take(k)));
            }
        }
        out
    }

    /// What workers made since the last call (the main thread installs it).
    pub fn drain(&self) -> Vec<(K, Result<V, String>)> {
        let mut s = self.inner.lock();
        if s.done.is_empty() {
            return Vec::new();
        }
        s.done.drain().collect()
    }

    /// Forgets what waits in the queue (what is being made is still handed over): nothing more
    /// is made beside the frame until something is queued again.
    pub fn forget_waiting(&self) {
        self.inner.lock().todo.clear();
    }

    /// Things waiting or being made.
    pub fn pending(&self) -> usize {
        let s = self.inner.lock();
        s.todo.len() + s.busy.len()
    }

    /// Things made in all (tests: made once however often asked).
    pub fn made(&self) -> u64 {
        self.inner.lock().made
    }

    /// Makes what waits in the queue here, in its order, until `secs` have passed (at least one
    /// thing when anything waits): tests. The results wait in
    /// [`Self::drain`].
    pub fn work_for(&self, secs: f64) {
        let start = crate::sys::now_secs();
        loop {
            let mut s = self.inner.lock();
            let Some(k) = s.todo.pop_front() else { return };
            s.busy.insert(k.clone());
            drop(s);
            let r = Self::make(&self.inner.work, &k);
            let mut s = self.inner.lock();
            s.busy.remove(&k);
            s.made += 1;
            s.done.insert(k, r);
            drop(s);
            self.inner.changed.notify_all();
            if crate::sys::now_secs() - start >= secs {
                return;
            }
        }
    }

    /// Starts `threads` workers beside the frame that make what waits in the queue, in its order,
    /// and end when it is empty.
    pub fn background(&self, threads: usize) {
        let mut s = self.inner.lock();
        let more = threads.saturating_sub(s.workers).min(s.todo.len());
        s.workers += more;
        drop(s);
        for _ in 0..more {
            let inner = self.inner.clone();
            WORKING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let spawned = std::thread::Builder::new().name("rustpg-loading".into()).spawn(move || {
                loop {
                    let mut s = inner.lock();
                    let next = if s.stop { None } else { s.todo.pop_front() };
                    let Some(k) = next else {
                        s.workers -= 1;
                        WORKING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        return;
                    };
                    s.busy.insert(k.clone());
                    drop(s);
                    let r = Self::make(&inner.work, &k);
                    let mut s = inner.lock();
                    s.busy.remove(&k);
                    s.made += 1;
                    if !s.stop {
                        s.done.insert(k, r);
                    }
                    drop(s);
                    inner.changed.notify_all();
                }
            });
            if spawned.is_err() {
                // (No thread: what waits is made when asked for.)
                self.inner.lock().workers -= 1;
                WORKING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            }
        }
    }
}

impl<K, V> Drop for Loader<K, V> {
    fn drop(&mut self) {
        let mut s = self.inner.lock();
        s.stop = true;
        s.todo.clear();
    }
}

/// Workers beside the frame running now, of every queue in the process.
static WORKING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many workers beside the frame are running now, of every queue in the process (tests wait
/// for what the window asked for beside its frames: what they made is handed over in the next
/// frame).
pub fn working() -> usize {
    WORKING.load(std::sync::atomic::Ordering::SeqCst)
}

/// Threads for loading at once (what a map needs before its first frame): the cores less one
/// for the rest of the system, at most eight.
pub fn threads_now() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(1).clamp(1, 8)
}

/// Threads loading beside the frame while the game plays: two, leaving the cores to the frame.
pub const THREADS_BESIDE: usize = 2;

/// `f` of every item of `items` on up to `threads` scoped threads (in sequence with one thread),
/// the results in the items' order.
pub fn run_side_by_side<T: Sync, R: Send>(items: &[T], threads: usize, f: &(dyn Fn(&T) -> R + Sync)) -> Vec<R> {
    let threads = threads.min(items.len());
    if threads <= 1 {
        return items.iter().map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<Option<R>> = (0..items.len()).map(|_| None).collect();
    let parts: Vec<Vec<(usize, R)>> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(i) else { return mine };
                        mine.push((i, f(item)));
                    }
                })
            })
            .collect();
        // (A worker that panicked: its items are made again below, here.)
        workers.into_iter().map(|w| w.join().unwrap_or_default()).collect()
    });
    for (i, r) in parts.into_iter().flatten() {
        out[i] = Some(r);
    }
    out.into_iter().zip(items).map(|(r, item)| r.unwrap_or_else(|| f(item))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A loader counting its work, and the order things were made in.
    type Counted = (Loader<String, usize>, Arc<AtomicUsize>, Arc<Mutex<Vec<String>>>);

    fn counting() -> Counted {
        let calls = Arc::new(AtomicUsize::new(0));
        let order = Arc::new(Mutex::new(Vec::new()));
        let (c, o) = (calls.clone(), order.clone());
        let work: Work<String, usize> = Arc::new(move |k: &String| {
            c.fetch_add(1, Ordering::SeqCst);
            o.lock().unwrap().push(k.clone());
            if k.starts_with("bad") {
                Err(format!("{k} is broken"))
            } else if k == "panics" {
                panic!("a reader failing")
            } else {
                Ok(k.len())
            }
        });
        (Loader::new(work), calls, order)
    }

    #[test]
    fn a_thing_asked_twice_is_made_once() {
        let (l, calls, _) = counting();
        l.queue(["abc".to_string(), "de".to_string()]);
        assert_eq!(l.take(&"abc".to_string()), Ok(3));
        // (Taken out of the queue: working it off doesn't make it again.)
        l.work_for(10.0);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        let drained = l.drain();
        assert_eq!(drained, vec![("de".to_string(), Ok(2))]);
        // Asked for together, as a map's needs: the made one is handed over, not made again.
        l.queue(["xyz".to_string()]);
        l.work_for(10.0);
        let got = l.take_many(&["xyz".to_string(), "xyz".to_string(), "q".to_string()], 4);
        assert_eq!(got, vec![("xyz".to_string(), Ok(3)), ("q".to_string(), Ok(1))]);
        assert_eq!(calls.load(Ordering::SeqCst), 4);
        assert_eq!(l.made(), 4);
        assert_eq!(l.pending(), 0);
    }

    #[test]
    fn a_failure_is_handed_over_once_and_a_panic_is_a_failure() {
        let (l, calls, _) = counting();
        let got = l.take_many(&["bad1".to_string(), "panics".to_string(), "ok".to_string()], 3);
        assert_eq!(got[0], ("bad1".to_string(), Err("bad1 is broken".to_string())));
        assert_eq!(got[1].1, Err("its file made the reader fail".to_string()));
        assert_eq!(got[2].1, Ok(2));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        // Nothing left over to be said again.
        assert!(l.drain().is_empty());
    }

    #[test]
    fn what_is_needed_first_is_made_first() {
        let (l, _, order) = counting();
        l.queue(["rest1".to_string(), "rest2".to_string(), "map1".to_string()]);
        // The map's needs, taken at once, come before the rest waiting in the queue.
        let _ = l.take_many(&["map1".to_string(), "map2".to_string()], 1);
        l.work_for(10.0);
        assert_eq!(*order.lock().unwrap(), ["map1", "map2", "rest1", "rest2"]);
    }

    #[test]
    fn workers_beside_the_frame_hand_everything_over() {
        let (l, calls, _) = counting();
        let keys: Vec<String> = (0..40).map(|k| format!("thing{k}")).collect();
        l.queue(keys.clone());
        l.background(3);
        // Asked for meanwhile: made once, by whoever came first.
        assert_eq!(l.take(&"thing39".to_string()), Ok(7));
        let mut got = HashMap::new();
        let start = std::time::Instant::now();
        while got.len() < 39 && start.elapsed().as_secs() < 30 {
            got.extend(l.drain());
            std::thread::yield_now();
        }
        assert_eq!(got.len(), 39, "every other thing handed over");
        assert_eq!(calls.load(Ordering::SeqCst), 40);
    }

    #[test]
    fn side_by_side_keeps_the_order() {
        let items: Vec<usize> = (0..100).collect();
        assert_eq!(run_side_by_side(&items, 6, &|i| i * 2), items.iter().map(|i| i * 2).collect::<Vec<_>>());
        assert_eq!(run_side_by_side(&items, 1, &|i| i + 1)[99], 100);
    }
}
