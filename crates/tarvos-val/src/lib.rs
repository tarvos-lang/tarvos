//! TarvosVal - tagged dynamic value.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::convert::TryFrom;
use std::rc::Rc;

mod environment;
#[allow(unused_imports)]
pub use self::environment::Environment;
mod embed;
pub use self::embed::embedded_runtime_source;
pub enum TarvosVal {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Rc<RefCell<Vec<TarvosVal>>>),
    Tuple(Rc<RefCell<Vec<TarvosVal>>>),
    Dict(Rc<RefCell<HashMap<DictKey, TarvosVal>>>),
    Set(Rc<RefCell<Vec<TarvosVal>>>),
    Func(Rc<RefCell<dyn Fn(Vec<TarvosVal>) -> TarvosVal>>),
    Object(Rc<RefCell<HashMap<String, TarvosVal>>>),
}

#[derive(Clone, Debug)]
pub enum DictKey {
    None,
    Bool(bool),
    Int(i64),
    Float(u64),
    Str(String),
}

impl DictKey {
    fn from_value(value: &TarvosVal) -> Result<Self, String> {
        match value {
            TarvosVal::None => Ok(Self::None),
            TarvosVal::Bool(value) => Ok(Self::Bool(*value)),
            TarvosVal::Int(value) => Ok(Self::Int(*value)),
            TarvosVal::Float(value) => Ok(Self::Float(value.to_bits())),
            TarvosVal::Str(value) => Ok(Self::Str(value.clone())),
            TarvosVal::List(_) | TarvosVal::Dict(_) | TarvosVal::Set(_) => Err(format!(
                "TypeError: unhashable type: '{}'",
                value.type_name()
            )),
            _ => Err(format!(
                "TypeError: unsupported dictionary key type '{}'",
                value.type_name()
            )),
        }
    }

    fn to_value(&self) -> TarvosVal {
        match self {
            Self::None => TarvosVal::None,
            Self::Bool(value) => TarvosVal::Bool(*value),
            Self::Int(value) => TarvosVal::Int(*value),
            Self::Float(value) => TarvosVal::Float(f64::from_bits(*value)),
            Self::Str(value) => TarvosVal::Str(value.clone()),
        }
    }

    fn numeric_float(&self) -> Option<f64> {
        match self {
            Self::Bool(value) => Some(if *value { 1.0 } else { 0.0 }),
            Self::Int(value) => Some(*value as f64),
            Self::Float(value) => Some(f64::from_bits(*value)),
            _ => None,
        }
    }

    fn numeric_eq(&self, other: &Self) -> bool {
        let left = self.to_value();
        let right = other.to_value();
        eq(&left, &right)
            || matches!(
                (&left, &right),
                (TarvosVal::Float(a), TarvosVal::Float(b))
                    if a.is_nan() && b.is_nan() && a.to_bits() == b.to_bits()
            )
    }
}

impl PartialEq for DictKey {
    fn eq(&self, other: &Self) -> bool {
        match (self.numeric_float(), other.numeric_float()) {
            (Some(_), Some(_)) => self.numeric_eq(other),
            (None, None) => match (self, other) {
                (Self::None, Self::None) => true,
                (Self::Str(left), Self::Str(right)) => left == right,
                _ => false,
            },
            _ => false,
        }
    }
}

impl Eq for DictKey {}

impl std::hash::Hash for DictKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        if let Some(value) = self.numeric_float() {
            0u8.hash(state);
            let bits = if value == 0.0 { 0 } else { value.to_bits() };
            bits.hash(state);
            return;
        }
        match self {
            Self::None => 1u8.hash(state),
            Self::Str(value) => {
                2u8.hash(state);
                value.hash(state);
            }
            Self::Bool(_) | Self::Int(_) | Self::Float(_) => unreachable!(),
        }
    }
}

impl Clone for TarvosVal {
    fn clone(&self) -> Self {
        match self {
            TarvosVal::None => TarvosVal::None,
            TarvosVal::Bool(b) => TarvosVal::Bool(*b),
            TarvosVal::Int(i) => TarvosVal::Int(*i),
            TarvosVal::Float(f) => TarvosVal::Float(*f),
            TarvosVal::Str(s) => TarvosVal::Str(s.clone()),
            TarvosVal::List(items) => TarvosVal::List(Rc::clone(items)),
            TarvosVal::Tuple(items) => TarvosVal::Tuple(Rc::clone(items)),
            TarvosVal::Dict(entries) => TarvosVal::Dict(Rc::clone(entries)),
            TarvosVal::Set(items) => TarvosVal::Set(Rc::clone(items)),
            TarvosVal::Func(function) => TarvosVal::Func(Rc::clone(function)),
            TarvosVal::Object(attrs) => TarvosVal::Object(Rc::clone(attrs)),
        }
    }
}

impl std::fmt::Debug for TarvosVal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TarvosVal({})", repr(self))
    }
}

impl std::fmt::Display for TarvosVal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&str_repr(self))
    }
}

impl PartialEq for TarvosVal {
    fn eq(&self, other: &Self) -> bool {
        eq(self, other)
    }
}

impl TarvosVal {
    pub fn delete_index(&self, index: &TarvosVal) -> Result<(), String> {
        match self {
            TarvosVal::List(items) => {
                let index = index.to_int()?;
                let mut items = items.borrow_mut();
                let resolved = if index < 0 {
                    items.len() as i64 + index
                } else {
                    index
                };
                if resolved < 0 || resolved >= items.len() as i64 {
                    return Err("IndexError: list deletion index out of range".to_string());
                }
                items.remove(resolved as usize);
                Ok(())
            }
            TarvosVal::Dict(entries) => {
                let key = DictKey::from_value(index)?;
                if entries.borrow_mut().remove(&key).is_none() {
                    return Err("KeyError: key not found".to_string());
                }
                Ok(())
            }
            other => Err(format!(
                "TypeError: '{}' object does not support item deletion",
                other.type_name()
            )),
        }
    }

    pub fn call(&self, args: Vec<TarvosVal>) -> Result<TarvosVal, String> {
        match self {
            TarvosVal::Func(function) => Ok((function.borrow())(args)),
            _ => Err(format!(
                "TypeError: '{}' object is not callable",
                self.type_name()
            )),
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            TarvosVal::None => false,
            TarvosVal::Bool(b) => *b,
            TarvosVal::Int(i) => *i != 0,
            TarvosVal::Float(f) => f.is_nan() || *f != 0.0,
            TarvosVal::Str(s) => !s.is_empty(),
            TarvosVal::List(items) => !items.borrow().is_empty(),
            TarvosVal::Tuple(items) => !items.borrow().is_empty(),
            TarvosVal::Dict(entries) => !entries.borrow().is_empty(),
            TarvosVal::Set(items) => !items.borrow().is_empty(),
            TarvosVal::Func(_) => true,
            TarvosVal::Object(_) => true,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            TarvosVal::None => "NoneType",
            TarvosVal::Bool(_) => "bool",
            TarvosVal::Int(_) => "int",
            TarvosVal::Float(_) => "float",
            TarvosVal::Str(_) => "str",
            TarvosVal::List(_) => "list",
            TarvosVal::Tuple(_) => "tuple",
            TarvosVal::Dict(_) => "dict",
            TarvosVal::Set(_) => "set",
            TarvosVal::Func(_) => "function",
            TarvosVal::Object(_) => "object",
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            TarvosVal::Int(i) => Some(*i),
            TarvosVal::Bool(b) => Some(*b as i64),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f64> {
        match self {
            TarvosVal::Int(i) => Some(*i as f64),
            TarvosVal::Float(f) => Some(*f),
            TarvosVal::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            TarvosVal::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn to_int(&self) -> Result<i64, String> {
        match self {
            TarvosVal::Int(value) => Ok(*value),
            TarvosVal::Bool(value) => Ok(i64::from(*value)),
            TarvosVal::Float(value) if value.is_nan() => {
                Err("ValueError: cannot convert float NaN to integer".to_string())
            }
            TarvosVal::Float(value) if !value.is_finite() => {
                Err("OverflowError: cannot convert float infinity to integer".to_string())
            }
            TarvosVal::Float(value) => {
                let truncated = value.trunc();
                if truncated < -9_223_372_036_854_775_808.0
                    || truncated >= 9_223_372_036_854_775_808.0
                {
                    return Err(
                        "OverflowError: float is outside the supported integer range".to_string(),
                    );
                }
                Ok(truncated as i64)
            }
            TarvosVal::Str(value) => value
                .trim()
                .parse::<i64>()
                .map_err(|_| format!("ValueError: invalid literal for int(): {value:?}")),
            _ => Err(format!(
                "TypeError: int() argument must be a string or a number, not '{}'",
                self.type_name()
            )),
        }
    }

    pub fn to_float(&self) -> Result<f64, String> {
        match self {
            TarvosVal::Int(value) => Ok(*value as f64),
            TarvosVal::Bool(value) => Ok(if *value { 1.0 } else { 0.0 }),
            TarvosVal::Float(value) => Ok(*value),
            TarvosVal::Str(value) => value
                .trim()
                .parse::<f64>()
                .map_err(|_| format!("ValueError: could not convert string to float: {value:?}")),
            _ => Err(format!(
                "TypeError: float() argument must be a string or a number, not '{}'",
                self.type_name()
            )),
        }
    }

    pub fn len(&self) -> Option<usize> {
        match self {
            TarvosVal::Str(s) => Some(s.chars().count()),
            TarvosVal::List(items) => Some(items.borrow().len()),
            TarvosVal::Tuple(items) => Some(items.borrow().len()),
            TarvosVal::Dict(entries) => Some(entries.borrow().len()),
            TarvosVal::Set(items) => Some(items.borrow().len()),
            _ => None,
        }
    }

    pub fn is_empty(&self) -> Option<bool> {
        self.len().map(|length| length == 0)
    }

    pub fn get_item(&self, index: i64) -> Result<TarvosVal, String> {
        let len = self
            .len()
            .ok_or_else(|| format!("'{}' object is not subscriptable", self.type_name()))?;
        let len =
            i64::try_from(len).map_err(|_| "IndexError: sequence is too large".to_string())?;
        let idx = if index < 0 {
            len.checked_add(index)
                .ok_or_else(|| "IndexError: index out of range".to_string())?
        } else {
            index
        };
        if idx < 0 || idx >= len {
            return Err("IndexError: index out of range".to_string());
        }
        let idx = idx as usize;
        match self {
            TarvosVal::Str(s) => s
                .chars()
                .nth(idx)
                .map(|c| TarvosVal::Str(c.to_string()))
                .ok_or_else(|| "IndexError: string index out of range".to_string()),
            TarvosVal::List(items) => items
                .borrow()
                .get(idx)
                .cloned()
                .ok_or_else(|| "IndexError: list index out of range".to_string()),
            TarvosVal::Tuple(items) => items
                .borrow()
                .get(idx)
                .cloned()
                .ok_or_else(|| "IndexError: tuple index out of range".to_string()),
            _ => Err(format!(
                "'{}' object is not subscriptable",
                self.type_name()
            )),
        }
    }

    pub fn index(&self, key: &TarvosVal) -> Result<TarvosVal, String> {
        match self {
            TarvosVal::Dict(_) => self.get_key(key),
            TarvosVal::List(_) | TarvosVal::Tuple(_) | TarvosVal::Str(_) => {
                let index = key.as_int().ok_or_else(|| {
                    format!(
                        "TypeError: indices must be integers, not '{}'",
                        key.type_name()
                    )
                })?;
                self.get_item(index)
            }
            _ => Err(format!(
                "TypeError: '{}' object is not subscriptable",
                self.type_name()
            )),
        }
    }

    pub fn get_slice(
        &self,
        start: Option<i64>,
        stop: Option<i64>,
        step: Option<i64>,
    ) -> Result<TarvosVal, String> {
        let step = step.unwrap_or(1);
        if step == 0 {
            return Err("ValueError: slice step cannot be zero".to_string());
        }
        let len = self
            .len()
            .ok_or_else(|| format!("'{}' object is not subscriptable", self.type_name()))?;
        let len =
            i64::try_from(len).map_err(|_| "IndexError: sequence is too large".to_string())?;
        let start_index = normalize_slice_bound(start, len, step, true);
        let stop_index = normalize_slice_bound(stop, len, step, false);
        let mut out = Vec::new();
        let mut idx = start_index;
        while (step > 0 && idx < stop_index) || (step < 0 && idx > stop_index) {
            out.push(self.get_item(idx)?);
            let Some(next) = idx.checked_add(step) else {
                break;
            };
            idx = next;
        }

        match self {
            TarvosVal::Str(_) => Ok(TarvosVal::Str(
                out.into_iter()
                    .map(|value| match value {
                        TarvosVal::Str(ch) => ch,
                        _ => unreachable!("string indexing returns strings"),
                    })
                    .collect(),
            )),
            TarvosVal::List(_) => Ok(TarvosVal::List(Rc::new(RefCell::new(out)))),
            TarvosVal::Tuple(_) => Ok(TarvosVal::Tuple(Rc::new(RefCell::new(out)))),
            _ => Err(format!(
                "'{}' object is not subscriptable",
                self.type_name()
            )),
        }
    }

    pub fn set_item(&self, index: i64, value: TarvosVal) -> Result<(), String> {
        let len = self
            .len()
            .ok_or_else(|| format!("'{}' object is not subscriptable", self.type_name()))?;
        let len =
            i64::try_from(len).map_err(|_| "IndexError: sequence is too large".to_string())?;
        let idx = if index < 0 {
            len.checked_add(index)
                .ok_or_else(|| "IndexError: list assignment index out of range".to_string())?
        } else {
            index
        };
        if idx < 0 || idx >= len {
            return Err("IndexError: list assignment index out of range".to_string());
        }
        let idx = idx as usize;
        match self {
            TarvosVal::List(items) => {
                let mut items = items.borrow_mut();
                if idx >= items.len() {
                    return Err("list index out of range".to_string());
                }
                items[idx] = value;
                Ok(())
            }
            _ => Err(format!(
                "'{}' object does not support item assignment",
                self.type_name()
            )),
        }
    }

    pub fn append(&self, item: TarvosVal) -> Result<(), String> {
        match self {
            TarvosVal::List(items) => {
                items.borrow_mut().push(item);
                Ok(())
            }
            _ => Err(format!(
                "'{}' object has no attribute 'append'",
                self.type_name()
            )),
        }
    }

    pub fn dict_get(&self, key: &str, default: Option<TarvosVal>) -> Result<TarvosVal, String> {
        self.dict_get_key(&TarvosVal::Str(key.to_string()), default)
    }

    pub fn get_key(&self, key: &TarvosVal) -> Result<TarvosVal, String> {
        match self {
            TarvosVal::Dict(entries) => {
                let key = DictKey::from_value(key)?;
                entries
                    .borrow()
                    .get(&key)
                    .cloned()
                    .ok_or_else(|| format!("KeyError: {}", repr(&key.to_value())))
            }
            _ => Err(format!(
                "TypeError: '{}' object is not subscriptable",
                self.type_name()
            )),
        }
    }

    pub fn dict_get_key(
        &self,
        key: &TarvosVal,
        default: Option<TarvosVal>,
    ) -> Result<TarvosVal, String> {
        match self.get_key(key) {
            Ok(value) => Ok(value),
            Err(error) if error.starts_with("KeyError:") => Ok(default.unwrap_or(TarvosVal::None)),
            Err(error) => Err(error),
        }
    }

    pub fn dict_set(&self, key: String, value: TarvosVal) -> Result<(), String> {
        self.dict_set_key(&TarvosVal::Str(key), value)
    }

    pub fn dict_set_key(&self, key: &TarvosVal, value: TarvosVal) -> Result<(), String> {
        match self {
            TarvosVal::Dict(entries) => {
                entries
                    .borrow_mut()
                    .insert(DictKey::from_value(key)?, value);
                Ok(())
            }
            _ => Err(format!(
                "'{}' object does not support item assignment",
                self.type_name()
            )),
        }
    }

    pub fn dict_delete(&self, key: &str) -> Result<TarvosVal, String> {
        self.dict_delete_key(&TarvosVal::Str(key.to_string()))
    }

    /// Delete a dictionary entry using any supported hashable key type, not just
    /// a string. This mirrors Python's dictionary semantics for bool/int/float
    /// keys that collapse to the same hash/equality class.
    pub fn dict_delete_value(&self, key: &TarvosVal) -> Result<TarvosVal, String> {
        self.dict_delete_key(key)
    }

    pub fn dict_delete_key(&self, key: &TarvosVal) -> Result<TarvosVal, String> {
        match self {
            TarvosVal::Dict(entries) => {
                let hash_key = DictKey::from_value(key)?;
                entries
                    .borrow_mut()
                    .remove(&hash_key)
                    .ok_or_else(|| format!("KeyError: {}", repr(key)))
            }
            _ => Err(format!(
                "'{}' object does not support item deletion",
                self.type_name()
            )),
        }
    }

    pub fn set_add(&self, value: TarvosVal) -> Result<(), String> {
        match self {
            TarvosVal::Set(items) => {
                let mut items = items.borrow_mut();
                if !items.contains(&value) {
                    items.push(value);
                }
                Ok(())
            }
            _ => Err(format!(
                "TypeError: '{}' object is not a set",
                self.type_name()
            )),
        }
    }

    pub fn getattr(&self, name: &str) -> Result<TarvosVal, String> {
        match self {
            TarvosVal::Object(attrs) => attrs
                .borrow()
                .get(name)
                .cloned()
                .ok_or_else(|| format!("AttributeError: object has no attribute '{name}'")),
            _ => Err(format!(
                "AttributeError: '{}' object has no attributes",
                self.type_name()
            )),
        }
    }

    pub fn setattr(&self, name: String, value: TarvosVal) -> Result<(), String> {
        match self {
            TarvosVal::Object(attrs) => {
                attrs.borrow_mut().insert(name, value);
                Ok(())
            }
            _ => Err(format!(
                "AttributeError: '{}' object has no writable attributes",
                self.type_name()
            )),
        }
    }

    pub fn delattr(&self, name: &str) -> Result<TarvosVal, String> {
        match self {
            TarvosVal::Object(attrs) => attrs
                .borrow_mut()
                .remove(name)
                .ok_or_else(|| format!("AttributeError: object has no attribute '{name}'")),
            _ => Err(format!(
                "AttributeError: '{}' object has no attributes",
                self.type_name()
            )),
        }
    }

    pub fn method_call(&self, name: &str, args: &[TarvosVal]) -> Result<TarvosVal, String> {
        match (self, name) {
            (TarvosVal::Str(value), "upper") if args.is_empty() => {
                Ok(TarvosVal::Str(value.to_uppercase()))
            }
            (TarvosVal::Str(value), "lower") if args.is_empty() => {
                Ok(TarvosVal::Str(value.to_lowercase()))
            }
            (TarvosVal::Str(value), "strip") if args.is_empty() => {
                Ok(TarvosVal::Str(value.trim().to_string()))
            }
            (TarvosVal::Str(value), "startswith") => {
                let prefix = one_string_arg(args, name)?;
                Ok(TarvosVal::Bool(value.starts_with(prefix)))
            }
            (TarvosVal::Str(value), "endswith") => {
                let suffix = one_string_arg(args, name)?;
                Ok(TarvosVal::Bool(value.ends_with(suffix)))
            }
            (TarvosVal::Str(value), "find") => {
                let needle = one_string_arg(args, name)?;
                let result = value
                    .find(needle)
                    .map(|byte_index| value[..byte_index].chars().count() as i64)
                    .unwrap_or(-1);
                Ok(TarvosVal::Int(result))
            }
            (TarvosVal::Str(value), "split") => {
                let parts = match args {
                    [] => value
                        .split_whitespace()
                        .map(|part| TarvosVal::Str(part.to_string()))
                        .collect(),
                    [TarvosVal::Str(separator)] if !separator.is_empty() => value
                        .split(separator)
                        .map(|part| TarvosVal::Str(part.to_string()))
                        .collect(),
                    [TarvosVal::Str(_)] => return Err("ValueError: empty separator".to_string()),
                    [_] => return Err("TypeError: separator must be a string".to_string()),
                    _ => return Err("TypeError: split() takes at most 1 argument".to_string()),
                };
                Ok(TarvosVal::List(Rc::new(RefCell::new(parts))))
            }
            (TarvosVal::List(items), "append") => {
                if args.len() != 1 {
                    return Err("TypeError: list.append() takes exactly one argument".to_string());
                }
                items.borrow_mut().push(args[0].clone());
                Ok(TarvosVal::None)
            }
            (TarvosVal::List(items), "pop") => {
                if args.len() > 1 {
                    return Err("TypeError: list.pop() takes at most one argument".to_string());
                }
                let mut items = items.borrow_mut();
                if items.is_empty() {
                    return Err("IndexError: pop from empty list".to_string());
                }
                let index = match args {
                    [] => items.len() - 1,
                    [value] => {
                        let index = value.as_int().ok_or_else(|| {
                            format!(
                                "TypeError: list indices must be integers, not '{}'",
                                value.type_name()
                            )
                        })?;
                        let index = if index < 0 {
                            i64::try_from(items.len())
                                .unwrap_or(i64::MAX)
                                .checked_add(index)
                                .ok_or_else(|| "IndexError: pop index out of range".to_string())?
                        } else {
                            index
                        };
                        if index < 0 || index >= items.len() as i64 {
                            return Err("IndexError: pop index out of range".to_string());
                        }
                        index as usize
                    }
                    _ => return Err("TypeError: list.pop() takes at most one argument".to_string()),
                };
                Ok(items.remove(index))
            }
            (TarvosVal::List(items), "clear") if args.is_empty() => {
                items.borrow_mut().clear();
                Ok(TarvosVal::None)
            }
            (TarvosVal::List(items), "reverse") if args.is_empty() => {
                items.borrow_mut().reverse();
                Ok(TarvosVal::None)
            }
            (TarvosVal::List(items), "sort") if args.is_empty() => {
                let mut items = items.borrow_mut();
                for index in 1..items.len() {
                    let mut position = index;
                    while position > 0 {
                        match compare_ordering(&items[position], &items[position - 1])? {
                            Some(std::cmp::Ordering::Less) => {
                                items.swap(position, position - 1);
                                position -= 1;
                            }
                            Some(_) => break,
                            None => return Err("TypeError: values are not orderable".to_string()),
                        }
                    }
                }
                Ok(TarvosVal::None)
            }
            (TarvosVal::Dict(entries), "keys") if args.is_empty() => Ok(TarvosVal::List(Rc::new(
                RefCell::new(entries.borrow().keys().map(DictKey::to_value).collect()),
            ))),
            (TarvosVal::Dict(entries), "values") if args.is_empty() => Ok(TarvosVal::List(
                Rc::new(RefCell::new(entries.borrow().values().cloned().collect())),
            )),
            (TarvosVal::Dict(_), "get") => match args {
                [key] => self.dict_get_key(key, None),
                [key, default] => self.dict_get_key(key, Some(default.clone())),
                _ => Err("TypeError: dict.get() takes one or two arguments".to_string()),
            },
            (_, "upper" | "lower" | "strip" | "startswith" | "endswith" | "find" | "split")
            | (_, "append" | "pop" | "clear" | "reverse" | "sort" | "keys" | "values" | "get") => {
                Err(format!(
                    "AttributeError: '{}' object has no method '{}'",
                    self.type_name(),
                    name
                ))
            }
            _ => Err(format!(
                "AttributeError: '{}' object has no attribute '{}'",
                self.type_name(),
                name
            )),
        }
    }
}

fn one_string_arg<'a>(args: &'a [TarvosVal], method: &str) -> Result<&'a str, String> {
    match args {
        [TarvosVal::Str(value)] => Ok(value),
        [_] => Err(format!("TypeError: {method}() argument must be a string")),
        _ => Err(format!("TypeError: {method}() takes exactly one argument")),
    }
}
fn normalize_slice_bound(bound: Option<i64>, len: i64, step: i64, is_start: bool) -> i64 {
    match (step > 0, bound) {
        (true, None) => {
            if is_start {
                0
            } else {
                len
            }
        }
        (false, None) => {
            if is_start {
                len - 1
            } else {
                -1
            }
        }
        (true, Some(mut index)) => {
            if index < 0 {
                index = index.saturating_add(len);
            }
            index.clamp(0, len)
        }
        (false, Some(mut index)) => {
            if index < 0 {
                index = index.saturating_add(len);
            }
            index.clamp(-1, len - 1)
        }
    }
}

fn eq(left: &TarvosVal, right: &TarvosVal) -> bool {
    match (left, right) {
        (TarvosVal::Int(a), TarvosVal::Int(b)) => a == b,
        (TarvosVal::Bool(a), TarvosVal::Bool(b)) => a == b,
        (TarvosVal::Bool(a), TarvosVal::Int(b)) | (TarvosVal::Int(b), TarvosVal::Bool(a)) => {
            i64::from(*a) == *b
        }
        (TarvosVal::Int(a), TarvosVal::Float(b)) | (TarvosVal::Float(b), TarvosVal::Int(a)) => {
            compare_int_float(*a, *b) == Some(std::cmp::Ordering::Equal)
        }
        (TarvosVal::Bool(a), TarvosVal::Float(b)) | (TarvosVal::Float(b), TarvosVal::Bool(a)) => {
            compare_int_float(i64::from(*a), *b) == Some(std::cmp::Ordering::Equal)
        }
        (TarvosVal::Float(a), TarvosVal::Float(b)) => a == b,
        (TarvosVal::Str(a), TarvosVal::Str(b)) => a == b,
        (TarvosVal::None, TarvosVal::None) => true,
        (TarvosVal::List(a), TarvosVal::List(b)) => *a.borrow() == *b.borrow(),
        (TarvosVal::Tuple(a), TarvosVal::Tuple(b)) => *a.borrow() == *b.borrow(),
        (TarvosVal::Dict(a), TarvosVal::Dict(b)) => *a.borrow() == *b.borrow(),
        (TarvosVal::Set(a), TarvosVal::Set(b)) => {
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len() && a.iter().all(|value| b.contains(value))
        }
        (TarvosVal::Func(a), TarvosVal::Func(b)) => Rc::ptr_eq(a, b),
        (TarvosVal::Object(a), TarvosVal::Object(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

fn compare_int_float(integer: i64, float: f64) -> Option<std::cmp::Ordering> {
    if float.is_nan() {
        return None;
    }
    if float >= 9_223_372_036_854_775_808.0 {
        return Some(std::cmp::Ordering::Less);
    }
    if float < -9_223_372_036_854_775_808.0 {
        return Some(std::cmp::Ordering::Greater);
    }
    let truncated = float as i64;
    Some(match integer.cmp(&truncated) {
        std::cmp::Ordering::Equal if float.fract() > 0.0 => std::cmp::Ordering::Less,
        std::cmp::Ordering::Equal if float.fract() < 0.0 => std::cmp::Ordering::Greater,
        order => order,
    })
}

fn compare_ordering(
    left: &TarvosVal,
    right: &TarvosVal,
) -> Result<Option<std::cmp::Ordering>, String> {
    match (left, right) {
        (TarvosVal::Str(a), TarvosVal::Str(b)) => Ok(Some(a.cmp(b))),
        _ if left.as_int().is_some() && right.as_int().is_some() => {
            Ok(left.as_int().unwrap().partial_cmp(&right.as_int().unwrap()))
        }
        (TarvosVal::Int(a), TarvosVal::Float(b)) => Ok(compare_int_float(*a, *b)),
        (TarvosVal::Float(a), TarvosVal::Int(b)) => {
            Ok(compare_int_float(*b, *a).map(std::cmp::Ordering::reverse))
        }
        (TarvosVal::Bool(a), TarvosVal::Float(b)) => Ok(compare_int_float(i64::from(*a), *b)),
        (TarvosVal::Float(a), TarvosVal::Bool(b)) => {
            Ok(compare_int_float(i64::from(*b), *a).map(std::cmp::Ordering::reverse))
        }
        _ if left.as_float().is_some() && right.as_float().is_some() => Ok(left
            .as_float()
            .unwrap()
            .partial_cmp(&right.as_float().unwrap())),
        _ => Err(format!(
            "TypeError: '<' not supported between instances of '{}' and '{}'",
            left.type_name(),
            right.type_name()
        )),
    }
}

fn contains(left: &TarvosVal, right: &TarvosVal) -> Result<bool, String> {
    match right {
        TarvosVal::Str(haystack) => match left {
            TarvosVal::Str(needle) => Ok(haystack.contains(needle)),
            _ => Err(format!(
                "TypeError: 'in <string>' requires string as left operand, not {}",
                left.type_name()
            )),
        },
        TarvosVal::List(items) | TarvosVal::Tuple(items) => Ok(items.borrow().contains(left)),
        TarvosVal::Dict(entries) => {
            let key = DictKey::from_value(left)?;
            Ok(entries.borrow().contains_key(&key))
        }
        TarvosVal::Set(items) => Ok(items.borrow().contains(left)),
        _ => Err(format!(
            "TypeError: argument of type '{}' is not iterable",
            right.type_name()
        )),
    }
}

fn repeat_string(value: &str, count: i64) -> Result<String, String> {
    if count <= 0 || value.is_empty() {
        return Ok(String::new());
    }
    let repeat_count = usize::try_from(count)
        .map_err(|_| "OverflowError: repeated string is too long".to_string())?;
    let capacity = value
        .len()
        .checked_mul(repeat_count)
        .ok_or_else(|| "OverflowError: repeated string is too long".to_string())?;
    let mut result = String::new();
    result
        .try_reserve_exact(capacity)
        .map_err(|_| "MemoryError: repeated string is too large".to_string())?;
    for _ in 0..repeat_count {
        result.push_str(value);
    }
    Ok(result)
}

fn add(left: &TarvosVal, right: &TarvosVal) -> Result<TarvosVal, String> {
    if let (Some(a), Some(b)) = (left.as_int(), right.as_int()) {
        return a.checked_add(b).map(TarvosVal::Int).ok_or_else(|| {
            "OverflowError: integer addition exceeds the supported range".to_string()
        });
    }
    if let (TarvosVal::Str(a), TarvosVal::Str(b)) = (left, right) {
        return Ok(TarvosVal::Str(format!("{a}{b}")));
    }
    if let (TarvosVal::List(a), TarvosVal::List(b)) = (left, right) {
        let a = a.borrow();
        let b = b.borrow();
        let mut items = Vec::with_capacity(a.len() + b.len());
        items.extend(a.iter().cloned());
        items.extend(b.iter().cloned());
        return Ok(TarvosVal::List(Rc::new(RefCell::new(items))));
    }
    if let (Some(a), Some(b)) = (left.as_float(), right.as_float()) {
        return Ok(TarvosVal::Float(a + b));
    }
    Err(format!(
        "TypeError: unsupported operand type(s) for +: '{}' and '{}'",
        left.type_name(),
        right.type_name()
    ))
}

fn sub(left: &TarvosVal, right: &TarvosVal) -> Result<TarvosVal, String> {
    if let (Some(a), Some(b)) = (left.as_int(), right.as_int()) {
        return a.checked_sub(b).map(TarvosVal::Int).ok_or_else(|| {
            "OverflowError: integer subtraction exceeds the supported range".to_string()
        });
    }
    if let (Some(a), Some(b)) = (left.as_float(), right.as_float()) {
        return Ok(TarvosVal::Float(a - b));
    }
    Err(format!(
        "TypeError: unsupported operand type(s) for -: '{}' and '{}'",
        left.type_name(),
        right.type_name()
    ))
}

fn mul(left: &TarvosVal, right: &TarvosVal) -> Result<TarvosVal, String> {
    if let (Some(a), Some(b)) = (left.as_int(), right.as_int()) {
        return a.checked_mul(b).map(TarvosVal::Int).ok_or_else(|| {
            "OverflowError: integer multiplication exceeds the supported range".to_string()
        });
    }
    if let (TarvosVal::Str(value), Some(count)) = (left, right.as_int()) {
        return repeat_string(value, count).map(TarvosVal::Str);
    }
    if let (Some(count), TarvosVal::Str(value)) = (left.as_int(), right) {
        return repeat_string(value, count).map(TarvosVal::Str);
    }
    if let (TarvosVal::List(items), Some(count)) = (left, right.as_int()) {
        let capacity = items
            .borrow()
            .len()
            .checked_mul(count.max(0) as usize)
            .ok_or_else(|| "OverflowError: repeated list is too large".to_string())?;
        let mut result = Vec::new();
        result
            .try_reserve_exact(capacity)
            .map_err(|_| "MemoryError: repeated list is too large".to_string())?;
        for _ in 0..count.max(0) {
            result.extend(items.borrow().iter().cloned());
        }
        return Ok(TarvosVal::List(Rc::new(RefCell::new(result))));
    }
    if let (Some(count), TarvosVal::List(items)) = (left.as_int(), right) {
        let capacity = items
            .borrow()
            .len()
            .checked_mul(count.max(0) as usize)
            .ok_or_else(|| "OverflowError: repeated list is too large".to_string())?;
        let mut result = Vec::new();
        result
            .try_reserve_exact(capacity)
            .map_err(|_| "MemoryError: repeated list is too large".to_string())?;
        for _ in 0..count.max(0) {
            result.extend(items.borrow().iter().cloned());
        }
        return Ok(TarvosVal::List(Rc::new(RefCell::new(result))));
    }
    if let (Some(a), Some(b)) = (left.as_float(), right.as_float()) {
        return Ok(TarvosVal::Float(a * b));
    }
    Err(format!(
        "TypeError: unsupported operand type(s) for *: '{}' and '{}'",
        left.type_name(),
        right.type_name()
    ))
}

fn div(left: &TarvosVal, right: &TarvosVal) -> Result<TarvosVal, String> {
    let a = left.as_float().ok_or_else(|| {
        format!(
            "TypeError: unsupported operand type(s) for /: '{}' and '{}'",
            left.type_name(),
            right.type_name()
        )
    })?;
    let b = right.as_float().ok_or_else(|| {
        format!(
            "TypeError: unsupported operand type(s) for /: '{}' and '{}'",
            left.type_name(),
            right.type_name()
        )
    })?;
    if b == 0.0 {
        return Err("ZeroDivisionError: division by zero".to_string());
    }
    Ok(TarvosVal::Float(a / b))
}

fn floordiv(left: &TarvosVal, right: &TarvosVal) -> Result<TarvosVal, String> {
    if let (Some(a), Some(b)) = (left.as_int(), right.as_int()) {
        if b == 0 {
            return Err("ZeroDivisionError: integer division or modulo by zero".to_string());
        }
        let quotient = a.checked_div(b).ok_or_else(|| {
            "OverflowError: integer division exceeds the supported range".to_string()
        })?;
        let remainder = a.checked_rem(b).ok_or_else(|| {
            "OverflowError: integer division exceeds the supported range".to_string()
        })?;
        let adjust = remainder != 0 && (remainder < 0) != (b < 0);
        return if adjust {
            quotient.checked_sub(1).map(TarvosVal::Int).ok_or_else(|| {
                "OverflowError: integer division exceeds the supported range".to_string()
            })
        } else {
            Ok(TarvosVal::Int(quotient))
        };
    }
    let a = left.as_float().ok_or_else(|| {
        format!(
            "TypeError: unsupported operand type(s) for //: '{}' and '{}'",
            left.type_name(),
            right.type_name()
        )
    })?;
    let b = right.as_float().ok_or_else(|| {
        format!(
            "TypeError: unsupported operand type(s) for //: '{}' and '{}'",
            left.type_name(),
            right.type_name()
        )
    })?;
    if b == 0.0 {
        return Err("ZeroDivisionError: float floor division by zero".to_string());
    }
    Ok(TarvosVal::Float((a / b).floor()))
}

fn mod_op(left: &TarvosVal, right: &TarvosVal) -> Result<TarvosVal, String> {
    if let (Some(a), Some(b)) = (left.as_int(), right.as_int()) {
        if b == 0 {
            return Err("ZeroDivisionError: integer division or modulo by zero".to_string());
        }
        let remainder = a.checked_rem(b).ok_or_else(|| {
            "OverflowError: integer modulo exceeds the supported range".to_string()
        })?;
        return if remainder != 0 && (remainder < 0) != (b < 0) {
            remainder.checked_add(b).map(TarvosVal::Int).ok_or_else(|| {
                "OverflowError: integer modulo exceeds the supported range".to_string()
            })
        } else {
            Ok(TarvosVal::Int(remainder))
        };
    }
    let a = left.as_float().ok_or_else(|| {
        format!(
            "TypeError: unsupported operand type(s) for %: '{}' and '{}'",
            left.type_name(),
            right.type_name()
        )
    })?;
    let b = right.as_float().ok_or_else(|| {
        format!(
            "TypeError: unsupported operand type(s) for %: '{}' and '{}'",
            left.type_name(),
            right.type_name()
        )
    })?;
    if b == 0.0 {
        return Err("ZeroDivisionError: float modulo by zero".to_string());
    }
    let mut remainder = a % b;
    if remainder != 0.0 && (remainder < 0.0) != (b < 0.0) {
        remainder += b;
    }
    Ok(TarvosVal::Float(remainder))
}

fn pow(left: &TarvosVal, right: &TarvosVal) -> Result<TarvosVal, String> {
    if let (Some(a), Some(b)) = (left.as_int(), right.as_int()) {
        if b < 0 {
            return Ok(TarvosVal::Float((a as f64).powf(b as f64)));
        }
        let exponent =
            u32::try_from(b).map_err(|_| "OverflowError: exponent is too large".to_string())?;
        return a.checked_pow(exponent).map(TarvosVal::Int).ok_or_else(|| {
            "OverflowError: integer exponentiation exceeds the supported range".to_string()
        });
    }
    let a = left.as_float().ok_or_else(|| {
        format!(
            "TypeError: unsupported operand type(s) for **: '{}' and '{}'",
            left.type_name(),
            right.type_name()
        )
    })?;
    let b = right.as_float().ok_or_else(|| {
        format!(
            "TypeError: unsupported operand type(s) for **: '{}' and '{}'",
            left.type_name(),
            right.type_name()
        )
    })?;
    Ok(TarvosVal::Float(a.powf(b)))
}

pub fn binop(left: &TarvosVal, op: &str, right: &TarvosVal) -> Result<TarvosVal, String> {
    match op {
        "+" => add(left, right),
        "-" => sub(left, right),
        "*" => mul(left, right),
        "/" => div(left, right),
        "//" => floordiv(left, right),
        "%" => mod_op(left, right),
        "**" => pow(left, right),
        "==" => Ok(TarvosVal::Bool(eq(left, right))),
        "!=" => Ok(TarvosVal::Bool(!eq(left, right))),
        "<" | "<=" | ">" | ">=" => {
            let ordering = compare_ordering(left, right)?;
            let result = match (op, ordering) {
                (_, None) => false,
                ("<", Some(std::cmp::Ordering::Less))
                | ("<=", Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal))
                | (">", Some(std::cmp::Ordering::Greater))
                | (">=", Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)) => true,
                _ => false,
            };
            Ok(TarvosVal::Bool(result))
        }
        "in" => contains(left, right).map(TarvosVal::Bool),
        "not in" => contains(left, right).map(|result| TarvosVal::Bool(!result)),
        "and" => Ok(if left.truthy() {
            right.clone()
        } else {
            left.clone()
        }),
        "or" => Ok(if left.truthy() {
            left.clone()
        } else {
            right.clone()
        }),
        _ => Err(format!("unsupported operator: {}", op)),
    }
}

pub fn unaryop(op: &str, operand: &TarvosVal) -> Result<TarvosVal, String> {
    match op {
        "neg" => match operand {
            TarvosVal::Int(i) => i.checked_neg().map(TarvosVal::Int).ok_or_else(|| {
                "OverflowError: integer negation exceeds the supported range".to_string()
            }),
            TarvosVal::Float(f) => Ok(TarvosVal::Float(-f)),
            _ => Err(format!(
                "TypeError: bad operand type for unary -: '{}'",
                operand.type_name()
            )),
        },
        "not" => Ok(TarvosVal::Bool(!operand.truthy())),
        "invert" => match operand {
            TarvosVal::Int(i) => Ok(TarvosVal::Int(!i)),
            _ => Err(format!(
                "unsupported operand type(s) for ~: '{}'",
                operand.type_name()
            )),
        },
        _ => Err(format!("unsupported unary operator: {}", op)),
    }
}

pub fn str_repr(val: &TarvosVal) -> String {
    render_value(val, false, &mut HashSet::new())
}

pub fn repr(val: &TarvosVal) -> String {
    render_value(val, true, &mut HashSet::new())
}

fn render_float(value: f64) -> String {
    if value.is_nan() {
        "nan".to_string()
    } else if value == f64::INFINITY {
        "inf".to_string()
    } else if value == f64::NEG_INFINITY {
        "-inf".to_string()
    } else {
        format!("{value:?}")
    }
}

fn quote_string(value: &str) -> String {
    let quote = if !value.contains('\'') {
        '\''
    } else if !value.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut result = String::with_capacity(value.len() + 2);
    result.push(quote);
    for ch in value.chars() {
        match ch {
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            value if value == quote => {
                result.push('\\');
                result.push(value);
            }
            value if value.is_control() => {
                use std::fmt::Write;
                let codepoint = value as u32;
                if codepoint <= 0xff {
                    let _ = write!(result, "\\x{codepoint:02x}");
                } else if codepoint <= 0xffff {
                    let _ = write!(result, "\\u{codepoint:04x}");
                } else {
                    let _ = write!(result, "\\U{codepoint:08x}");
                }
            }
            value => result.push(value),
        }
    }
    result.push(quote);
    result
}

fn render_value(value: &TarvosVal, quoted: bool, active: &mut HashSet<usize>) -> String {
    match value {
        TarvosVal::Str(s) if quoted => quote_string(s),
        TarvosVal::Str(s) => s.clone(),
        TarvosVal::Bool(b) => {
            if *b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        TarvosVal::None => "None".to_string(),
        TarvosVal::Int(i) => i.to_string(),
        TarvosVal::Float(f) => render_float(*f),
        TarvosVal::List(items) => {
            let identity = Rc::as_ptr(items) as usize;
            if !active.insert(identity) {
                return "[...]".to_string();
            }
            let parts = items
                .borrow()
                .iter()
                .map(|item| render_value(item, true, active))
                .collect::<Vec<_>>();
            active.remove(&identity);
            format!("[{}]", parts.join(", "))
        }
        TarvosVal::Tuple(items) => {
            let identity = Rc::as_ptr(items) as usize;
            if !active.insert(identity) {
                return "(...)".to_string();
            }
            let parts = items
                .borrow()
                .iter()
                .map(|item| render_value(item, true, active))
                .collect::<Vec<_>>();
            active.remove(&identity);
            if parts.len() == 1 {
                format!("({},)", parts[0])
            } else {
                format!("({})", parts.join(", "))
            }
        }
        TarvosVal::Dict(entries) => {
            let identity = Rc::as_ptr(entries) as usize;
            if !active.insert(identity) {
                return "{...}".to_string();
            }
            let entries = entries.borrow();
            let mut parts = entries
                .iter()
                .map(|(key, value)| {
                    format!(
                        "{}: {}",
                        render_value(&key.to_value(), true, active),
                        render_value(value, true, active)
                    )
                })
                .collect::<Vec<_>>();
            parts.sort();
            active.remove(&identity);
            format!("{{{}}}", parts.join(", "))
        }
        TarvosVal::Set(items) => {
            let identity = Rc::as_ptr(items) as usize;
            if !active.insert(identity) {
                return "{...}".to_string();
            }
            let mut parts = items
                .borrow()
                .iter()
                .map(|item| render_value(item, true, active))
                .collect::<Vec<_>>();
            parts.sort();
            active.remove(&identity);
            if parts.is_empty() {
                "set()".to_string()
            } else {
                format!("{{{}}}", parts.join(", "))
            }
        }
        TarvosVal::Func(_) => "<function>".to_string(),
        TarvosVal::Object(_) => "<object>".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_int_add() {
        let r = binop(&TarvosVal::Int(10), "+", &TarvosVal::Int(5)).unwrap();
        assert_eq!(r, TarvosVal::Int(15));
    }
    #[test]
    fn test_str_repeat() {
        let r = binop(&TarvosVal::Str("ab".to_string()), "*", &TarvosVal::Int(3)).unwrap();
        assert_eq!(r, TarvosVal::Str("ababab".to_string()));
    }
    #[test]
    fn test_floordiv_negative() {
        let r = binop(&TarvosVal::Int(-7), "//", &TarvosVal::Int(2)).unwrap();
        assert_eq!(r, TarvosVal::Int(-4));
    }
    #[test]
    fn test_mod_negative() {
        let r = binop(&TarvosVal::Int(-7), "%", &TarvosVal::Int(2)).unwrap();
        assert_eq!(r, TarvosVal::Int(1));
    }
    #[test]
    fn test_negative_index() {
        let l = TarvosVal::List(Rc::new(RefCell::new(vec![
            TarvosVal::Int(1),
            TarvosVal::Int(2),
            TarvosVal::Int(3),
        ])));
        let r = l.get_item(-1).unwrap();
        assert_eq!(r, TarvosVal::Int(3));
    }
    #[test]
    fn test_truthiness() {
        assert!(!TarvosVal::None.truthy());
        assert!(!TarvosVal::Int(0).truthy());
        assert!(!TarvosVal::Float(0.0).truthy());
        assert!(!TarvosVal::Float(-0.0).truthy());
        assert!(!TarvosVal::Str("".to_string()).truthy());
        assert!(TarvosVal::Int(1).truthy());
        assert!(TarvosVal::Float(f64::NAN).truthy());
        assert!(TarvosVal::Float(f64::INFINITY).truthy());
        assert!(TarvosVal::Str("x".to_string()).truthy());
    }
    #[test]
    fn test_slice() {
        let l = TarvosVal::List(Rc::new(RefCell::new(vec![
            TarvosVal::Int(0),
            TarvosVal::Int(1),
            TarvosVal::Int(2),
            TarvosVal::Int(3),
            TarvosVal::Int(4),
        ])));
        let r = l.get_slice(Some(1), Some(4), Some(1)).unwrap();
        match r {
            TarvosVal::List(items) => {
                let items = items.borrow();
                assert_eq!(items.len(), 3);
                assert_eq!(items[0], TarvosVal::Int(1));
                assert_eq!(items[1], TarvosVal::Int(2));
                assert_eq!(items[2], TarvosVal::Int(3));
            }
            _ => panic!("expected list"),
        }
    }
    #[test]
    fn test_dict_get_set() {
        let d = TarvosVal::Dict(Rc::new(RefCell::new(HashMap::new())));
        d.dict_set("x".to_string(), TarvosVal::Int(42)).unwrap();
        let v = d.dict_get("x", None).unwrap();
        assert_eq!(v, TarvosVal::Int(42));
    }

    #[test]
    fn dictionary_keys_support_mixed_primitives_and_python_numeric_equality() {
        let dictionary = TarvosVal::Dict(Rc::new(RefCell::new(HashMap::new())));
        dictionary
            .dict_set_key(&TarvosVal::Bool(true), TarvosVal::Str("first".to_string()))
            .unwrap();
        assert_eq!(
            dictionary.get_key(&TarvosVal::Int(1)).unwrap(),
            TarvosVal::Str("first".to_string())
        );
        dictionary
            .dict_set_key(
                &TarvosVal::Float(1.0),
                TarvosVal::Str("replaced".to_string()),
            )
            .unwrap();
        dictionary
            .dict_set_key(&TarvosVal::Str("one".to_string()), TarvosVal::Int(2))
            .unwrap();

        assert_eq!(dictionary.len(), Some(2));
        assert_eq!(
            dictionary.get_key(&TarvosVal::Bool(true)).unwrap(),
            TarvosVal::Str("replaced".to_string())
        );
        assert_eq!(
            dictionary
                .get_key(&TarvosVal::Str("one".to_string()))
                .unwrap(),
            TarvosVal::Int(2)
        );
        assert!(binop(&TarvosVal::Float(1.0), "in", &dictionary)
            .unwrap()
            .truthy());
        assert_eq!(
            dictionary.dict_delete_key(&TarvosVal::Int(1)).unwrap(),
            TarvosVal::Str("replaced".to_string())
        );
        assert_eq!(dictionary.len(), Some(1));
    }

    #[test]
    fn dictionary_numeric_key_deletion_matches_python() {
        let dictionary = TarvosVal::Dict(Rc::new(RefCell::new(HashMap::new())));
        dictionary
            .dict_set_key(&TarvosVal::Bool(true), TarvosVal::Str("bool".to_string()))
            .unwrap();
        dictionary
            .dict_set_key(&TarvosVal::Int(1), TarvosVal::Str("int".to_string()))
            .unwrap();
        dictionary
            .dict_set_key(&TarvosVal::Float(1.0), TarvosVal::Str("float".to_string()))
            .unwrap();

        assert_eq!(dictionary.len(), Some(1));
        assert_eq!(
            dictionary
                .dict_delete_value(&TarvosVal::Bool(true))
                .unwrap(),
            TarvosVal::Str("float".to_string())
        );
        assert!(dictionary
            .dict_delete_value(&TarvosVal::Int(1))
            .unwrap_err()
            .starts_with("KeyError:"));
    }

    #[test]
    fn dictionary_rejects_unhashable_keys_and_reports_missing_keys() {
        let dictionary = TarvosVal::Dict(Rc::new(RefCell::new(HashMap::new())));
        let unhashable = TarvosVal::List(Rc::new(RefCell::new(vec![])));
        assert_eq!(
            dictionary.get_key(&unhashable).unwrap_err(),
            "TypeError: unhashable type: 'list'"
        );
        assert!(dictionary
            .dict_set_key(&unhashable, TarvosVal::None)
            .unwrap_err()
            .contains("unhashable"));
        assert!(dictionary
            .get_key(&TarvosVal::Int(8))
            .unwrap_err()
            .starts_with("KeyError:"));
        assert!(dictionary
            .dict_delete_key(&TarvosVal::Int(8))
            .unwrap_err()
            .starts_with("KeyError:"));
    }
    #[test]
    fn test_repr_str() {
        assert_eq!(repr(&TarvosVal::Str("hello".to_string())), "'hello'");
        assert_eq!(str_repr(&TarvosVal::Str("hello".to_string())), "hello");
        assert_eq!(repr(&TarvosVal::Int(42)), "42");
    }
    #[test]
    fn test_pow() {
        let r = binop(&TarvosVal::Int(2), "**", &TarvosVal::Int(10)).unwrap();
        assert_eq!(r, TarvosVal::Int(1024));
    }

    #[test]
    fn mutable_values_keep_identity_when_cloned() {
        let value = TarvosVal::List(Rc::new(RefCell::new(vec![TarvosVal::Int(1)])));
        let alias = value.clone();
        alias.append(TarvosVal::Int(2)).unwrap();
        assert_eq!(value.len(), Some(2));
    }

    #[test]
    fn cloning_a_function_preserves_the_function_value() {
        let function = TarvosVal::Func(Rc::new(RefCell::new(|_| TarvosVal::Int(7))));
        assert!(matches!(function.clone(), TarvosVal::Func(_)));
    }

    #[test]
    fn equality_uses_python_numeric_semantics() {
        assert_eq!(TarvosVal::Bool(true), TarvosVal::Int(1));
        assert_ne!(TarvosVal::Float(0.0), TarvosVal::Float(1e-13));
    }

    #[test]
    fn comparisons_distinguish_greater_than_and_reject_unordered_types() {
        assert_eq!(
            binop(&TarvosVal::Int(2), ">", &TarvosVal::Int(1)).unwrap(),
            TarvosVal::Bool(true)
        );
        assert!(binop(&TarvosVal::Str("a".to_string()), "<", &TarvosVal::Int(1)).is_err());
    }

    #[test]
    fn arithmetic_matches_python_floor_and_remainder_for_negative_divisors() {
        assert_eq!(
            binop(&TarvosVal::Int(-7), "//", &TarvosVal::Int(-2)).unwrap(),
            TarvosVal::Int(3)
        );
        assert_eq!(
            binop(&TarvosVal::Int(-7), "%", &TarvosVal::Int(-2)).unwrap(),
            TarvosVal::Int(-1)
        );
    }

    #[test]
    fn addition_does_not_alias_sequence_repetition() {
        assert!(binop(&TarvosVal::Str("ab".to_string()), "+", &TarvosVal::Int(3)).is_err());
        assert_eq!(
            binop(&TarvosVal::Str("ab".to_string()), "*", &TarvosVal::Int(-3)).unwrap(),
            TarvosVal::Str(String::new())
        );
    }

    #[test]
    fn boolean_arithmetic_uses_integer_results() {
        assert_eq!(
            binop(&TarvosVal::Bool(true), "+", &TarvosVal::Int(2)).unwrap(),
            TarvosVal::Int(3)
        );
    }

    #[test]
    fn sequence_indexing_reports_errors_and_uses_unicode_codepoints() {
        let value = TarvosVal::Str("aé🙂".to_string());
        assert_eq!(value.len(), Some(3));
        assert_eq!(
            value.get_item(-1).unwrap(),
            TarvosVal::Str("🙂".to_string())
        );
        assert!(value
            .get_item(i64::MIN)
            .unwrap_err()
            .starts_with("IndexError:"));
        assert!(value.get_item(3).unwrap_err().starts_with("IndexError:"));
    }

    #[test]
    fn slicing_supports_negative_steps_and_preserves_tuple_type() {
        let value = TarvosVal::Tuple(Rc::new(RefCell::new(vec![
            TarvosVal::Int(0),
            TarvosVal::Int(1),
            TarvosVal::Int(2),
            TarvosVal::Int(3),
        ])));
        let reversed = value.get_slice(None, None, Some(-1)).unwrap();
        assert_eq!(
            reversed,
            TarvosVal::Tuple(Rc::new(RefCell::new(vec![
                TarvosVal::Int(3),
                TarvosVal::Int(2),
                TarvosVal::Int(1),
                TarvosVal::Int(0),
            ])))
        );
        assert!(value.get_slice(None, None, Some(0)).is_err());
    }

    #[test]
    fn float_comparison_is_exact_for_integer_boundaries_and_nan() {
        assert_ne!(
            TarvosVal::Int(9_007_199_254_740_993),
            TarvosVal::Float(9_007_199_254_740_992.0)
        );
        assert_eq!(
            binop(&TarvosVal::Float(f64::NAN), "<", &TarvosVal::Float(0.0)).unwrap(),
            TarvosVal::Bool(false)
        );
        assert_eq!(
            binop(
                &TarvosVal::Float(f64::NAN),
                "!=",
                &TarvosVal::Float(f64::NAN)
            )
            .unwrap(),
            TarvosVal::Bool(true)
        );
    }

    #[test]
    fn python_boolean_operators_return_operands_and_overflow_is_explicit() {
        assert_eq!(
            binop(
                &TarvosVal::Int(0),
                "or",
                &TarvosVal::Str("right".to_string())
            )
            .unwrap(),
            TarvosVal::Str("right".to_string())
        );
        assert_eq!(
            binop(
                &TarvosVal::Str("left".to_string()),
                "and",
                &TarvosVal::Int(2)
            )
            .unwrap(),
            TarvosVal::Int(2)
        );
        assert!(binop(&TarvosVal::Int(i64::MAX), "+", &TarvosVal::Int(1)).is_err());
        assert!(binop(&TarvosVal::Int(2), "**", &TarvosVal::Int(63)).is_err());
    }

    #[test]
    fn dictionary_and_object_lifecycle_errors_are_explicit() {
        let dictionary = TarvosVal::Dict(Rc::new(RefCell::new(HashMap::new())));
        assert!(dictionary
            .get_key(&TarvosVal::Str("missing".to_string()))
            .is_err());
        dictionary
            .dict_set("key".to_string(), TarvosVal::Int(4))
            .unwrap();
        assert_eq!(dictionary.dict_delete("key").unwrap(), TarvosVal::Int(4));
        assert!(dictionary
            .dict_delete("key")
            .unwrap_err()
            .starts_with("KeyError:"));

        let object = TarvosVal::Object(Rc::new(RefCell::new(HashMap::new())));
        object
            .setattr("value".to_string(), TarvosVal::Int(5))
            .unwrap();
        assert_eq!(object.getattr("value").unwrap(), TarvosVal::Int(5));
        assert_eq!(object.delattr("value").unwrap(), TarvosVal::Int(5));
        assert!(object
            .getattr("value")
            .unwrap_err()
            .starts_with("AttributeError:"));
    }

    #[test]
    fn container_repr_quotes_strings_and_handles_recursive_lists() {
        let list = TarvosVal::List(Rc::new(RefCell::new(vec![TarvosVal::Str(
            "a'b".to_string(),
        )])));
        assert_eq!(str_repr(&list), "[\"a'b\"]");
        list.append(list.clone()).unwrap();
        assert_eq!(repr(&list), "[\"a'b\", [...]]");
        if let TarvosVal::List(items) = list {
            items.borrow_mut().clear();
        }
    }
}
