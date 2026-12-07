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
            // Sort keys for deterministic output (HashMap order is non-deterministic).
            let mut entries: Vec<_> = d.iter().collect();
            entries.sort_by(|a, b| {
                let ka = match a.0 {
                    DictKey::None => "null".to_string(),
                    DictKey::Bool(v) => if *v { "true" } else { "false" }.to_string(),
                    DictKey::Int(v) => v.to_string(),
                    DictKey::Float(bits) => f64::from_bits(*bits).to_string(),
                    DictKey::Str(ref v) => v.clone(),
                };
                let kb = match b.0 {
                    DictKey::None => "null".to_string(),
                    DictKey::Bool(v) => if *v { "true" } else { "false" }.to_string(),
                    DictKey::Int(v) => v.to_string(),
                    DictKey::Float(bits) => f64::from_bits(*bits).to_string(),
                    DictKey::Str(ref v) => v.clone(),
                };
                ka.cmp(&kb)
            });
            for (i, (k, v)) in entries.iter().enumerate() {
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
    skip_ws(&mut chars);
    if chars.peek().is_some() {
        return Err(format!("unexpected character: {}", chars.peek().unwrap()));
    }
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
            expect_chars(chars, "ull")?;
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
        Some(c) if c.is_ascii_digit() || c == '-' => {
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
        if c.is_ascii_digit() || *c == '.' || *c == 'e' || *c == 'E' || *c == '+' || *c == '-' {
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

#[cfg(test)]
mod tests {
    use super::*;
    use tarvos_val::TarvosVal;

    fn v_none() -> TarvosVal {
        TarvosVal::None
    }

    fn v_bool(b: bool) -> TarvosVal {
        TarvosVal::Bool(b)
    }

    fn v_int(i: i64) -> TarvosVal {
        TarvosVal::Int(i)
    }

    fn v_float(f: f64) -> TarvosVal {
        TarvosVal::Float(f)
    }

    fn v_str(s: &str) -> TarvosVal {
        TarvosVal::Str(s.to_string())
    }

    fn v_list(items: Vec<TarvosVal>) -> TarvosVal {
        TarvosVal::List(Rc::new(RefCell::new(items)))
    }

    fn v_dict(entries: Vec<(&str, TarvosVal)>) -> TarvosVal {
        let map: std::collections::HashMap<DictKey, TarvosVal> = entries
            .into_iter()
            .map(|(k, v)| (DictKey::Str(k.to_string()), v))
            .collect();
        TarvosVal::Dict(Rc::new(RefCell::new(map)))
    }

    fn assert_roundtrip(original: &str) {
        let parsed =
            loads(original).unwrap_or_else(|e| panic!("parse failed for '{original}': {e}"));
        let serialized = dumps(&parsed, 0);
        let reparsed = loads(&serialized)
            .unwrap_or_else(|e| panic!("re-parse failed for serialized '{serialized}': {e}"));
        assert_eq!(parsed, reparsed, "round-trip mismatch for '{original}'");
    }

    // ========================================================================
    // dumps — primitive values
    // ========================================================================

    #[test]
    fn dumps_none() {
        assert_eq!(dumps(&v_none(), 0), "null");
    }

    #[test]
    fn dumps_bool() {
        assert_eq!(dumps(&v_bool(true), 0), "true");
        assert_eq!(dumps(&v_bool(false), 0), "false");
    }

    #[test]
    fn dumps_int() {
        assert_eq!(dumps(&v_int(0), 0), "0");
        assert_eq!(dumps(&v_int(42), 0), "42");
        assert_eq!(dumps(&v_int(-7), 0), "-7");
        assert_eq!(dumps(&v_int(i64::MAX), 0), "9223372036854775807");
        assert_eq!(dumps(&v_int(i64::MIN), 0), "-9223372036854775808");
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn dumps_float() {
        assert_eq!(dumps(&v_float(0.0), 0), "0");
        assert_eq!(dumps(&v_float(3.14), 0), "3.14");
        assert_eq!(dumps(&v_float(-2.5), 0), "-2.5");
        assert_eq!(dumps(&v_float(1e10), 0), "10000000000");
        assert!(dumps(&v_float(f64::NAN), 0) == "NaN");
    }

    #[test]
    fn dumps_string() {
        assert_eq!(dumps(&v_str("hello"), 0), "\"hello\"");
        assert_eq!(dumps(&v_str(""), 0), "\"\"");
        assert_eq!(dumps(&v_str("say \"hi\""), 0), "\"say \\\"hi\\\"\"");
        assert_eq!(dumps(&v_str("back\\slash"), 0), "\"back\\\\slash\"");
        assert_eq!(dumps(&v_str("line1\nline2"), 0), "\"line1\\nline2\"");
        assert_eq!(dumps(&v_str("tab\there"), 0), "\"tab\\there\"");
        assert_eq!(dumps(&v_str("cr\r\n"), 0), "\"cr\\r\\n\"");
    }

    #[test]
    fn dumps_string_control_chars() {
        let s = v_str("\u{0001}");
        let dumped = dumps(&s, 0);
        assert!(
            dumped.contains("\\u0001"),
            "expected \\u0001 escape, got {dumped}"
        );
    }

    // ========================================================================
    // dumps — collections
    // ========================================================================

    #[test]
    fn dumps_empty_list() {
        assert_eq!(dumps(&v_list(vec![]), 0), "[]");
    }

    #[test]
    fn dumps_list() {
        let l = v_list(vec![v_int(1), v_int(2), v_int(3)]);
        assert_eq!(dumps(&l, 0), "[1,2,3]");
    }

    #[test]
    fn dumps_nested_list() {
        let inner = v_list(vec![v_int(1), v_int(2)]);
        let outer = v_list(vec![inner, v_int(3)]);
        assert_eq!(dumps(&outer, 0), "[[1,2],3]");
    }

    #[test]
    fn dumps_empty_dict() {
        assert_eq!(dumps(&v_dict(vec![]), 0), "{}");
    }

    #[test]
    fn dumps_dict() {
        let d = v_dict(vec![("a", v_int(1)), ("b", v_int(2))]);
        assert_eq!(dumps(&d, 0), "{\"a\":1,\"b\":2}");
    }

    #[test]
    fn dumps_nested_dict() {
        let inner = v_dict(vec![("x", v_int(1))]);
        let outer = v_dict(vec![("inner", inner)]);
        assert_eq!(dumps(&outer, 0), "{\"inner\":{\"x\":1}}");
    }

    #[test]
    fn dumps_mixed_collection() {
        let l = v_list(vec![
            v_int(1),
            v_str("two"),
            v_bool(true),
            v_none(),
            v_dict(vec![("nested", v_float(3.5))]),
        ]);
        assert_eq!(dumps(&l, 0), "[1,\"two\",true,null,{\"nested\":3.5}]");
    }

    #[test]
    fn dumps_tuple() {
        let t = TarvosVal::Tuple(Rc::new(RefCell::new(vec![v_int(1), v_str("x")])));
        assert_eq!(dumps(&t, 0), "(1,\"x\")");
    }

    #[test]
    fn dumps_set() {
        let s = TarvosVal::Set(Rc::new(RefCell::new(vec![v_int(1), v_int(2)])));
        assert_eq!(dumps(&s, 0), "[1,2]");
    }

    #[test]
    fn dumps_func_and_object() {
        let f = TarvosVal::Func(Rc::new(RefCell::new(|_| v_none())));
        assert_eq!(dumps(&f, 0), "<function>");

        let o = TarvosVal::Object(Rc::new(RefCell::new(std::collections::HashMap::new())));
        assert_eq!(dumps(&o, 0), "<object>");
    }

    // ========================================================================
    // dumps — indentation
    // ========================================================================

    #[test]
    fn dumps_indent_list() {
        let l = v_list(vec![v_int(1), v_int(2)]);
        let dumped = dumps(&l, 2);
        assert!(dumped.starts_with("[\n  "));
        assert!(dumped.ends_with("\n ]"));
        assert!(dumped.contains("1"));
        assert!(dumped.contains("2"));
    }

    #[test]
    fn dumps_indent_dict() {
        let d = v_dict(vec![("a", v_int(1)), ("b", v_int(2))]);
        let dumped = dumps(&d, 2);
        assert!(dumped.starts_with("{\n  "));
        assert!(dumped.ends_with("\n }"));
        assert!(dumped.contains("\"a\":"));
        assert!(dumped.contains("\"b\":"));
    }

    #[test]
    fn dumps_indent_zero_is_compact() {
        let d = v_dict(vec![("a", v_int(1))]);
        assert_eq!(dumps(&d, 0), "{\"a\":1}");
        assert_eq!(dumps(&d, 1), "{\n \"a\": 1\n}");
    }

    // ========================================================================
    // loads — primitive values
    // ========================================================================

    #[test]
    fn loads_null() {
        assert_eq!(loads("null"), Ok(v_none()));
        assert_eq!(loads("  null  "), Ok(v_none()));
    }

    #[test]
    fn loads_bool() {
        assert_eq!(loads("true"), Ok(v_bool(true)));
        assert_eq!(loads("false"), Ok(v_bool(false)));
        assert_eq!(loads("  true  "), Ok(v_bool(true)));
        assert_eq!(loads("  false  "), Ok(v_bool(false)));
    }

    #[test]
    fn loads_int() {
        assert_eq!(loads("0"), Ok(v_int(0)));
        assert_eq!(loads("42"), Ok(v_int(42)));
        assert_eq!(loads("-7"), Ok(v_int(-7)));
        assert_eq!(loads("  123  "), Ok(v_int(123)));
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn loads_float() {
        assert_eq!(loads("0.0"), Ok(v_float(0.0)));
        assert_eq!(loads("3.14"), Ok(v_float(3.14)));
        assert_eq!(loads("-2.5"), Ok(v_float(-2.5)));
        assert_eq!(loads("1e10"), Ok(v_float(1e10)));
    }

    #[test]
    fn loads_string() {
        assert_eq!(loads("\"hello\""), Ok(v_str("hello")));
        assert_eq!(loads("\"\""), Ok(v_str("")));
        assert_eq!(loads("\"say \\\"hi\\\"\""), Ok(v_str("say \"hi\"")));
        assert_eq!(loads("\"back\\\\slash\""), Ok(v_str("back\\slash")));
        assert_eq!(loads("\"line1\\nline2\""), Ok(v_str("line1\nline2")));
        assert_eq!(loads("\"tab\\there\""), Ok(v_str("tab\there")));
    }

    #[test]
    fn loads_unicode_escape() {
        assert_eq!(loads("\"\\u0041\""), Ok(v_str("A")));
        assert_eq!(loads("\"\\u00e9\""), Ok(v_str("é")));
    }

    // ========================================================================
    // loads — collections
    // ========================================================================

    #[test]
    fn loads_empty_list() {
        assert_eq!(loads("[]"), Ok(v_list(vec![])));
    }

    #[test]
    fn loads_list() {
        assert_eq!(
            loads("[1,2,3]"),
            Ok(v_list(vec![v_int(1), v_int(2), v_int(3)]))
        );
    }

    #[test]
    fn loads_nested_list() {
        assert_eq!(
            loads("[[1,2],3]"),
            Ok(v_list(vec![v_list(vec![v_int(1), v_int(2)]), v_int(3),]))
        );
    }

    #[test]
    fn loads_empty_dict() {
        assert_eq!(loads("{}"), Ok(v_dict(vec![])));
    }

    #[test]
    fn loads_dict() {
        assert_eq!(
            loads("{\"a\":1,\"b\":2}"),
            Ok(v_dict(vec![("a", v_int(1)), ("b", v_int(2))]))
        );
    }

    #[test]
    fn loads_nested_dict() {
        assert_eq!(
            loads("{\"inner\":{\"x\":1}}"),
            Ok(v_dict(vec![("inner", v_dict(vec![("x", v_int(1))]))]))
        );
    }

    #[test]
    fn loads_mixed_collection() {
        let json = "[1,\"two\",true,null,{\"nested\":3.5}]";
        assert_eq!(
            loads(json),
            Ok(v_list(vec![
                v_int(1),
                v_str("two"),
                v_bool(true),
                v_none(),
                v_dict(vec![("nested", v_float(3.5))]),
            ]))
        );
    }

    // ========================================================================
    // loads — whitespace
    // ========================================================================

    #[test]
    fn loads_whitespace_between_tokens() {
        assert_eq!(
            loads("{ \"a\" : 1 , \"b\" : 2 }"),
            Ok(v_dict(vec![("a", v_int(1)), ("b", v_int(2))]))
        );
        assert_eq!(
            loads("[ 1 , 2 , 3 ]"),
            Ok(v_list(vec![v_int(1), v_int(2), v_int(3)]))
        );
    }

    #[test]
    fn loads_newlines_and_tabs() {
        assert_eq!(
            loads("{\n\t\"a\": 1,\n\t\"b\": 2\n}"),
            Ok(v_dict(vec![("a", v_int(1)), ("b", v_int(2))]))
        );
    }

    // ========================================================================
    // loads — errors
    // ========================================================================

    #[test]
    fn loads_empty_input_error() {
        let err = loads("").unwrap_err();
        assert!(err.contains("unexpected end of input"), "got: {err}");
    }

    #[test]
    fn loads_whitespace_only_error() {
        let err = loads("   ").unwrap_err();
        assert!(err.contains("unexpected end of input"), "got: {err}");
    }

    #[test]
    fn loads_invalid_null() {
        let err = loads("nul").unwrap_err();
        assert!(err.contains("expected 'l'"), "got: {err}");
    }

    #[test]
    fn loads_invalid_true() {
        let err = loads("tru").unwrap_err();
        assert!(err.contains("expected 'e'"), "got: {err}");
    }

    #[test]
    fn loads_invalid_false() {
        let err = loads("fals").unwrap_err();
        assert!(err.contains("expected 'e'"), "got: {err}");
    }

    #[test]
    fn loads_unterminated_string() {
        let err = loads("\"hello").unwrap_err();
        assert!(err.contains("unterminated string"), "got: {err}");
    }

    #[test]
    fn loads_unterminated_array() {
        let err = loads("[1,2").unwrap_err();
        assert!(err.contains("expected , or ]"), "got: {err}");
    }

    #[test]
    fn loads_unterminated_object() {
        let err = loads("{\"a\":1").unwrap_err();
        assert!(err.contains("expected , or }"), "got: {err}");
    }

    #[test]
    fn loads_unexpected_character() {
        let err = loads("?").unwrap_err();
        assert!(err.contains("unexpected character: ?"), "got: {err}");
    }

    #[test]
    fn loads_dict_key_must_be_string() {
        let err = loads("{1:2}").unwrap_err();
        assert!(err.contains("key must be string"), "got: {err}");
    }

    #[test]
    fn loads_missing_colon() {
        let err = loads("{\"a\" 1}").unwrap_err();
        assert!(err.contains("expected :"), "got: {err}");
    }

    #[test]
    fn loads_trailing_content() {
        let err = loads("1 2").unwrap_err();
        assert!(err.contains("unexpected character: 2"), "got: {err}");
    }

    // ========================================================================
    // round-trip
    // ========================================================================

    #[test]
    fn roundtrip_primitives() {
        for input in [
            "null", "true", "false", "0", "42", "-7", "3.14", "-2.5", "1e10",
        ] {
            assert_roundtrip(input);
        }
    }

    #[test]
    fn roundtrip_strings() {
        for input in [
            "\"hello\"",
            "\"\"",
            "\"say \\\"hi\\\"\"",
            "\"back\\\\slash\"",
            "\"line1\\nline2\"",
            "\"\\u0041\"",
        ] {
            assert_roundtrip(input);
        }
    }

    #[test]
    fn roundtrip_collections() {
        for input in [
            "[]",
            "[1,2,3]",
            "[[1,2],3]",
            "{}",
            "{\"a\":1,\"b\":2}",
            "{\"inner\":{\"x\":1}}",
            "[1,\"two\",true,null,{\"nested\":3.5}]",
        ] {
            assert_roundtrip(input);
        }
    }

    #[test]
    fn roundtrip_whitespace_variants() {
        let variants = [
            "[ 1 , 2 , 3 ]",
            "{ \"a\" : 1 , \"b\" : 2 }",
            "{\n\t\"a\": 1,\n\t\"b\": 2\n}",
        ];
        for input in variants {
            assert_roundtrip(input);
        }
    }

    #[test]
    fn roundtrip_deeply_nested() {
        let json = "{\"a\":[1,{\"b\":[2,{\"c\":3}]}]}";
        assert_roundtrip(json);
    }
}
