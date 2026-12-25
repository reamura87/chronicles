//! A few helper threads that share one piece of arithmetic at a time.
//!
//! A sentence is thousands of matrix products of some tens of microseconds
//! each, one after the other. Waking a sleeping thread costs about as much as
//! one product, so helpers wait awake for a moment between two of them, and
//! go to sleep as soon as the sentence is done.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;

/// How often a helper looks for new work before it goes to sleep.
const PATIENCE: usize = 4_000;

type Work<'a> = &'a (dyn Fn(usize) + Sync);

struct Shared {
    work: Mutex<Option<Work<'static>>>,
    round: AtomicUsize,
    next: AtomicUsize,
    parts: AtomicUsize,
    busy: AtomicUsize,
    asleep: AtomicUsize,
    failed: AtomicBool,
    stop: AtomicBool,
    bell: Condvar,
    gate: Mutex<()>,
}

pub struct Pool {
    shared: Arc<Shared>,
    helpers: Vec<JoinHandle<()>>,
}

impl Shared {
    /// Takes parts of the work until none are left.
    fn labour(&self, work: Work) {
        let parts = self.parts.load(Ordering::Relaxed);
        loop {
            let part = self.next.fetch_add(1, Ordering::Relaxed);
            if part >= parts {
                return;
            }
            if catch_unwind(AssertUnwindSafe(|| work(part))).is_err() {
                self.failed.store(true, Ordering::Relaxed);
            }
        }
    }

    fn help(&self) {
        let mut seen = 0;
        loop {
            let mut waited = 0;
            while self.round.load(Ordering::Acquire) == seen {
                waited += 1;
                if waited < PATIENCE {
                    std::hint::spin_loop();
                    continue;
                }
                let gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
                self.asleep.fetch_add(1, Ordering::SeqCst);
                let woken = self
                    .bell
                    .wait_while(gate, |()| self.round.load(Ordering::SeqCst) == seen);
                self.asleep.fetch_sub(1, Ordering::SeqCst);
                drop(woken);
            }
            seen += 1;
            if self.stop.load(Ordering::Relaxed) {
                return;
            }
            let work = *self.work.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(work) = work {
                self.labour(work);
            }
            self.busy.fetch_sub(1, Ordering::Release);
        }
    }

    fn ring(&self) {
        self.round.fetch_add(1, Ordering::SeqCst);
        if self.asleep.load(Ordering::SeqCst) > 0 {
            drop(self.gate.lock().unwrap_or_else(PoisonError::into_inner));
            self.bell.notify_all();
        }
    }
}

impl Pool {
    /// A pool that works on `threads` threads, the calling one included.
    pub fn new(threads: usize) -> Self {
        let shared = Arc::new(Shared {
            work: Mutex::new(None),
            round: AtomicUsize::new(0),
            next: AtomicUsize::new(0),
            parts: AtomicUsize::new(0),
            busy: AtomicUsize::new(0),
            asleep: AtomicUsize::new(0),
            failed: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            bell: Condvar::new(),
            gate: Mutex::new(()),
        });
        let helpers = (1..threads)
            .filter_map(|n| {
                let shared = Arc::clone(&shared);
                std::thread::Builder::new()
                    .name(format!("npc speech {n}"))
                    .spawn(move || shared.help())
                    .ok()
            })
            .collect();
        Self { shared, helpers }
    }

    /// Runs `work` once for every number below `parts`, and returns when all
    /// of them are done.
    pub fn run(&mut self, parts: usize, work: Work) {
        if parts <= 1 || self.helpers.is_empty() {
            (0..parts).for_each(work);
            return;
        }
        let shared = &*self.shared;
        // SAFETY: helpers use the borrow only between `ring` and the moment
        // `busy` falls to zero, and this function does not return before
        // that. `&mut self` keeps a second round from starting meanwhile.
        let lent = unsafe { std::mem::transmute::<Work<'_>, Work<'static>>(work) };
        *shared.work.lock().unwrap_or_else(PoisonError::into_inner) = Some(lent);
        shared.next.store(0, Ordering::Relaxed);
        shared.parts.store(parts, Ordering::Relaxed);
        shared.busy.store(self.helpers.len(), Ordering::Relaxed);
        shared.ring();
        shared.labour(work);
        let mut waited = 0_usize;
        while shared.busy.load(Ordering::Acquire) > 0 {
            waited += 1;
            if waited < PATIENCE {
                std::hint::spin_loop();
            } else {
                std::thread::yield_now();
            }
        }
        *shared.work.lock().unwrap_or_else(PoisonError::into_inner) = None;
        assert!(
            !shared.failed.swap(false, Ordering::Relaxed),
            "a speech thread failed"
        );
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.ring();
        for helper in self.helpers.drain(..) {
            let _ = helper.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_is_done_once_awake_or_asleep() {
        let mut pool = Pool::new(4);
        for round in 0..300 {
            let done: Vec<AtomicUsize> = (0..37).map(|_| AtomicUsize::new(0)).collect();
            pool.run(done.len(), &|n| {
                done[n].fetch_add(1, Ordering::Relaxed);
            });
            assert!(done.iter().all(|n| n.load(Ordering::Relaxed) == 1));
            if round % 100 == 0 {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }

    #[test]
    fn a_failing_part_is_reported_and_the_pool_survives() {
        let mut pool = Pool::new(3);
        let failed = catch_unwind(AssertUnwindSafe(|| {
            pool.run(8, &|n| assert!(n != 5));
        }));
        assert!(failed.is_err());
        let sum = AtomicUsize::new(0);
        pool.run(8, &|n| {
            sum.fetch_add(n, Ordering::Relaxed);
        });
        assert_eq!(sum.load(Ordering::Relaxed), 28);
    }
}
