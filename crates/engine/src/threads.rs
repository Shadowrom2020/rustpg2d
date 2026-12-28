//! Work spread over threads of the standard library: how many are used, and a list worked off side by
//! side ([`run_side_by_side`]). Below everything that loads: sounds, buildings' pictures, the
//! renderer (whose queue beside the frame is `render::loading`).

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
    let said = crate::say::here();
    let parts: Vec<Vec<(usize, R)>> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    // (What they say is said by who asked.)
                    let _said = said.as_ref().map(crate::say::List::enter);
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

    #[test]
    fn side_by_side_keeps_the_order() {
        let items: Vec<usize> = (0..100).collect();
        assert_eq!(run_side_by_side(&items, 6, &|i| i * 2), items.iter().map(|i| i * 2).collect::<Vec<_>>());
        assert_eq!(run_side_by_side(&items, 1, &|i| i + 1)[99], 100);
    }
}
