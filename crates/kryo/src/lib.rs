//! The `.kryo` archive format behind Kryoto Permafrost.
//!
//! `freeze` turns a game folder into a repack. `thaw` installs one. With the default
//! `freeze` feature off, this crate is only what a setup needs to install.

pub mod codec;
pub mod format;
pub mod power;
pub mod progress;
pub mod thaw;
pub mod unwrap;

#[cfg(feature = "freeze")]
pub mod classify;
#[cfg(feature = "freeze")]
pub mod freeze;
#[cfg(feature = "freeze")]
pub mod scan;

use anyhow::Result;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// Runs `job(0..count)` on `threads` threads. The first error stops the rest and is returned.
pub fn parallel<F>(threads: usize, count: usize, job: F) -> Result<()>
where
    F: Fn(usize) -> Result<()> + Sync,
{
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let error = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(count).max(1) {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::SeqCst);
                if index >= count || failed.load(Ordering::SeqCst) {
                    return;
                }
                if let Err(e) = job(index) {
                    failed.store(true, Ordering::SeqCst);
                    error.lock().unwrap().get_or_insert(e);
                    return;
                }
            });
        }
    });
    match error.into_inner().unwrap() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Lets work run side by side only while it fits in a memory budget.
pub struct MemoryGate {
    limit: u64,
    free: Option<fn() -> u64>,
    used: Mutex<u64>,
    freed: Condvar,
}

pub struct Held<'a> {
    gate: &'a MemoryGate,
    amount: u64,
}

impl MemoryGate {
    pub fn new(limit: u64) -> Self {
        MemoryGate { limit, free: None, used: Mutex::new(0), freed: Condvar::new() }
    }

    /// Also looks at what the PC has left: the budget is what somebody chose, and other
    /// programs do not know about it.
    pub fn watching(limit: u64, free: Option<fn() -> u64>) -> Self {
        MemoryGate { free, ..Self::new(limit) }
    }

    /// Waits for room. Something too big for the budget still runs, alone.
    pub fn hold(&self, amount: u64) -> Held<'_> {
        let amount = amount.min(self.limit);
        let mut used = self.used.lock().unwrap();
        loop {
            // With nothing else running there is nothing to wait for.
            let short = *used > 0 && self.free.is_some_and(|free| free() < amount);
            if *used + amount > self.limit {
                used = self.freed.wait(used).unwrap();
            } else if short {
                used = self.freed.wait_timeout(used, Duration::from_secs(2)).unwrap().0;
            } else {
                break;
            }
        }
        *used += amount;
        Held { gate: self, amount }
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        *self.gate.used.lock().unwrap() -= self.amount;
        self.gate.freed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// KB-0645: with the highest settings every thread started a block at once, whatever
    /// the PC had left.
    #[test]
    fn work_waits_while_the_pc_is_short_of_memory_but_never_alone() {
        static FREE: AtomicUsize = AtomicUsize::new(1);
        let gate = MemoryGate::watching(100, Some(|| FREE.load(Ordering::SeqCst) as u64));
        let first = gate.hold(10);
        let started = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let _held = gate.hold(10);
                started.store(true, Ordering::SeqCst);
            });
            std::thread::sleep(Duration::from_millis(200));
            assert!(!started.load(Ordering::SeqCst));
            drop(first);
        });
        assert!(started.load(Ordering::SeqCst));
    }
}
