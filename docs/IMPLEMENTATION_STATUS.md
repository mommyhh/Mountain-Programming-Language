# Mountain implementation status

This document distinguishes features implemented in the current Rust executable from planned language work.

## Implemented in the current runtime

- Variables, literals, arithmetic, comparisons and boolean operators through the embedded Rhai engine.
- if / elif / else, while, for, break, and continue.
- Functions, recursion, return values, and trailing default parameters (expanded into arity overloads before parsing).
- Lists and dictionaries.
- Dedicated tuple runtime values through tuple, tuple_get, tuple_len, and tuple_to_list.
- Native local `.mtn` imports with entry-file-relative resolution, module caching, and circular-import detection (shared module namespace).
- Experimental async Rust infrastructure: Tokio, reqwest HTTP/JSON client, Axum HTTP server, SQLite via SQLx, and WebSocket transport dependencies.
- Experimental Rust bot framework and adapters: shared async command router; Discord REST client; baff.gg REST + gateway connection; Yapper.website REST + long-poll client.
- VS Code language contribution with `.mtn` syntax highlighting, brackets, and comment configuration.
- Native VM instruction tracing and `debug-bytecode` CLI command.
- JSON parse/stringify/pretty helpers.
- Runtime type assertions.
- Basic literal variable annotations, such as let count: int = 3; this is not whole-program static typing.
- REPL, Grain bytecode compiler/VM, basic formatter and linter.
- Local package copy/install commands and a versioned local registry under ~/.mountain/registry.

## Not yet implemented

- A complete replacement for Rhai. The native lexer, parser, AST, interpreter, imports, and a first bytecode compiler/VM exist, but the VM does not yet support the full language and the Rhai compatibility path remains required.
- Full static type inference and checking, typed function signatures, generics, and interfaces/traits.
- Classes, constructors, methods, inheritance, and polymorphism.
- Pattern matching.
- Native async syntax and task scheduling/concurrency primitives are not wired into the `.mtn` language runtime. The current Tokio/HTTP/WebSocket modules are Rust-side infrastructure only.
- Native iterator and generator protocols.
- A secure, stable native Rust extension ABI.
- A hosted package registry, remote publishing, dependency resolution, and lockfiles.
- A production formatter and linter with complete syntax-aware formatting and semantic diagnostics.

## Native frontend migration

The first Mountain-owned frontend lives in `src/native.rs` and includes:

- A lexer with token kinds and line/column source spans.
- An AST for declarations, assignments, expressions, print statements, blocks, conditionals, while loops, for-in loops, loop control, functions, and default parameters.
- A recursive-descent / precedence-climbing parser.
- A native value model and tree-walking interpreter.
- Initial tests for tokenization, AST construction, evaluation, and constant reassignment.

The executable now tries the native interpreter first for this supported core syntax. Native functions, returns, recursion, lexical scopes, lists, dictionaries, for-in loops, break/continue, trailing default parameters, and local imports are implemented in the native frontend. Imports resolve relative to the entry file, cache successfully loaded modules, and detect cycles. The native bytecode compiler/VM in `src/bytecode.rs` currently handles constants, variables, arithmetic, comparisons, collections, indexing, conditionals, while loops, break/continue, and short-circuit boolean operators. Functions, returns, for-in loops, module loading, a serialized bytecode format, lexical scope frames, and VM parity are still missing. VM tracing is available through `Vm::trace_enabled` and `cargo run -- debug-bytecode file.mtn` for the supported subset. Rhai remains the compatibility runtime and Grain remains the CLI bytecode path; neither has been removed.

## Remaining migration work

- Expand native syntax and runtime support for type annotations and remaining language features; add module namespaces/aliases and module-aware bytecode.
- Continue porting the existing language conformance tests to the native interpreter; the core tests for logic, functions, recursion, lexical scopes, lists, dictionaries, while-loops, and collection helpers now run against the native implementation. Rhai-only compatibility tests remain clearly separated.
- Add native diagnostics with source spans throughout parsing and evaluation.
- Finish the versioned Mountain bytecode format, compiler, verifier, serializer, loader, and VM before removing Grain/Rhai dependencies.

## Current verification

The latest observed CI runs failed on bytecode compilation errors. The identified string-concatenation issue was fixed, and later changes added networking, database, web, and adapter modules. Those latest changes have not yet been confirmed by a fresh passing CI run. Do not treat this branch as verified.
