# Getting started

## Requirements

Install the Rust toolchain using [rustup](https://rustup.rs/). Cargo is included with Rust.

## Get the source

Clone the Mountain repository, then open a terminal in the project folder:

```sh
git clone https://github.com/mommyhh/Mountain-Programming-Language.git
cd Mountain-Programming-Language
```

## Run the tests

```sh
cargo test --all-targets
```

Run the tests before relying on a local build. The newest native loop/default-parameter work still needs a confirmed green CI run.

## Run an example

```sh
cargo run -- run examples/hello.mtn
```

## Create a project

```sh
cargo run -- init
cargo run -- run src/main.mtn
```

The initializer creates `mountain.toml` and `src/main.mtn` without replacing existing files.

## Native language example

```mountain
fn greet(name, punctuation = "!") {
    "Hello, " + name + punctuation
}

let names = ["Alex", "Sam", "Taylor"]
for name in names {
    print(greet(name))
}
```

The native interpreter currently supports variables, constants, arithmetic, comparisons, boolean logic, functions, recursion, returns, lexical scopes, lists, dictionaries, conditionals, while loops, for-in loops, break, continue, and trailing default parameters.

## Commands

```sh
cargo run -- check examples/hello.mtn
cargo run -- fmt examples/hello.mtn
cargo run -- lint examples/hello.mtn
cargo test --all-targets
cargo build --release
```

The existing `compile` and `exec` commands still use the Rhai Grain bytecode toolchain. They are not the future Mountain-native compiler/VM.

## Current limitations

- Imports and some advanced syntax still use the Rhai compatibility runtime.
- Native bytecode compilation and a native VM are not implemented yet.
- Native async, HTTP, WebSocket, database, bot, and web-framework APIs are not ready yet.
- Platform-specific bot integrations must not be assumed to work until their adapters and tests are released.

See [implementation status](IMPLEMENTATION_STATUS.md) for the precise boundary.
