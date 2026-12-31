//! The `.kryo` archive format behind Kryoto Permafrost.
//!
//! `freeze` turns a game folder into a repack. `thaw` installs one. With the default
//! `freeze` feature off, this crate is only what a setup needs to install.

#[cfg(feature = "freeze")]
pub mod benchmark;
pub mod codec;
pub mod format;
pub mod memory;
pub mod power;
pub mod progress;
pub mod thaw;
pub mod unwrap;
pub mod work_priority;

#[cfg(feature = "freeze")]
pub mod classify;
#[cfg(feature = "freeze")]
pub mod freeze;
#[cfg(feature = "freeze")]
pub mod scan;

use crate::progress::Progress;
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
    inside: Mutex<Inside>,
    freed: Condvar,
}

struct Inside {
    used: u64,
    /// What the PC had left for this work, all of it together.
    room: u64,
}

pub struct Held<'a> {
    gate: &'a MemoryGate,
    amount: u64,
}

impl MemoryGate {
    pub fn new(limit: u64) -> Self {
        MemoryGate {
            limit,
            free: None,
            inside: Mutex::new(Inside {
                used: 0,
                room: u64::MAX,
            }),
            freed: Condvar::new(),
        }
    }

    /// Also looks at what the PC has left: the budget is what somebody chose, and other
    /// programs do not know about it.
    pub fn watching(limit: u64, free: Option<fn() -> u64>) -> Self {
        MemoryGate {
            free,
            ..Self::new(limit)
        }
    }

    /// Waits for room while remaining responsive to pause and cancellation.
    ///
    /// The condition-variable wait is deliberately bounded. A worker waiting for memory
    /// must not prevent a cancelled operation from joining its worker threads.
    pub fn hold_with_checkpoint(&self, amount: u64, progress: &Progress) -> Result<Held<'_>> {
        let amount = amount.min(self.limit);
        loop {
            // Do this outside the gate mutex: a pause must not prevent another worker from
            // dropping its memory reservation.
            progress.checkpoint()?;
            let mut inside = self.inside.lock().unwrap();
            let free = self.free.map_or(u64::MAX, |free| free());
            inside.room = if inside.used == 0 {
                free
            } else {
                inside.room.max(free)
            };

            if inside.used == 0 {
                inside.used += amount;
                return Ok(Held { gate: self, amount });
            }

            let together = inside.used + amount;
            if together <= self.limit && together <= inside.room && amount <= free {
                inside.used += amount;
                return Ok(Held { gate: self, amount });
            }

            let (inside, _) = self
                .freed
                .wait_timeout(inside, Duration::from_millis(100))
                .unwrap();
            drop(inside);
        }
    }

    /// Waits for room. Something too big for the budget still runs, alone.
    pub fn hold(&self, amount: u64) -> Held<'_> {
        let amount = amount.min(self.limit);
        let mut inside = self.inside.lock().unwrap();
        loop {
            let free = self.free.map_or(u64::MAX, |free| free());
            // Work that has only just started has taken almost nothing yet, so what the PC
            // has left now still counts its share. What it had before any started does not.
            inside.room = if inside.used == 0 {
                free
            } else {
                inside.room.max(free)
            };
            // With nothing else running there is nothing to wait for.
            if inside.used == 0 {
                break;
            }
            let together = inside.used + amount;
            if together > self.limit {
                inside = self.freed.wait(inside).unwrap();
            } else if together > inside.room || amount > free {
                inside = self
                    .freed
                    .wait_timeout(inside, Duration::from_secs(2))
                    .unwrap()
                    .0;
            } else {
                break;
            }
        }
        inside.used += amount;
        Held { gate: self, amount }
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.gate.inside.lock().unwrap().used -= self.amount;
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

    #[test]
    fn memory_wait_can_be_cancelled() {
        let gate = MemoryGate::new(10);
        let progress = Progress::new();
        let held = gate.hold(10);

        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| gate.hold_with_checkpoint(10, &progress));
            std::thread::sleep(Duration::from_millis(50));
            progress.cancel();
            match waiting.join().unwrap() {
                Err(error) => {
                    assert!(error.downcast_ref::<crate::progress::Cancelled>().is_some());
                }
                Ok(_) => panic!("a cancelled memory wait unexpectedly acquired a reservation"),
            }
        });

        drop(held);
    }

    /// KB-0645: the blocks that start together each saw all of the PC's free memory, since
    /// none of them had taken theirs yet, and together they took more than there was.
    #[test]
    fn work_that_starts_together_shares_what_the_pc_has_left() {
        let gate = MemoryGate::watching(100, Some(|| 10));
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        parallel(8, 8, |_| {
            let _held = gate.hold(4);
            most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(50));
            now.fetch_sub(1, Ordering::SeqCst);
            Ok(())
        })
        .unwrap();
        assert_eq!(most.load(Ordering::SeqCst), 2);
    }
}
