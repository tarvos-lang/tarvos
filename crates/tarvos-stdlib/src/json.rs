//! json stdlib lowering (zero-dependency recursive descent parser/serializer).

use crate::TarvosVal;
use std::cell::RefCell;
use std::rc::Rc;
use tarvos_val::DictKey;

pub fn dumps(v: &TarvosVal, indent: usize) -> String {
    let mut buf = String::with_capacity(64);
    append_json(&mut buf, v, indent);
    buf
}

fn append_json(buf: &mut String, v: &TarvosVal, indent: usize) {
    match v {
        TarvosVal::None => buf.push_str("null"),
        TarvosVal::Bool(b) => buf.push_str(if *b { "true" } else { "false" }),
        TarvosVal::Int(i) => buf.push_str(&i.to_string()),
        TarvosVal::Float(f) => {
            if f.is_nan() {
                buf.push_str("NaN");
            } else {
                buf.push_str(&f.to_string());
            }
        }
        TarvosVal::Str(s) => {
            buf.push('"');
            for c in s.chars() {
                match c {
                    '"' => buf.push_str("\\\""),
                    '\\' => buf.push_str("\\\\"),
                    '\n' => buf.push_str("\\n"),
                    '\r' => buf.push_str("\\r"),
                    '\t' => buf.push_str("\\t"),
                    c if c.is_control() => {
                        buf.push_str(&format!("\\u{:04x}", c as u32));
                    }
                    c => buf.push(c),
                }
            }
            buf.push('"');
        }
        TarvosVal::List(l) => {
            let l = l.borrow();
            buf.push('[');
            for (i, item) in l.iter().enumerate() {
                if i > 0 {
                    buf.push(',');
                }
                if indent > 0 {
                    buf.push('\n');
                    buf.push_str(&" ".repeat(indent));
                }
                append_json(buf, item, indent);
            }
            if indent > 0 {
                buf.push('\n');
                buf.push_str(&" ".repeat(indent.saturating_sub(1)));
            }
            buf.push(']');
        }
        TarvosVal::Dict(d) => {
            let d = d.borrow();
            buf.push('{');
            for (i, (k, v)) in d.iter().enumerate() {
                if i > 0 {
                    buf.push(',');
                }
                if indent > 0 {
                    buf.push('\n');
                    buf.push_str(&" ".repeat(indent));
                }
                let key = match k {
                    DictKey::None => "null".to_string(),
                    DictKey::Bool(value) => if *value { "true" } else { "false" }.to_string(),
                    DictKey::Int(value) => value.to_string(),
                    DictKey::Float(bits) => f64::from_bits(*bits).to_string(),
                    DictKey::Str(value) => value.clone(),
                };
                append_json(buf, &TarvosVal::Str(key), indent);
                buf.push(':');
                if indent > 0 {
                    buf.push(' ');
                }
                append_json(buf, v, indent);
            }
            if indent > 0 {
                buf.push('\n');
                buf.push_str(&" ".repeat(indent.saturating_sub(1)));
            }
            buf.push('}');
        }
        TarvosVal::Tuple(t) => {
            let t = t.borrow();
            buf.push('(');
            for (i, item) in t.iter().enumerate() {
                if i > 0 {
                    buf.push(',');
                }
                append_json(buf, item, indent);
            }
            buf.push(')');
        }
        TarvosVal::Set(s) => {
            let s = s.borrow();
            buf.push('[');
            for (i, item) in s.iter().enumerate() {
                if i > 0 {
                    buf.push(',');
                }
                append_json(buf, item, indent);
            }
            buf.push(']');
        }
        TarvosVal::Func(_) => buf.push_str("<function>"),
        TarvosVal::Object(_) => buf.push_str("<object>"),
    }
}
pub fn loads(s: &str) -> Result<TarvosVal, String> {
    let mut chars = s.chars().peekable();
    let result = parse_value(&mut chars)?;
    Ok(result)
}

fn skip_ws(chars: &mut std::iter::Peekable<std::str::Chars>) {
    while let Some(c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else {
            break;
        }
    }
}

fn parse_value(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<TarvosVal, String> {
    skip_ws(chars);
    match chars.next() {
        Some('n') => {
            expect_chars(chars, "on")?;
            Ok(TarvosVal::None)
        }
        Some('t') => {
            expect_chars(chars, "rue")?;
            Ok(TarvosVal::Bool(true))
        }
        Some('f') => {
            expect_chars(chars, "alse")?;
            Ok(TarvosVal::Bool(false))
        }
        Some('"') => parse_string(chars),
        Some(c) if c.is_digit(10) || c == '-' => {
            let num_str = collect_number(chars, c);
            if let Ok(f) = num_str.parse::<f64>() {
                Ok(TarvosVal::Float(f))
            } else {
                Ok(TarvosVal::Int(num_str.parse::<i64>().unwrap_or(0)))
            }
        }
        Some('[') => parse_array(chars),
        Some('{') => parse_object(chars),
        Some(c) => Err(format!("unexpected character: {}", c)),
        None => Err("unexpected end of input".to_string()),
    }
}

fn expect_chars(
    chars: &mut std::iter::Peekable<std::str::Chars>,
    expected: &str,
) -> Result<(), String> {
    for ec in expected.chars() {
        match chars.next() {
            Some(c) if c == ec => {}
            _ => return Err(format!("expected '{}'", ec)),
        }
    }
    Ok(())
}
fn collect_number(chars: &mut std::iter::Peekable<std::str::Chars>, first: char) -> String {
    let mut s = String::new();
    s.push(first);
    while let Some(c) = chars.peek() {
        if c.is_digit(10) || *c == '.' || *c == 'e' || *c == 'E' || *c == '+' || *c == '-' {
            s.push(chars.next().unwrap());
        } else {
            break;
        }
    }
    s
}

fn parse_string(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<TarvosVal, String> {
    let mut s = String::new();
    loop {
        match chars.next() {
            Some('"') => return Ok(TarvosVal::Str(s)),
            Some('\\') => match chars.next() {
                Some('"') => s.push('"'),
                Some('\\') => s.push('\\'),
                Some('n') => s.push('\n'),
                Some('r') => s.push('\r'),
                Some('t') => s.push('\t'),
                Some('u') => {
                    let mut cp = String::new();
                    for _ in 0..4 {
                        match chars.next() {
                            Some(h) => cp.push(h),
                            None => return Err("unterminated unicode escape".to_string()),
                        }
                    }
                    let codepoint =
                        u32::from_str_radix(&cp, 16).map_err(|_| "invalid unicode".to_string())?;
                    s.push(char::from_u32(codepoint).unwrap_or('?'));
                }
                Some(c) => s.push(c),
                None => return Err("unterminated escape".to_string()),
            },
            Some(c) => s.push(c),
            None => return Err("unterminated string".to_string()),
        }
    }
}

fn parse_array(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<TarvosVal, String> {
    let mut arr = Vec::new();
    skip_ws(chars);
    if chars.peek() == Some(&']') {
        chars.next();
        return Ok(TarvosVal::List(Rc::new(RefCell::new(arr))));
    }
    loop {
        arr.push(parse_value(chars)?);
        skip_ws(chars);
        match chars.next() {
            Some(',') => {}
            Some(']') => return Ok(TarvosVal::List(Rc::new(RefCell::new(arr)))),
            _ => return Err("expected , or ]".to_string()),
        }
    }
}

fn parse_object(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<TarvosVal, String> {
    let mut map = Vec::new();
    skip_ws(chars);
    if chars.peek() == Some(&'}') {
        chars.next();
        return Ok(TarvosVal::Dict(Rc::new(RefCell::new(
            map.into_iter().collect(),
        ))));
    }
    loop {
        let k = parse_value(chars)?;
        if let TarvosVal::Str(ks) = k {
            skip_ws(chars);
            if chars.next() != Some(':') {
                return Err("expected :".to_string());
            }
            skip_ws(chars);
            let v = parse_value(chars)?;
            map.push((DictKey::Str(ks), v));
        } else {
            return Err("key must be string".to_string());
        }
        skip_ws(chars);
        match chars.next() {
            Some(',') => {}
            Some('}') => {
                return Ok(TarvosVal::Dict(Rc::new(RefCell::new(
                    map.into_iter().collect(),
                ))))
            }
            _ => return Err("expected , or }".to_string()),
        }
    }
}
