# Mountain 0.2 language specification

This document defines the planned 0.2 syntax and runtime contract. A feature is not considered implemented until it is supported by both `mountain run` and `mountain compile` / `mountain exec`, and has automated tests.

## Syntax

Blocks are terminated with `end`. Indentation is recommended for readability but is not significant.

```python
let name = "Mountain"
let ready = true

fn greet(person):
    print("Hello, " + person)
    return person
end

let people = ["Noah", "Alex", "Sam"]
for person in people:
    if person == "Noah":
        greet(person)
    elif person == "Alex":
        print("Welcome Alex!")
    else:
        print("Welcome!")
    end
end

let count = 0
while count < 3:
    count = count + 1
end
```

## Required language features

### Values and expressions
- Numbers, strings, booleans (`true`, `false`) and `null`.
- Lists: `[1, 2, 3]`; indexing and mutation.
- Dictionaries: `{"name": "Mountain"}`; key lookup and mutation.
- Arithmetic: `+`, `-`, `*`, `/`, `%`.
- Comparisons: `==`, `!=`, `<`, `<=`, `>`, `>=`.
- Boolean operators: `and`, `or`, `not`.
- Parenthesized expressions and function calls.
- String concatenation and interpolation/formatting.

### Statements and control flow
- `let` declarations and variable reassignment.
- `if`, `elif`, and `else`.
- `while` and `for item in collection`.
- `break` and `continue`.
- Functions declared with `fn`, parameters, and `return`.
- Nested functions and recursion.

### Modules
- `import module_name` loads a sibling `.mtn` module or a standard-library module.
- A module is evaluated once per program and cached.
- Import errors must include the attempted module and source location.
- Circular imports must produce a readable diagnostic rather than an infinite loop.

### Standard library baseline
- `print`, `input`, `len`, `type`, `str`, `int`, `float`, `bool`.
- `range`, `enumerate`, `min`, `max`, `sum`, `abs`, `round`.
- `math`: common constants and functions.
- `string`: common string helpers.
- `json`: parse and serialize JSON.
- `fs`: read, write, and check files.
- `time`: current time and basic timing utilities.

File-system functions should return clear errors for missing files and permission failures. They must not silently ignore failures.

## Diagnostics

Every token carries a 1-based line and column. Parser and runtime errors should identify the source file and location, for example:

```text
examples/main.mtn:4:12: error: undefined variable 'total'
```

Diagnostics should include a short explanation and, where possible, a source excerpt and caret.

## Interpreter/compiler compatibility

The interpreter and compiled execution path must have matching semantics. Each language feature needs tests for both paths before it is marked complete. Bytecode should use a versioned format; incompatible bytecode must fail with a helpful version error rather than being executed incorrectly.

## Release checklist

- [ ] Lexer tracks line and column.
- [ ] Parser and AST cover all expressions and statements above.
- [ ] Runtime values cover booleans, null, lists, dictionaries, and functions.
- [ ] Control flow, function calls, returns, and loop control work.
- [ ] Imports resolve local and standard-library modules safely.
- [ ] Standard-library modules and built-ins are tested.
- [ ] Compiler and VM support the same semantics as the interpreter.
- [ ] Error messages include file, line, and column.
- [ ] Unit, integration, and example-program tests pass.
- [ ] README examples are executable and CI runs the full test suite.
