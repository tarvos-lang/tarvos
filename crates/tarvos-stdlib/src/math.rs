//! math stdlib lowering (native f64 intrinsics).

pub fn sqrt(x: f64) -> f64 {
    x.sqrt()
}
pub fn sin(x: f64) -> f64 {
    x.sin()
}
pub fn cos(x: f64) -> f64 {
    x.cos()
}
pub fn tan(x: f64) -> f64 {
    x.tan()
}
pub fn log(x: f64) -> f64 {
    x.ln()
}
pub fn exp(x: f64) -> f64 {
    x.exp()
}
pub fn floor(x: f64) -> f64 {
    x.floor()
}
pub fn ceil(x: f64) -> f64 {
    x.ceil()
}
pub fn fabs(x: f64) -> f64 {
    x.abs()
}
pub fn pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}
pub fn pi() -> f64 {
    std::f64::consts::PI
}
pub fn e() -> f64 {
    std::f64::consts::E
}
pub fn isinf(x: f64) -> bool {
    x.is_infinite()
}
pub fn isnan(x: f64) -> bool {
    x.is_nan()
}
