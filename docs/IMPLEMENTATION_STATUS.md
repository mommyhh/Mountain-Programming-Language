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

- A Mountain-owned lexer, parser, AST, evaluator, and bytecode instruction set replacing Rhai.
- Full static type inference and checking, typed function signatures, generics, and interfaces/traits.
- Classes, constructors, methods, inheritance, and polymorphism.
- Pattern matching.
- Native asynchronous execution, task scheduling, and concurrency primitives.
- Native iterator and generator protocols.
- A secure, stable native Rust extension ABI.
- A hosted package registry, remote publishing, dependency resolution, and lockfiles.
- A production formatter and linter with complete syntax-aware formatting and semantic diagnostics.

## Architecture note

The current executable still embeds Rhai for parsing and evaluation and uses Grain for bytecode compilation/VM execution. The default-parameter and annotation features are compatibility transformations around that engine. They do not constitute an independent Mountain frontend.

The next architectural milestone is a native frontend in separate Rust modules, with lexer tokens and source spans, an AST, a parser, a typed runtime value model, and conformance tests. Existing Rhai execution should remain available until the native runtime can pass the same test suite.