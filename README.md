# Mountain

Mountain (`.mtn`) is an experimental, Python-inspired programming language implemented in Rust.

This first working milestone includes:
- A lexer and parser
- Variables with `let`
- Numbers and strings
- Arithmetic (`+`, `-`, `*`, `/`) and parentheses
- `print(...)`
- Comments beginning with `#`
- An interpreter
- A compiler that emits Mountain bytecode (`.mtbc`)
- A small bytecode virtual machine

## Requirements

Install the Rust toolchain from https://rustup.rs/. You need Cargo, which is included with Rust.

## Run a Mountain program

```bash
cargo run -- run examples/hello.mtn
```

## Compile a Mountain program

```bash
cargo run -- compile examples/hello.mtn
```

This creates `examples/hello.mtbc`.

## Execute compiled bytecode

```bash
cargo run -- exec examples/hello.mtbc
```

## Build the command-line executable

```bash
cargo build --release
```

The executable is created at:
- Windows: `target/release/mountain.exe`
- Linux/macOS: `target/release/mountain`

## Current syntax

```text
# Comment
let name = "Mountain"
let answer = 40 + 2
print(name)
print(answer)
```

Statements are currently one per line. Strings support `\\n` and `\\t` escapes.

## Mountain 0.2 language specification

The planned 0.2 syntax, runtime requirements, standard-library baseline, diagnostics, and release checklist are documented in [`docs/MOUNTAIN_0.2_SPEC.md`](docs/MOUNTAIN_0.2_SPEC.md). This specification does not mean those features are implemented yet; the current executable remains the 0.1 prototype until the interpreter, compiler, VM, and tests are upgraded.

## Roadmap

- [x] Lexer and parser
- [x] Variables and arithmetic
- [x] Interpreter
- [x] Bytecode compiler and VM
- [ ] Comparisons and booleans
- [ ] `if` / `else`
- [ ] `while` loops
- [ ] Functions and return values
- [ ] Imports and standard library
- [ ] Package manager (`mtn install`)
- [ ] Better diagnostics and editor support

## Project status

Mountain 0.1.0 is an early language prototype, not yet a replacement for Python, Rust, or JavaScript. Its syntax and bytecode format may change as the language grows.
