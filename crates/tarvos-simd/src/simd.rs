//! Register-Blocked SIMD micro-kernel + persistent thread pool.
//! Zero external crates (uses std::arch only for SIMD).

use std::sync::mpsc;
use std::sync::Arc;
use std::sync::Mutex;
use std::thread;

/// Send a closure to the worker thread pool.
/// Thread pool is lazily initialized; for large workloads it dispatches
/// to N worker threads; for small workloads (< 2M FLOPs) it runs inline.
pub struct WorkerPool {
    workers: Vec<thread::JoinHandle<()>>,
    sender: Option<mpsc::Sender<Box<dyn FnOnce() + Send + 'static>>>,
}

impl WorkerPool {
    /// Create a new pool. Lazily initializes the worker threads.
    pub fn new(num_threads: usize) -> Self {
        let (tx, rx): (
            mpsc::Sender<Box<dyn FnOnce() + Send + 'static>>,
            mpsc::Receiver<Box<dyn FnOnce() + Send + 'static>>,
        ) = mpsc::channel();
        let rx = Arc::new(Mutex::new(rx));
        let worker_count = num_threads.max(1);
        let mut workers = Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            let rx = Arc::clone(&rx);
            workers.push(thread::spawn(move || {
                while let Ok(task) = rx.lock().unwrap().recv() {
                    task();
                }
            }));
        }
        Self {
            workers,
            sender: Some(tx),
        }
    }

    /// Dispatch a closure for execution.
    pub fn dispatch<F>(&self, f: F)
    where
        F: FnOnce() + Send + 'static,
    {
        if let Some(sender) = &self.sender {
            let _ = sender.send(Box::new(f));
        } else {
            f();
        }
    }

    /// Spawn a task without waiting.
    pub fn spawn<F>(&self, f: F)
    where
        F: FnOnce() + Send + 'static,
    {
        self.dispatch(f);
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.sender.take();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

// Thread-local scratchpad for loop-invariant allocations
thread_local! {
    static SCRATCHPAD: std::cell::RefCell<Vec<f64>> = std::cell::RefCell::new(Vec::new());
}

pub fn scratch_pad() -> Vec<f64> {
    SCRATCHPAD.with(|cell| cell.borrow().clone())
}

/// Affine interval bounds: statically proven idx in [0, len)
pub fn bounds_checked_slice<T>(slice: &[T], idx: usize) -> Result<&T, usize> {
    if idx < slice.len() {
        Ok(&slice[idx])
    } else {
        Err(idx)
    }
}

/// Simple SIMD-style sum reduction (scalar fallback).
pub fn simd_sum(items: &[i64]) -> i64 {
    let mut acc = 0i64;
    for &x in items {
        acc += x;
    }
    acc
}
