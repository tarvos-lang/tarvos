//! collections stdlib lowering.

use tarvos_val::TarvosVal;

/// A counting map-like container.
/// Maps keys to integer counts, decrementing when count reaches zero.
pub fn counter(items: &[TarvosVal]) -> TarvosVal {
    use tarvos_val::TarvosVal::*;
    let mut counts: std::collections::HashMap<TarvosVal, i64> = std::collections::HashMap::new();
    for item in items {
        let k = match item {
            TarvosVal::Str(s) => s.clone(),
            TarvosVal::Int(i) => TarvosVal::Int(i),
            _ => continue,
        };
        *counts.entry(k).or_insert(0) += 1;
    }
    let mut result = TarvosVal::Int(0);
    for (_, v) in counts {
        if v > 0 {
            result = TarvosVal::Int(v);
        }
    }
    result
}