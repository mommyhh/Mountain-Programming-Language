# Mountain 0.2.0

Mountain is a general-purpose, dynamically typed programming language implemented in Rust. Source files use the `.mtn` extension.

## Language features

Mountain 0.2 is powered by the Rhai language engine and supports:

- Variables, reassignment, numbers, strings, booleans, and unit values
- Lists (arrays), dictionaries (maps), indexing, and collection operations
- Arithmetic, comparisons, and boolean logic
- `if`, `elif`, `else` (including `else if`)
- `while` and `for` loops, `break`, and `continue`
- Functions, parameters, trailing default parameters, return values, nested functions, and recursion
- Dedicated tuple values via `tuple`, `tuple_get`, `tuple_len`, and `tuple_to_list`
- Basic static checks for literal variable annotations such as `let age: int = 14`
- Imports of local `.mtn` modules
- Runtime standard packages for math, strings, arrays, maps, and time
- Source-position diagnostics with line and column information
- File and input helpers: `read_text`, `write_text`, `file_exists`, `directory_exists`, `read_line`
- Conversion helpers: `to_number`, `to_text`, `assert_type`
- JSON helpers: `json_parse`, `json_stringify`, `json_pretty`
- `mountain_version()`

Functions may declare trailing defaults, for example \`fn greet(name, punctuation = "!") { print(name + punctuation); }\`. Tuple values are created with \`tuple([1, 2, 3])\` and accessed with \`tuple_get(value, index)\`.

Mountain accepts \`and\`, \`or\`, and \`not\` as aliases for boolean operators, and `elif` as an alias for `else if`. Blocks use braces. Semicolons or newlines separate statements.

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
import "math_utils";
print(square(7));
```

Native imports resolve from the importing file's directory and use the `.mtn` extension. Imported declarations share the current module scope; aliases and namespaced exports are not implemented yet.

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

## Type annotations

Literal variable initializers can use annotations:

\`\`\`rhai
let age: int = 14;
let username: string = "Mountain";
let score: number = 9.5;
\`\`\`

The checker catches mismatches when the initializer is a directly recognizable literal. It does not yet provide whole-program inference, typed function signatures, generic types, or full static analysis.

## Formatting and linting

\`\`\`bash
cargo run -- fmt examples/hello.mtn
cargo run -- lint examples/hello.mtn
\`\`\`

The formatter removes trailing whitespace, limits repeated blank lines, and ensures a final newline. The linter checks syntax and reports basic whitespace and line-length warnings.

## Local packages

\`\`\`bash
cargo run -- pkg add math_utils ./math_utils.mtn
cargo run -- pkg list
cargo run -- pkg remove math_utils
\`\`\`

The current package commands copy local \`.mtn\` modules into the project directory and record them in \`mountain.toml\`. Mountain includes a versioned local registry stored under `~/.mountain/registry`: `mountain pkg publish <name> <version> <file.mtn>`, `mountain pkg install <name> <version>`, and `mountain pkg search [query]`. This registry is local to the computer; a hosted public registry, network publishing, dependency version resolution, and lockfiles are not implemented yet.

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

Mountain is migrating to its own Rust implementation. The native frontend in `src/native.rs` contains a lexer, source-positioned tokens, AST, parser, values, and a tree-walking interpreter. Its current native subset includes variables, constants, expressions, functions, recursion, returns, lexical scopes, lists, dictionaries, if/else, while, for-in loops, break/continue, and trailing default parameters.

**Important compatibility boundary:** Native imports are implemented for local `.mtn` modules. Rhai is still used for other syntax and standard-library compatibility features not yet supported by the native frontend. The existing CLI `compile`/`exec` path still uses Grain and Rhai. The Mountain-owned VM remains a separate experimental subset. Native bytecode compilation and full Rhai removal are not complete. Do not treat the language migration as finished until the interpreter and VM pass the same conformance suite and CI is green.

## Building bots, websites, and apps

Mountain's long-term goal is to support general-purpose applications, including bots for Discord, Yapper.website, baff.gg, Mountain/RustDactyl hosting, and Tallo.chat, plus websites, APIs, and application backends.

Experimental Rust-side modules now exist for a shared async bot router, Discord REST, baff.gg REST/WebSocket connection, Yapper.website REST/event polling, HTTP JSON requests, Axum routing/server, and SQLite. They are not yet exposed as Mountain-language built-ins and are not complete production bot runtimes. RustDactyl deployment and Tallo.chat remain unimplemented pending their exact platform contracts. See:

- [Implementation status](docs/IMPLEMENTATION_STATUS.md)
- [Roadmap](docs/ROADMAP.md)
- [Platform architecture](docs/PLATFORM_ARCHITECTURE.md)
- [Getting started](docs/GETTING_STARTED.md)

The roadmap is delivered in phases; an API is only considered supported after it has implementation, examples, automated tests, and CI coverage.
