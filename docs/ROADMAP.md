# Mountain roadmap

This roadmap describes the intended direction. Items are plans until they are implemented, tested, and listed in the implementation status document.

## Product goal

Mountain is intended to become a practical, general-purpose language for:

- Discord bots.
- Yapper.website bots.
- baff.gg bots.
- Mountain services hosted at mountain.rustdactyl.tech.
- Tallo.chat bots.
- Websites, APIs, web applications, desktop utilities, automation, and command-line tools.

These platforms are separate integrations. Mountain must not assume they share an API or that an integration exists until its adapter has been built and tested against that platform.

## Design principles

1. **One language, multiple runtimes:** the same core syntax and standard library should work in CLI programs, bots, web servers, and app backends.
2. **Native first:** the Mountain lexer, parser, AST, interpreter, compiler, bytecode format, and VM become the source of truth. Rhai is temporary compatibility code.
3. **Async and event driven:** network bots and web servers need asynchronous I/O, event handlers, timers, and background tasks.
4. **Safe by default:** secrets come from environment/config providers, permissions are explicit, file/network access can be restricted, and untrusted code is not given unrestricted host access.
5. **Portable packages:** projects declare dependencies and runtime requirements in `mountain.toml`; builds should be reproducible with a lockfile.
6. **Testable integrations:** platform adapters use mock clients and integration tests so developers can test without sending real messages.
7. **Honest compatibility:** documentation must label each feature as implemented, experimental, planned, or unsupported.

## Target language experience

The intended style is illustrative, not a promise that these APIs exist today:

```mountain
import discord

bot = discord.bot(token = env("DISCORD_TOKEN"))

@bot.command("hello")
async fn hello(ctx) {
    await ctx.reply("Hello from Mountain!")
}

await bot.start()
```

A future web application could look like:

```mountain
import web

app = web.app()

app.get("/", fn(request) {
    return web.html("<h1>Hello from Mountain</h1>")
})

await app.listen(port = 3000)
```

The exact syntax and APIs will be finalized alongside the native async/runtime design.

## Delivery phases

### Phase 0 — Stabilize the current language

- Re-check current CI and establish a passing baseline.
- Add parser/runtime conformance tests for every currently documented feature.
- Fix source spans and structured diagnostics.
- Add versioned language specification and compatibility labels.
- Keep the current Rhai fallback isolated behind a compatibility module.

### Phase 1 — Complete native core syntax

- Native `for ... in ...` loops.
- Native `break` and `continue`, including nested-loop correctness.
- Native trailing default parameters and argument-count diagnostics.
- Native imports, module aliases, module caching, and circular-import diagnostics.
- Assignment operators, exponentiation, tuples, interpolation, and remaining documented syntax.
- Port tests from Rhai to native one feature at a time.

### Phase 2 — Native compiler and VM

- Define a stable, versioned Mountain bytecode format.
- Add bytecode instructions, constants, local/global slots, jumps, calls, returns, collections, and module loading.
- Compile the native AST to bytecode.
- Implement a VM independent of Rhai and Grain.
- Add bytecode verification, malformed-bytecode tests, stack limits, and compatibility tests.
- Make interpreter and VM behavior pass the same conformance suite.

### Phase 3 — Async and systems runtime

- Add an async execution model and event loop.
- Add tasks, cancellation, timeouts, channels, and structured concurrency.
- Add HTTP client/server primitives, WebSockets, JSON, URL parsing, and streaming.
- Add environment/config access, structured logging, tracing, and graceful shutdown.
- Add database interfaces and drivers behind explicit packages.
- Add a permission/capability model for filesystem, network, process, and environment access.

### Phase 4 — Bot development SDK

- Shared bot lifecycle, event routing, command registration, middleware, permissions, and error handling.
- Message, user, member, channel, role, guild/workspace, interaction, and attachment abstractions where each platform supports them.
- Slash/prefix commands, buttons, menus, forms/modals, scheduled jobs, and webhooks where supported.
- Mock event/client support and local development mode.
- Separate adapters for Discord, Yapper.website, baff.gg, Mountain/RustDactyl hosting, and Tallo.chat.
- Per-platform capability tables and API version checks. Do not emulate unsupported features as if they were native.

### Phase 5 — Websites and application development

- Routing, request/response types, middleware, cookies, sessions, and secure headers.
- HTML/template rendering and static asset serving.
- JSON APIs, WebSockets, server-sent events, and file uploads with limits.
- Authentication/session primitives and adapter packages rather than insecure built-in assumptions.
- Database migrations, connection pooling, query parameters, and transaction APIs.
- Frontend build integration and typed API clients.
- Background workers, scheduled tasks, health checks, and deployment profiles.

### Phase 6 — Developer experience and ecosystem

- Package manager with semantic versions, dependency resolution, checksums, lockfiles, and registry publishing.
- Project templates: CLI, Discord bot, platform bot, API, website, full-stack app, library.
- Formatter, linter, language server, editor support, debugger, profiler, and documentation generator.
- Cross-platform builds, test runner, coverage, benchmarks, and reproducible release artifacts.
- Stable extension/plugin ABI only after the runtime and safety boundaries are mature.

## Acceptance criteria

A phase is not complete because files or API names exist. It is complete only when:

- The feature is implemented in the actual runtime/compiler.
- Automated tests cover success cases, invalid input, and edge cases.
- CI passes on supported platforms.
- Examples run using the documented commands.
- Docs distinguish stable, experimental, and planned behavior.
- Security-sensitive behavior has explicit tests and safe defaults.
