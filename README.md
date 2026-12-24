# Mountain 0.2.0

Mountain is a general-purpose programming language powered by a Rust runtime. Source files use the `.mtn` extension.

## Features

Mountain 0.2 uses the Rhai language engine for parsing, evaluation, and runtime execution. This brings a substantial language feature set:

- Variables and reassignment
- Numbers, strings, booleans, and unit values
- Lists (arrays) and dictionaries (maps)
- Arithmetic, comparisons, and boolean operators
- `if` / `else if` / `else`
- `while`, `for`, `break`, and `continue`
- User-defined functions, parameters, return values, and recursion
- Module imports
- Standard functions and collection/string operations provided by the runtime
- Source-location diagnostics from the parser/runtime
- Extra Mountain functions: `read_text`, `write_text`, `file_exists`, `directory_exists`, `read_line`, `to_number`, `to_text`, and `mountain_version`

Mountain syntax follows Rhai's expression grammar. It uses braces for blocks and `else if` rather than Python's colon/indentation syntax or `elif`.

## Example

```rhai
// hello.mtn
let people = ["Noah", "Alex", "Sam"];

fn greet(person) {
    print("Hello, " + person + "!");
}

for person in people {
    if person == "Noah" {
        greet(person);
    } else if person == "Alex" {
        print("Welcome Alex!");
    } else {
        print("Welcome!");
    }
}

let profile = #{name: "Mountain", version: mountain_version()};
print(profile.name);
```

## Install Rust

Install Rust and Cargo from https://rustup.rs/.

## Run a program

```bash
cargo run -- run examples/hello.mtn
```

## Check syntax

```bash
cargo run -- check examples/hello.mtn
```

## Package a program

```bash
cargo run -- compile examples/hello.mtn
```

This creates `examples/hello.mtbc`. **Current limitation:** the `.mtbc` file is a versioned, validated source package. It is not native bytecode and does not yet contain VM instructions. The `exec` command loads the package and evaluates its source with the same runtime as `run`.

## Execute a package

```bash
cargo run -- exec examples/hello.mtbc
```

## Build a release executable

```bash
cargo build --release
```

The executable is at `target/release/mountain.exe` on Windows and `target/release/mountain` on Linux/macOS.

## File utilities

```rhai
let contents = read_text("notes.txt");
write_text("copy.txt", contents);
if file_exists("copy.txt") {
    print("File copied");
}
```

Use file operations only on files you intend your program to access.

## Imports

Use the runtime's `import "module" as alias;` syntax. Module files are resolved relative to the source file's directory. See the Rhai language documentation for module syntax and supported expressions.

## Project status

Mountain 0.2.0 replaces the original hand-written 0.1 parser/runtime with the Rhai engine embedded in Rust. This gives Mountain a much broader working language immediately. It is not yet a bespoke Mountain parser or native bytecode VM. Those remain future engineering work, and the `.mtbc` packaging limitation is stated above rather than presented as a completed compiler.

## License

MIT
