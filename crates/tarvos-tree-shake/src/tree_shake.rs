//! Tree-shaken runtime codegen emitter.
//! Only emits structs/functions actually referenced by user code.

pub struct UsageTracker {
    pub uses_val: bool,
    pub uses_list: bool,
    pub uses_dict: bool,
    pub uses_math: bool,
    pub uses_time: bool,
    pub uses_eval: bool,
    pub uses_simd_kernel: bool,
    pub uses_thread_pool: bool,
}

impl Default for UsageTracker {
    fn default() -> Self {
        Self {
            uses_val: false,
            uses_list: false,
            uses_dict: false,
            uses_math: false,
            uses_time: false,
            uses_eval: false,
            uses_simd_kernel: false,
            uses_thread_pool: false,
        }
    }
}

/// Return a trivial Rust program that uses TarvosVal with a couple modules.
pub fn emit_trivial_script() -> String {
    r#"use tarvos_val::TarvosVal;
use tarvos_stdlib::time;

fn main() {
    let mut a: TarvosVal = TarvosVal::Bool(true);
    a = TarvosVal::Str("Hello".to_string());
    println!("{}", a.to_string());
    let t0 = time::perf_counter();
    let _ = t0;
    println!("script executed");
}"#
    .to_string()
}

/// Generate a Rust program for a tree-shaken script.
pub fn emit_tree_shaken_script(uses: &UsageTracker) -> String {
    let mut use_statements = Vec::new();
    if uses.uses_val {
        use_statements.push("use tarvos_val::TarvosVal;".to_string());
    }
    if uses.uses_list {
        use_statements.push("use tarvos_stdlib::time;".to_string());
    }
    if uses.uses_math {
        use_statements.push("use tarvos_stdlib::math;".to_string());
    }
    if uses.uses_eval {
        use_statements.push("use tarvos_eval::eval;".to_string());
    }
    if uses.uses_simd_kernel {
        use_statements.push("use tarvos_simd::simd;".to_string());
    }
    if uses.uses_thread_pool {
        use_statements.push("use tarvos_simd::simd;".to_string());
    }

    let use_block = if use_statements.is_empty() {
        String::new()
    } else {
        use_statements.join("\n")
    };

    format!(
        r#"{}fn main() {{
    let mut a: TarvosVal = TarvosVal::Bool(true);
    println!("executed");
}}"#,
        use_block
    )
}
