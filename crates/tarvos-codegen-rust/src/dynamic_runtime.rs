use std::convert::TryFrom;
use tarvos_val::TarvosVal as __TarvosValue;

pub mod tarvos_binop {
    #[derive(Clone, Copy)]
    pub enum Op {
        Add,
        Sub,
        Mul,
        Div,
        Mod,
        Pow,
        FloorDiv,
        In,
        NotIn,
    }
}

fn runtime_result<T>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|error| panic!("{}", error))
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_binop(
    left: &__TarvosValue,
    right: &__TarvosValue,
    op: tarvos_binop::Op,
) -> __TarvosValue {
    let operator = match op {
        tarvos_binop::Op::Add => "+",
        tarvos_binop::Op::Sub => "-",
        tarvos_binop::Op::Mul => "*",
        tarvos_binop::Op::Div => "/",
        tarvos_binop::Op::FloorDiv => "//",
        tarvos_binop::Op::Mod => "%",
        tarvos_binop::Op::Pow => "**",
        tarvos_binop::Op::In => "in",
        tarvos_binop::Op::NotIn => "not in",
    };
    runtime_result(tarvos_val::binop(left, operator, right))
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_compare(left: &__TarvosValue, right: &__TarvosValue, op: char) -> bool {
    let operator = match op {
        '<' => "<",
        '>' => ">",
        '=' => "==",
        _ => panic!("unsupported dynamic comparison operator: {}", op),
    };
    match runtime_result(tarvos_val::binop(left, operator, right)) {
        __TarvosValue::Bool(value) => value,
        _ => panic!("dynamic comparison did not return bool"),
    }
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_compare_op(left: &__TarvosValue, right: &__TarvosValue, op: &str) -> bool {
    match runtime_result(tarvos_val::binop(left, op, right)) {
        __TarvosValue::Bool(value) => value,
        _ => panic!("dynamic comparison did not return bool"),
    }
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_and(left: __TarvosValue, right: impl FnOnce() -> __TarvosValue) -> __TarvosValue {
    if left.truthy() {
        right()
    } else {
        left
    }
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_or(left: __TarvosValue, right: impl FnOnce() -> __TarvosValue) -> __TarvosValue {
    if left.truthy() {
        left
    } else {
        right()
    }
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_eq(left: &__TarvosValue, right: &__TarvosValue) -> bool {
    left == right
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_truthy(value: &__TarvosValue) -> bool {
    value.truthy()
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_display(value: &__TarvosValue) -> String {
    tarvos_val::str_repr(value)
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_type_name(value: &__TarvosValue) -> &'static str {
    value.type_name()
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_identity(value: &__TarvosValue) -> __TarvosValue {
    value.clone()
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_dynamic_call(
    function: &__TarvosValue,
    args: &[__TarvosValue],
) -> __TarvosValue {
    runtime_result(function.call(args.to_vec()))
}

#[allow(dead_code)]
pub fn __tarvos_result_delete_dynamic_index(
    container: &__TarvosValue,
    index: &__TarvosValue,
) -> __TarvosResult<()> {
    container.delete_index(index).map_err(|error| {
        let (kind, message) = error
            .split_once(": ")
            .unwrap_or(("RuntimeError", error.as_str()));
        __TarvosError::new(kind, message)
    })
}

#[allow(dead_code)]
pub fn __tarvos_map_of(pairs: &[(__TarvosValue, __TarvosValue)]) -> __TarvosValue {
    let dictionary = __TarvosValue::Dict(std::rc::Rc::new(std::cell::RefCell::new(
        std::collections::HashMap::with_capacity(pairs.len()),
    )));
    for (key, value) in pairs {
        runtime_result(dictionary.dict_set_key(key, value.clone()));
    }
    dictionary
}

#[allow(dead_code)]
pub fn __tarvos_dict_set(dictionary: &mut __TarvosValue, key: __TarvosValue, value: __TarvosValue) {
    runtime_result(dictionary.dict_set_key(&key, value));
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_neg(value: __TarvosValue) -> __TarvosValue {
    runtime_result(tarvos_val::unaryop("neg", &value))
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_to_int(value: &__TarvosValue) -> i64 {
    runtime_result(value.to_int())
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_to_float(value: &__TarvosValue) -> f64 {
    runtime_result(value.to_float())
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_len(value: &__TarvosValue) -> i64 {
    let length = value.len().unwrap_or_else(|| {
        panic!(
            "TypeError: object of type '{}' has no len()",
            value.type_name()
        )
    });
    i64::try_from(length).unwrap_or_else(|_| panic!("OverflowError: length exceeds i64"))
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_append(target: &mut __TarvosValue, item: __TarvosValue) {
    runtime_result(target.append(item))
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_box_dynamic(value: __TarvosValue) -> __TarvosValue {
    value
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_unbox_dynamic(value: __TarvosValue) -> __TarvosValue {
    value
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_dyn_index(index: &__TarvosValue) -> i64 {
    index.as_int().unwrap_or_else(|| {
        panic!(
            "TypeError: indices must be integers, not '{}'",
            index.type_name()
        )
    })
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_index_value(container: &__TarvosValue, index: &__TarvosValue) -> __TarvosValue {
    runtime_result(container.index(index))
}

#[allow(dead_code)]
#[inline]
pub fn __tarvos_slice_value(
    container: &__TarvosValue,
    lower: Option<i64>,
    upper: Option<i64>,
    step: Option<i64>,
) -> __TarvosValue {
    runtime_result(container.get_slice(lower, upper, step))
}

#[allow(dead_code)]
pub fn __tarvos_method_call(
    object: &__TarvosValue,
    method: &str,
    args: &[__TarvosValue],
) -> __TarvosValue {
    runtime_result(object.method_call(method, args))
}

impl __TarvosRepr for __TarvosValue {
    fn __tarvos_repr(&self) -> String {
        tarvos_val::repr(self)
    }
}
