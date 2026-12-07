//! Tarvos stdlib: native Python stdlib lowering.
//! Zero-dependency: pure Rust implementations of common stdlib modules.
//! Exposes only what user code actually uses (tree-shaken).

use std::cell::RefCell;
use std::rc::Rc;
use tarvos_val::TarvosVal;

pub mod json;
pub mod math;
pub mod os;
pub mod random;
pub mod statistics;
pub mod sys;
pub mod time;

/// Modules are re-exported by the `pub mod` declarations below.
/// Callable wrapper: calls a Rust closure from Python.
pub struct Callable {
    pub func: Rc<dyn Fn(Vec<TarvosVal>) -> TarvosVal>,
}

impl Callable {
    pub fn new<F>(f: F) -> Self
    where
        F: Fn(Vec<TarvosVal>) -> TarvosVal + 'static,
    {
        Callable { func: Rc::new(f) }
    }

    pub fn call(&self, args: Vec<TarvosVal>) -> TarvosVal {
        (self.func)(args)
    }
}

/// Create a TarvosVal::Func wrapper.
pub fn make_func<F>(f: F) -> TarvosVal
where
    F: Fn(Vec<TarvosVal>) -> TarvosVal + 'static,
{
    TarvosVal::Func(Rc::new(RefCell::new(f)))
}
