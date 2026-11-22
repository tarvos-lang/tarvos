//! Tarvos eval: lightweight expression evaluator.
//! Tree-shaken: only compiled when user code uses eval/exec.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tarvos_val::{str_repr, TarvosVal};

pub mod eval;

/// Re-export the main eval function for convenience.
pub use eval::eval_expr;

/// Initialize the eval environment with Python builtins.
pub fn builtins() -> HashMap<String, TarvosVal> {
    let mut env = HashMap::new();
    env.insert("None".to_string(), TarvosVal::None);
    env.insert("True".to_string(), TarvosVal::Bool(true));
    env.insert("False".to_string(), TarvosVal::Bool(false));
    env.insert(
        "print".to_string(),
        TarvosVal::Func(Rc::new(RefCell::new(|args: Vec<TarvosVal>| {
            for a in args {
                print!("{}", str_repr(&a));
            }
            TarvosVal::None
        }))),
    );
    env.insert(
        "len".to_string(),
        TarvosVal::Func(Rc::new(RefCell::new(|args: Vec<TarvosVal>| {
            args.first()
                .and_then(|a| a.len())
                .map(|l| TarvosVal::Int(l as i64))
                .unwrap_or(TarvosVal::Int(0))
        }))),
    );
    env
}
