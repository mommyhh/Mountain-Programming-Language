# Mountain 0.2.0

Mountain is a general-purpose, dynamically typed programming language implemented in Rust. Source files use the `.mtn` extension.

## Language features

Mountain 0.2 is powered by the Rhai language engine and supports:

- Variables, reassignment, numbers, strings, booleans, and unit values
- Lists (arrays), dictionaries (maps), indexing, and collection operations
- Arithmetic, comparisons, and boolean logic
- `if`, `elif`, `else` (including `else if`)
- `while` and `for` loops, `break`, and `continue`
- Functions, parameters, return values, nested functions, and recursion
- Imports of local `.mtn` modules
- Runtime standard packages for math, strings, arrays, maps, and time
- Source-position diagnostics with line and column information
- File and input helpers: `read_text`, `write_text`, `file_exists`, `directory_exists`, `read_line`
- Conversion helpers: `to_number`, `to_text`, `assert_type`
- JSON helpers: `json_parse`, `json_stringify`, `json_pretty`
- `mountain_version()`

Mountain accepts `and`, `or`, and `not` as aliases for boolean operators, and `elif` as an alias for `else if`. Blocks use braces. Semicolons or newlines separate statements.

## Example

```rhai
// examples/hello.mtn
let people = ["Noah", "Alex", "Sam"];

fn greet(person) {
    print("Hello, " + person + "!");
}

for person in people {
    if person == "Noah" {
        greet(person);
    } elif person == "Alex" {
        print("Welcome Alex!");
    } else {
        print("Welcome!");
    }
}

let profile = #{name: "Mountain", version: mountain_version()};
print(profile.name);

let count = 0;
while count < 3 {
    count += 1;
}
print("Count: " + count);
```

## Requirements

Install Rust and Cargo from https://rustup.rs/.

## Run a program

```bash
cargo run -- run examples/hello.mtn
```

## Check syntax

```bash
cargo run -- check examples/hello.mtn
```

## Compile to bytecode

```bash
cargo run -- compile examples/hello.mtn
```

This creates `examples/hello.mtbc` using the Rhai Grain bytecode compiler. The compiler rejects programs containing residual AST fragments rather than silently pretending they are fully compiled.

## Execute bytecode

```bash
cargo run -- exec examples/hello.mtbc
```

The bytecode VM uses the same Mountain runtime registrations as the interpreter. Bytecode compatibility is tied to the Rhai version and enabled runtime features used by this build.

## Imports

For example, create `examples/math_utils.mtn`:

```rhai
fn square(value) {
    value * value
}
```

Then import and call it:

```rhai
import "math_utils" as math;
print(math::square(7));
```

Modules are resolved from the entry file's directory and use the `.mtn` extension.

## Interactive REPL

Start an interactive Mountain session with persistent variables:

```bash
cargo run -- repl
```

Use `:help` for REPL commands and `:quit` to exit.

## Create a starter project

Run:

```bash
cargo run -- init
```

This creates `mountain.toml` and `src/main.mtn` without overwriting existing files.

## Standard-library helpers

Mountain provides `len`, `type`, `str`, `int`, `float`, `bool`, `range`, `enumerate`, `sum`, `abs`, and `round`, alongside the file and input helpers listed above. Rhai's built-in language packages provide additional collection, string, math, and time functionality.

## Build a release executable

```bash
cargo build --release
```

The executable is at `target/release/mountain.exe` on Windows and `target/release/mountain` on Linux/macOS.

## Tests

```bash
cargo test --all-targets
```

GitHub Actions runs checks, language tests, and a release build for pushes and pull requests to `main`.

## Project architecture

Mountain's Rust executable embeds the Rhai parser, interpreter, standard packages, and Grain compiler/VM. This is a pragmatic way to provide a complete working language feature set while Mountain evolves. It is not yet a completely independent parser or runtime written from scratch for Mountain.

## License

MIT
