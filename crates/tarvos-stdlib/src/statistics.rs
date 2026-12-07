//! statistics stdlib lowering.

use crate::TarvosVal;
use std::cell::RefCell;
use std::rc::Rc;

fn as_floats(values: &[TarvosVal]) -> anyhow::Result<Vec<f64>, String> {
    values
        .iter()
        .map(|v| match v {
            TarvosVal::Int(i) => Ok(*i as f64),
            TarvosVal::Float(f) => Ok(*f),
            TarvosVal::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
            _ => Err(format!(
                "TypeError: unsupported type '{}' in statistics",
                v.type_name()
            )),
        })
        .collect()
}

pub fn mean(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = as_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: mean of empty data".to_string());
    }
    let sum: f64 = floats.iter().sum();
    Ok(TarvosVal::Float(sum / floats.len() as f64))
}

pub fn fmean(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    mean(values)
}

pub fn geometric_mean(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = as_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: geometric mean of empty data".to_string());
    }
    if floats.iter().any(|&x| x <= 0.0) {
        return Err("StatisticsError: geometric mean requires positive data".to_string());
    }
    let log_sum: f64 = floats.iter().map(|x| x.ln()).sum();
    Ok(TarvosVal::Float((log_sum / floats.len() as f64).exp()))
}

pub fn harmonic_mean(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = as_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: harmonic mean of empty data".to_string());
    }
    if floats.iter().any(|&x| x == 0.0) {
        return Err("StatisticsError: harmonic mean requires non-zero data".to_string());
    }
    let reciprocal_sum: f64 = floats.iter().map(|x| 1.0 / x).sum();
    Ok(TarvosVal::Float(floats.len() as f64 / reciprocal_sum))
}

fn sorted_floats(values: &[TarvosVal]) -> anyhow::Result<Vec<f64>, String> {
    let mut floats = as_floats(values)?;
    floats.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(floats)
}

pub fn median(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = sorted_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: median of empty data".to_string());
    }
    let n = floats.len();
    if n % 2 == 1 {
        Ok(TarvosVal::Float(floats[n / 2]))
    } else {
        Ok(TarvosVal::Float((floats[n / 2 - 1] + floats[n / 2]) / 2.0))
    }
}

pub fn median_low(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = sorted_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: median of empty data".to_string());
    }
    let n = floats.len();
    Ok(TarvosVal::Float(floats[(n - 1) / 2]))
}

pub fn median_high(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = sorted_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: median of empty data".to_string());
    }
    let n = floats.len();
    Ok(TarvosVal::Float(floats[n / 2]))
}

pub fn variance(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = as_floats(values)?;
    if floats.len() < 2 {
        return Err("StatisticsError: variance requires at least two data points".to_string());
    }
    let mean_val = floats.iter().sum::<f64>() / floats.len() as f64;
    let sum_sq: f64 = floats.iter().map(|x| (x - mean_val).powi(2)).sum();
    Ok(TarvosVal::Float(sum_sq / (floats.len() - 1) as f64))
}

pub fn pvariance(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = as_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: variance of empty data".to_string());
    }
    let mean_val = floats.iter().sum::<f64>() / floats.len() as f64;
    let sum_sq: f64 = floats.iter().map(|x| (x - mean_val).powi(2)).sum();
    Ok(TarvosVal::Float(sum_sq / floats.len() as f64))
}

pub fn stdev(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let v = variance(values)?;
    if let TarvosVal::Float(f) = v {
        Ok(TarvosVal::Float(f.sqrt()))
    } else {
        Err("StatisticsError: internal error".to_string())
    }
}

pub fn pstdev(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let v = pvariance(values)?;
    if let TarvosVal::Float(f) = v {
        Ok(TarvosVal::Float(f.sqrt()))
    } else {
        Err("StatisticsError: internal error".to_string())
    }
}

pub fn mode(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = as_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: mode of empty data".to_string());
    }
    // Use to_bits as HashMap key because f64 does not implement Eq (NaN != NaN).
    let mut counts: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    for &f in &floats {
        *counts.entry(f.to_bits()).or_insert(0) += 1;
    }
    let max_count = counts.values().max().copied().unwrap_or(0);
    let modes: Vec<f64> = counts
        .into_iter()
        .filter(|(_, c)| *c == max_count)
        .map(|(k, _)| f64::from_bits(k))
        .collect();
    Ok(TarvosVal::Float(modes[0]))
}

pub fn multimode(values: &[TarvosVal]) -> anyhow::Result<TarvosVal, String> {
    let floats = as_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: mode of empty data".to_string());
    }
    let mut counts: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    for &f in &floats {
        *counts.entry(f.to_bits()).or_insert(0) += 1;
    }
    let max_count = counts.values().max().copied().unwrap_or(0);
    let mut modes: Vec<f64> = counts
        .into_iter()
        .filter(|(_, c)| *c == max_count)
        .map(|(k, _)| f64::from_bits(k))
        .collect();
    modes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let result: Vec<TarvosVal> = modes.into_iter().map(TarvosVal::Float).collect();
    Ok(TarvosVal::List(Rc::new(RefCell::new(result))))
}

pub fn median_grouped(
    values: &[TarvosVal],
    interval: Option<f64>,
) -> anyhow::Result<TarvosVal, String> {
    let floats = sorted_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: median of empty data".to_string());
    }
    let interval = interval.unwrap_or(1.0);
    let n = floats.len();
    let x = floats[(n - 1) / 2];
    let l = x - interval / 2.0;
    let cf_less = floats.iter().filter(|&&v| v < x).count();
    let cf_equal = floats.iter().filter(|&&v| v == x).count();
    Ok(TarvosVal::Float(
        l + interval * (n / 2 - cf_less) as f64 / cf_equal as f64,
    ))
}

pub fn quantiles(
    values: &[TarvosVal],
    n: Option<usize>,
    method: Option<&str>,
) -> anyhow::Result<TarvosVal, String> {
    let floats = sorted_floats(values)?;
    if floats.is_empty() {
        return Err("StatisticsError: quantiles of empty data".to_string());
    }
    let n = n.unwrap_or(4);
    let method = method.unwrap_or("exclusive");
    let result: Vec<f64> = match method {
        "exclusive" => (1..n)
            .map(|i| {
                let rank = i as f64 / (n + 1) as f64;
                let h = rank * (floats.len() + 1) as f64;
                interpolate(&floats, h)
            })
            .collect(),
        "inclusive" => (1..n)
            .map(|i| {
                let rank = i as f64 / n as f64;
                let h = rank * (floats.len() - 1) as f64 + 1.0;
                interpolate(&floats, h)
            })
            .collect(),
        _ => {
            return Err(format!(
                "StatisticsError: unknown quantiles method '{}'",
                method
            ))
        }
    };
    let result: Vec<TarvosVal> = result.into_iter().map(TarvosVal::Float).collect();
    Ok(TarvosVal::List(Rc::new(RefCell::new(result))))
}

fn interpolate(sorted: &[f64], h: f64) -> f64 {
    if h <= 1.0 {
        return sorted[0];
    }
    if h >= sorted.len() as f64 {
        return *sorted.last().unwrap();
    }
    let lo = h.floor() as usize;
    let hi = lo + 1;
    let frac = h - lo as f64;
    sorted[lo - 1] + frac * (sorted[hi - 1] - sorted[lo - 1])
}

pub fn covariance(
    values1: &[TarvosVal],
    values2: &[TarvosVal],
) -> anyhow::Result<TarvosVal, String> {
    let x = as_floats(values1)?;
    let y = as_floats(values2)?;
    if x.len() != y.len() {
        return Err("StatisticsError: covariance requires equal-length data".to_string());
    }
    if x.len() < 2 {
        return Err("StatisticsError: covariance requires at least two data points".to_string());
    }
    let mean_x = x.iter().sum::<f64>() / x.len() as f64;
    let mean_y = y.iter().sum::<f64>() / y.len() as f64;
    let sum: f64 = x
        .iter()
        .zip(y.iter())
        .map(|(a, b)| (a - mean_x) * (b - mean_y))
        .sum();
    Ok(TarvosVal::Float(sum / (x.len() - 1) as f64))
}

pub fn correlation(
    values1: &[TarvosVal],
    values2: &[TarvosVal],
) -> anyhow::Result<TarvosVal, String> {
    let x = as_floats(values1)?;
    let y = as_floats(values2)?;
    if x.len() != y.len() {
        return Err("StatisticsError: correlation requires equal-length data".to_string());
    }
    if x.len() < 2 {
        return Err("StatisticsError: correlation requires at least two data points".to_string());
    }
    let mean_x = x.iter().sum::<f64>() / x.len() as f64;
    let mean_y = y.iter().sum::<f64>() / y.len() as f64;
    let std_x: f64 =
        (x.iter().map(|a| (a - mean_x).powi(2)).sum::<f64>() / (x.len() - 1) as f64).sqrt();
    let std_y: f64 =
        (y.iter().map(|b| (b - mean_y).powi(2)).sum::<f64>() / (y.len() - 1) as f64).sqrt();
    if std_x == 0.0 || std_y == 0.0 {
        return Ok(TarvosVal::Float(0.0));
    }
    let cov: f64 = x
        .iter()
        .zip(y.iter())
        .map(|(a, b)| (a - mean_x) * (b - mean_y))
        .sum::<f64>()
        / (x.len() - 1) as f64;
    Ok(TarvosVal::Float(cov / (std_x * std_y)))
}

pub fn linear_regression(
    values1: &[TarvosVal],
    values2: &[TarvosVal],
) -> anyhow::Result<(f64, f64), String> {
    let x = as_floats(values1)?;
    let y = as_floats(values2)?;
    if x.len() != y.len() {
        return Err("StatisticsError: linear regression requires equal-length data".to_string());
    }
    if x.len() < 2 {
        return Err(
            "StatisticsError: linear regression requires at least two data points".to_string(),
        );
    }
    let n = x.len() as f64;
    let sum_x: f64 = x.iter().sum();
    let sum_y: f64 = y.iter().sum();
    let sum_xy: f64 = x.iter().zip(y.iter()).map(|(a, b)| a * b).sum();
    let sum_x2: f64 = x.iter().map(|a| a * a).sum();
    let denominator = n * sum_x2 - sum_x * sum_x;
    if denominator == 0.0 {
        return Err("StatisticsError: linear regression requires varying x values".to_string());
    }
    let slope = (n * sum_xy - sum_x * sum_y) / denominator;
    let intercept = (sum_y - slope * sum_x) / n;
    Ok((slope, intercept))
}
