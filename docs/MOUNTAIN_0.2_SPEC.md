# Mountain 0.2.0 language specification

This specification describes the supported Mountain 0.2 runtime and the remaining roadmap. Mountain is implemented in Rust using the Rhai parser/runtime and Grain bytecode compiler/VM. Source files use `.mtn`.

## Supported syntax

Mountain uses brace-delimited blocks. Semicolons or newlines separate statements. `elif`, `and`, `or`, and `not` are normalized to their equivalent Rhai syntax outside strings and comments.

```rhai
let name = "Mountain";
let ready = true;

fn greet(person) {
    print("Hello, " + person + "!");
}

let people = ["Noah", "Alex", "Sam"];
for person in people {
    if person == "Noah" {
        greet(person);
    } elif person == "Alex" {
        print("Welcome Alex!");
    } else {
        print("Welcome!");
    }
}

let count = 0;
while count < 3 {
    count += 1;
}
```

## Implemented feature groups

- Variables, reassignment, constants, numbers, strings, booleans and unit/null values.
- Lists, dictionaries, indexing and collection operations.
- Arithmetic, comparisons, boolean logic and compound assignment.
- `if`, `elif`, `else`, `while`, `for`, `break`, and `continue`.
- Functions, parameters, return values, nested functions and recursion.
- Local `.mtn` module imports through the module resolver.
- Grain bytecode compilation and VM execution, with residual AST checks.
- Standard helpers: `len`, `type`, `str`, `int`, `float`, `bool`, `range`, `enumerate`, `sum`, `abs`, and `round`.
- File and input helpers: `read_text`, `write_text`, `file_exists`, `directory_exists`, and `read_line`.
- JSON parsing and serialization with `json_parse`, `json_stringify`, and `json_pretty`.
- Runtime type assertions using `assert_type(value, expected_type)`.
- Interactive REPL using `mountain repl`.
- Starter project generation using `mountain init`.
- Source-position information from the underlying parser/runtime.

Rhai also provides built-in language packages for common string, collection, math and time operations.

## Commands

```bash
mountain run <file.mtn>
mountain check <file.mtn>
mountain compile <file.mtn>
mountain exec <file.mtbc>
mountain repl
mountain init
```

## Remaining work before calling the full 50-feature target complete

The following items are not claimed as complete: default function parameters, a dedicated tuple type, full Python-style string interpolation, a standalone Mountain-owned lexer/parser/AST/runtime, a Mountain-native package registry, and comprehensive parity tests for every standard-library operation in both interpreter and VM execution.

The additional roadmap (classes, inheritance, interfaces/traits, structured exception handling, async/concurrency, iterators/generators, pattern matching, type annotations, static type checking, native Rust extensions, package registry, formatter and linter) is future work and is not part of the currently implemented 0.2.0 feature set. Rhai intentionally omits several advanced constructs including inheritance, async and concurrency, so delivering these requires replacing or substantially extending the current embedded engine rather than simply enabling a configuration flag.

## Tests and release checks

Run `cargo test --all-targets` and `cargo build --release`. A feature is only considered complete when its behavior is tested through both `mountain run` and `mountain compile` followed by `mountain exec`, where supported.
