//! Random numbers that follow a seed (loot, where monsters stand, who wanders where): `quad-rand`'s
//! small generator, the same numbers for the same seed as macroquad's `rand`. One is in place on
//! each thread; a game brings its own ([`exchange`]), so two games in one process don't take each
//! other's numbers.

use std::cell::RefCell;

pub use quad_rand::{RandGenerator, RandomRange};

thread_local! {
    static NOW: RefCell<RandGenerator> = const { RefCell::new(RandGenerator::new()) };
}

/// Makes the numbers of the generator in place repeat from here on.
pub fn srand(seed: u64) {
    NOW.with_borrow(|g| g.srand(seed));
}

/// A number in the range 0 to `u32::MAX`.
pub fn rand() -> u32 {
    NOW.with_borrow(|g| g.rand())
}

/// A number from `low` to below `high`.
pub fn gen_range<T: RandomRange>(low: T, high: T) -> T {
    NOW.with_borrow(|g| g.gen_range(low, high))
}

/// Puts `g` in place on this thread and the one that was there into `g`.
pub fn exchange(g: &mut RandGenerator) {
    NOW.with_borrow_mut(|now| std::mem::swap(now, g));
}
