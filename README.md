<p align="center">
</p>

<div align="center">

[![CI](https://github.com/repo-tech/Tarvos/actions/workflows/ci.yml/badge.svg)](https://github.com/repo-tech/Tarvos/actions/workflows/ci.yml)
[![Release](https://img.shields.io/badge/version-2.4.0-blue.svg)](https://github.com/tarvos-lang/tarvos/releases)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL3.0-yellow.svg)](https://opensource.org/licenses/GPL-3.0)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-lightgrey.svg)]()

</div>

# Tarvos ⚡

**Tarvos** compiles a statically analyzable subset of Python straight to native
Rust and produces a standalone executable. No Python runtime, no Rust toolchain,
and no interpreter is needed to *run* the result.

```bash
tarvos run hello.py        # compile and run natively
tarvos build hello.py      # emit a standalone .exe / ELF / Mach-O binary
tarvos compile hello.py    # emit readable Rust source, no rustc needed
```

## Works today

These are verified by the differential suite (`benchmarks/difftest.py`), which
compiles each case to a native executable and compares stdout, stderr, and exit
code against CPython.

| Area | Status |
| --- | --- |
| Numeric and boolean semantics | `int`, `float`, `bool`, floored `//` and `%`, true `/`, bitwise and shifts |
| Strings | literals, escapes, `f-strings`, indexing, negative indexing, slicing, repetition, membership |
| Lists | literals, `append`, `extend`, `insert`, `remove`, `pop`, `sort`, `reverse`, slicing |
| Tuples and dicts | literals, unpacking, `keys`/`values`/`items`, `get`, `update` |
| Functions | defaults, annotations, recursion, nested functions, closures |
| Control flow | `if`/`elif`/`else`, `while`, `for`, `break`, `continue`, comprehension with a filter |
| **`try`/`except`/`else`/`finally`, `raise`** | native, with real Python exception-hierarchy matching |
| **`statistics`** | 18 APIs, including a catchable `StatisticsError` |
| `math`, `time`, `os.path` | mapped to Rust's standard library |
| Multi-file projects | `import module` and `from module import name` beneath the entry file's root |

**Not implemented yet:** `random`, HTTP/`requests`, `re`, `datetime`, classes,
generators, decorators, `async`/`await`, and the wider standard library. These
are reported as unsupported rather than stubbed. `docs/COMPATIBILITY.md` is the
authoritative, machine-generated list, and CI fails if it drifts from the code.

## What's new in v2.4.0

- More programs with variables rebound across types now compile natively;
  unsupported Python remains explicit rather than silently falling back.
- Native JSON, statistics, collections, and OS path support, backed by
  CPython differential tests.
- Build manifests and artifact validation make generated binaries and their
  runtime requirements inspectable.
- Plugin, language-registry, universal-IR, and migration-planning modules are
  experimental foundations, not production-ready multi-language support.
- Windows release binaries use GNU/MinGW. The README benchmark records the
  measured workload, compiler versions, and limitations.

---

## 🚀 Key Features

- **Ahead-of-time compilation**: a statically analyzable subset of Python is
  lowered to Rust and built into a standalone native executable. The pipeline is
  AST lowering → IR → loop induction closed-form reduction → copy and constant
  propagation → dead code elimination → Rust codegen.
- **Native binaries**: one command produces a PE/ELF/Mach-O executable with no
  Python runtime and no Rust toolchain needed at run time.
- **Python semantics preserved**: floored modulo, true division, negative
  indexing, and `IndexError` on out-of-range. See
  [docs/SHOWCASE.md](docs/SHOWCASE.md).
- **Source-only mode**: emit readable Rust without invoking rustc.
- **Zero-friction CLI**: `compile`, `build`, `run`, `python`, `doctor`,
  `analyze`, `scan`, `benchmark`, `init`, `export`, `package`, `clean`,
  `install`, `validate`, `ai-status`. Every command is exercised by
  `benchmarks/cli_audit.py`.
- **Verified against CPython**: `benchmarks/difftest.py` compiles each case to
  a native executable and compares stdout, stderr, and exit code with CPython.

### Documentation

| Document | Contents |
|---|---|
| [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) | What is supported, partial, unsupported, and why |
| [compatibility.json](docs/compatibility.json) | The same, machine-readable and CI-verified |
| [docs/SHOWCASE.md](docs/SHOWCASE.md) | Worked examples with real recorded output |
| [docs/BENCHMARKS.md](docs/BENCHMARKS.md) | Measured build time, runtime, and binary size |
| [CHANGELOG.md](CHANGELOG.md) | Verified behaviour changes and known limitations |

### Performance claims

Tarvos makes no universal performance claim against Nuitka, PyInstaller, or
RustPython. The CPython/Rust reference below is one synthetic workload measured
with the GNU-target v2.4.0 binary; it does not establish a general advantage.
See [docs/BENCHMARKS.md](docs/BENCHMARKS.md) for conditions and limitations.

---

## 📦 Installation

### Windows

Download and run
[`Tarvos-Setup-Windows-x86_64.exe`](https://github.com/tarvos-lang/tarvos/releases/download/v2.4.0/Tarvos-Setup-Windows-x86_64.exe)
from the [v2.4.0 release](https://github.com/tarvos-lang/tarvos/releases/tag/v2.4.0).
The installer is user-local and does not require administrator rights.
The standalone [Windows CLI binary](https://github.com/tarvos-lang/tarvos/releases/download/v2.4.0/tarvos-windows-x86_64.exe)
is also available if you prefer to set up `PATH` yourself.

For a PowerShell install without the graphical setup:

```powershell
irm https://github.com/tarvos-lang/tarvos/releases/download/v2.4.0/install.ps1 | iex
```

The script downloads and verifies the v2.4.0 Windows binary. To replace an
existing install, download `install.ps1` and run it with `-Force`.

### Linux (x86_64)

```bash
curl --proto '=https' --tlsv1.2 --fail --location \
  https://github.com/tarvos-lang/tarvos/releases/download/v2.4.0/install.sh | bash
exec "$SHELL" -l
tarvos --version
```

The installer downloads and SHA-256 verifies the Linux binary into
`~/.tarvos/bin`; it does not need `git`, Rust, `sudo`, or a source checkout.
You can also [download the Linux binary directly](https://github.com/tarvos-lang/tarvos/releases/download/v2.4.0/tarvos-linux-x86_64).

### Via Cargo

Building from source needs a Rust toolchain; see `rust-toolchain.toml` for the
version this project is pinned to.

```bash
cargo install --locked --path crates/tarvos-cli --force
```

### Via the Python wrapper

```bash
python -m pip install --upgrade tarvos==2.4.0
tarvos --version
```

The PyPI package installs a small launcher; its first invocation downloads the
matching v2.4.0 Windows or Linux binary and verifies its SHA-256 checksum. This
does not clone the repository or require Rust. Set `TARVOS_VERSION` to pin
another published release, or `TARVOS_GITHUB_TOKEN` when downloading from a
private mirror.

---

## ⚡ Quick Start & CLI Cheatsheet

### 1. Run Python with Native Speed
```bash
tarvos run examples/fibonacci.py
```

### 2. Build a Standalone Native Executable
```bash
tarvos build examples/heavy_compute.py -o app.exe
```

### 3. Transpile Python to Idiomatic Rust Source
```bash
tarvos compile examples/simple.py --output output.rs
```

### 4. Run System Toolchain Diagnostics
```bash
tarvos doctor
```

### 5. Run the 1.0 Production Validation Suite
```bash
tarvos validate
```

### 6. Benchmark Python vs Native Rust
```bash
tarvos benchmark benchmarks/workloads/matrix_mul.py
```

### 7. Export as a Standalone Cargo Project
```bash
tarvos export my_script.py ./my_rust_project
```

### 8. Incremental native translation

Repeated compilation of unchanged source reuses a project-local translation
cache under `.tarvos-cache`. The cache is content-addressed and safe to
delete with:

```powershell
tarvos clean
```

---

## 📊 Benchmarks: measure, don't hype

Tarvos is built for statically analyzable Python workloads that can become
standalone native executables. Performance depends on the program, compiler
optimizations, build mode, and machine; a single speedup number hides those
trade-offs. We publish measured results with the workload, toolchain, and
conditions rather than promise universal wins.

Run the reproducible local matrix (includes CPython, Tarvos, and Rust; optional
runtimes are reported when installed):

```powershell
python benchmarks\benchmark_matrix.py --runtime all --repeats 3 --json-output benchmarks\results\runtime_matrix.json
```

The harness checks deterministic output, separates compilation from execution,
and records platform/toolchain metadata. See
[benchmark methodology](docs/BENCHMARKING.md) and
[recorded measurements](docs/BENCHMARKS.md). No competitor speedup is claimed
without comparable inputs, versions, and run conditions.

### 2.4.0 GNU release benchmark

Measured on Windows 10 x86_64 with the GNU-target 2.4.0 release binary,
CPython 3.13.13, and Rust 1.98.0. The deterministic
`fair_no_fold.py` workload sums 0 through 10,000,000; all three runtimes
produced `50000005000000`. Three measured runs followed one warm-up; process
startup is included.

| Runtime | Median | Range | Compile | One-workload ratio vs CPython |
|---|---:|---:|---:|---:|
| CPython 3.13.13 | 1,321.9 ms | 1,278.7–1,323.4 ms | — | 1.0x |
| Tarvos 2.4.0 native output | 10.5 ms | 10.4–10.5 ms | 0.92 s | 125.7x |
| Rust 1.98.0 | 22.7 ms | 22.7–23.6 ms | 0.94 s | 58.3x |

This is one synthetic loop on one machine, not a general speed promise. It
measures process runtime, not the time to build Tarvos itself. Reproduce with
the benchmark command above before comparing other workloads or machines.

---

## 🛠️ Supported Python Subset

- **Data Types**: `int` (i64), `float` (f64), `bool`, `str` (String), `list` (`Vec<T>`), tuples.
- **Arithmetic, Bitwise & Logic**: `+`, `-`, `*`, `/`, `//`, `%`, `**`, `&`, `|`, `^`, `<<`, `>>`, `~`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `and`, `or`.
  - `/` returns a float as CPython does; `//` keeps CPython's floor rounding for negative operands.
  - Shifts follow CPython semantics: a negative shift count raises `ValueError`, and `>>` beyond the native width saturates to `0` / `-1`. `<<` beyond the `i64` range aborts with an explicit overflow message instead of silently wrapping.
  - Bitwise and shift operators are integer-only; float operands are rejected with a diagnostic.
- **f-string format specs**: literal specifications such as `:.4f`, `:05d`, `:,` and `:_` are compiled natively (`,` / `_` use a generated grouping helper). Dynamic specifications like `f"{value:{width}}"` request the compatibility runtime instead of being silently dropped.
- **Control Flow**: `if`, `elif`, `else`, `while`, `for` over native lists, strings, dictionaries, and `range(...)` (with start, stop, step), `break`, `continue`, `return`.
- **Functions**: Function definitions with optional or inferred type annotations (`def add(x: int, y: int) -> int:`).
- **Built-in Functions**: `print(...)`, `len(...)`, `range(...)`, `str(...)`, `int(...)`, `float(...)`, `bool(...)`, `abs(...)`, `min(...)`, `max(...)`.
- **List Operations**: List literals (`[1, 2, 3]`), subscript reading (`arr[i]`), subscript mutation (`arr[i] = val`).
- **Comprehensions**: One-generator list comprehensions with an optional filter, such as `[x * 2 for x in range(10) if x > 2]`.
- **Native Standard Library**: `math` functions/constants, `time.time()`, `time.perf_counter()`, `time.monotonic()`, `time.sleep()`, and `os.path` path predicates/manipulation are mapped to Rust's standard library.
- **Local Modules**: `from sibling_module import function` and `import sibling_module` resolve `.py` modules beneath the entry file's project root. Imported source files participate in the native compilation cache key.

Imports that do not have a native mapping are rejected with an explicit compiler diagnostic; they are not silently treated as successful no-ops.

Python integers outside the native `i64` range are preserved through AST export
and receive an explicit diagnostic when used as native `range()` bounds rather
than being rounded through floating point or executed as an impractical loop.
Use `tarvos run program.py --python-fallback` for arbitrary-precision Python
integer semantics.

---

## 🏗️ Architecture & Compiler Stages

```
┌─────────────────┐       ┌────────────────────────┐       ┌──────────────────────┐
│  Python Source  │ ────> │  Native AST Exporter   │ ────> │    Tarvos AST    │
└─────────────────┘       └────────────────────────┘       └──────────────────────┘
                                                                       │
                                                                       ▼
┌─────────────────┐       ┌────────────────────────┐       ┌──────────────────────┐
│  Native Binary  │ <──── │  Rust Codegen Engine   │ <──── │   Optimized IR SSA   │
│ (.exe / binary) │       └────────────────────────┘       │  • Loop Induction    │
└─────────────────┘                                        │  • Constant Folding  │
                                                           │  • Dead Code Elim    │
                                                           └──────────────────────┘
```

---

## 🧪 Testing & Continuous Integration

Every commit is verified against a matrix of platforms:
- **Windows** (`x86_64-pc-windows-msvc`, `x86_64-pc-windows-gnu`)
- **Ubuntu Linux** (`x86_64-unknown-linux-gnu`)
- **macOS** (`x86_64-apple-darwin`, `aarch64-apple-darwin` Apple Silicon)

To run the local test suite:
```bash
cargo test --all
tarvos validate
```

---

## 📄 License

## Python compatibility direction

Tarvos currently targets a statically analyzable native subset. The
architecture and phased plan for broad Python support are documented in
[docs/python-compatibility-plan.md](docs/python-compatibility-plan.md).

For Python programs outside the native subset, use the explicit compatibility
runtime:

```powershell
tarvos python path\to\program.py
```

This preserves broad Python execution through CPython. Use `compile`, `build`,
or `run` when you want native Tarvos compilation for supported code.

For an explicit hybrid attempt:

```powershell
tarvos run path\to\program.py --python-fallback
```

This tries native compilation first and falls back to CPython only when the
native subset rejects the program.

Native syntax and unsupported-AST diagnostics include the source line and
column. Use `--python-fallback` when CPython compatibility is required.

## Project Origin

Tarvos was created and is primarily developed by Himanshu Gupta.

See [PROJECT_ORIGIN.md](PROJECT_ORIGIN.md) for the project's origin,
engineering direction, and attribution.

## License

Tarvos is open-source software licensed under the GNU General Public License v3.0 - see the [LICENSE](LICENSE) file for details.
