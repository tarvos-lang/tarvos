//! Lightweight eval/exec evaluator.
//! Tree-shaken: binaries not using eval pay 0 bytes.

use crate::TarvosVal;
use tarvos_val::str_repr;

/// Lightweight expression evaluator bound to a symbol table.
pub fn eval_expr(
    expr: &str,
    locals: &std::collections::HashMap<String, TarvosVal>,
) -> Option<TarvosVal> {
    let trimmed = expr.trim();
    if let Ok(n) = trimmed.parse::<i64>() {
        return Some(TarvosVal::Int(n));
    }
    if let Ok(f) = trimmed.parse::<f64>() {
        return Some(TarvosVal::Float(f));
    }
    // Variable lookup
    if let Some(v) = locals.get(trimmed) {
        return Some(v.clone());
    }
    // Simple arithmetic
    if let Some(calc) = calc_expr(trimmed, locals) {
        return Some(calc);
    }
    None
}

fn calc_expr(s: &str, _locals: &std::collections::HashMap<String, TarvosVal>) -> Option<TarvosVal> {
    // Strip whitespace
    let s = s.replace(' ', "");
    // Find top-level + or - at depth 0
    let chars: Vec<char> = s.chars().collect();
    let mut depth = 0usize;
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0
            && (c == '+' || c == '-')
            && i > 0
            && chars[i - 1] != '*'
            && chars[i - 1] != '/'
            && chars[i - 1] != '%'
            && !(i > 1 && chars[i - 1] == '*' && chars[i - 2] == '*')
            && (i == 0
                || !chars[i - 1].is_ascii_digit()
                    && chars[i - 1] != '.'
                    && chars[i - 1] != '('
                    && chars[i - 1] != '-')
        {
            let left = &s[..i];
            let right = &s[i + 1..];
            let l = parse_val(left)?;
            let r = parse_val(right)?;
            return Some(match c {
                '+' => add_vals(l, r),
                '-' => sub_vals(l, r),
                _ => unreachable!(),
            });
        }
    }
    None
}

fn parse_val(s: &str) -> Option<TarvosVal> {
    if let Ok(i) = s.parse::<i64>() {
        Some(TarvosVal::Int(i))
    } else if let Ok(f) = s.parse::<f64>() {
        Some(TarvosVal::Float(f))
    } else if let Some(v) = s
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"').map(|s| s.to_string()))
    {
        Some(TarvosVal::Str(v))
    } else {
        None
    }
}

fn add_vals(a: TarvosVal, b: TarvosVal) -> TarvosVal {
    let (a_c, b_c) = (a.clone(), b.clone());
    match (a, b) {
        (TarvosVal::Int(x), TarvosVal::Int(y)) => TarvosVal::Int(x + y),
        (TarvosVal::Float(x), TarvosVal::Float(y)) => TarvosVal::Float(x + y),
        (TarvosVal::Str(x), TarvosVal::Str(y)) => TarvosVal::Str(x + &y),
        _ => TarvosVal::Str(format!("{}{}", str_repr(&a_c), str_repr(&b_c))),
    }
}

fn sub_vals(a: TarvosVal, b: TarvosVal) -> TarvosVal {
    let (a_c, b_c) = (a.clone(), b.clone());
    match (a, b) {
        (TarvosVal::Int(x), TarvosVal::Int(y)) => TarvosVal::Int(x - y),
        (TarvosVal::Float(x), TarvosVal::Float(y)) => TarvosVal::Float(x - y),
        _ => TarvosVal::Str(format!("{}{}", str_repr(&a_c), str_repr(&b_c))),
    }
}
