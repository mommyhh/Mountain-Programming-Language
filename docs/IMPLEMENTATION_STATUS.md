# Mountain implementation status

This document distinguishes features implemented in the current Rust executable from planned language work.

## Implemented in the current runtime

- Variables, literals, arithmetic, comparisons and boolean operators through the embedded Rhai engine.
- if / elif / else, while, for, break, and continue.
- Functions, recursion, return values, and trailing default parameters (expanded into arity overloads before parsing).
- Lists and dictionaries.
- Dedicated tuple runtime values through tuple, tuple_get, tuple_len, and tuple_to_list.
- Local .mtn imports.
- JSON parse/stringify/pretty helpers.
- Runtime type assertions.
- Basic literal variable annotations, such as let count: int = 3; this is not whole-program static typing.
- REPL, Grain bytecode compiler/VM, basic formatter and linter.
- Local package copy/install commands and a versioned local registry under ~/.mountain/registry.

## Not yet implemented

- A complete replacement for Rhai: the native lexer, parser, AST, and interpreter now cover the documented subset below, including native for-loops, break/continue, and trailing default parameters. Imports and advanced syntax still use the Rhai compatibility path. Native bytecode/compiler is not yet implemented.
- Full static type inference and checking, typed function signatures, generics, and interfaces/traits.
- Classes, constructors, methods, inheritance, and polymorphism.
- Pattern matching.
- Native asynchronous execution, task scheduling, and concurrency primitives.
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

The executable now tries the native interpreter first for this supported core syntax. Native functions, returns, recursion, lexical scopes, lists, dictionaries, for-in loops, break/continue, and trailing default parameters are implemented in the native frontend. Imports and advanced standard-library features continue through the Rhai compatibility runtime. The new loop/default-parameter tests have been added, but the latest commit has not yet been verified by a successful CI run. This is an incremental migration, not a full Rhai removal. Grain bytecode compilation still uses the existing Rhai AST.

## Remaining migration work

- Expand native syntax and runtime support for modules/imports, type annotations, and remaining language features.
- Continue porting the existing language conformance tests to the native interpreter; the core tests for logic, functions, recursion, lexical scopes, lists, dictionaries, while-loops, and collection helpers now run against the native implementation. Rhai-only compatibility tests remain clearly separated.
- Add native diagnostics with source spans throughout parsing and evaluation.
- Build a Mountain-owned bytecode format, compiler, and VM before removing Grain/Rhai dependencies.