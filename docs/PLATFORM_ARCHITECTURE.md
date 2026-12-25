# Bot, website, and app platform architecture

## Scope

Mountain should be a general-purpose language with optional SDK packages. The language core must not depend on Discord, Yapper.website, baff.gg, RustDactyl, or Tallo.chat. Each service gets its own adapter package and tests.

## Proposed package layout

```text
mountain/
  core                 # values, errors, collections, modules
  async                # tasks, timers, cancellation
  net                  # HTTP client, URL, WebSocket, TLS
  web                  # server, router, middleware, templates
  database             # database interfaces and migrations
  bot-core             # events, commands, middleware, lifecycle
  adapters/
    discord
    yapper
    baff
    rustdactyl
    tallo
```

The current Rust implementation has `src/bot.rs`, `src/web.rs`, `src/network.rs`, `src/database.rs`, and separate `src/adapters/{discord,baff,yapper}.rs` modules. These are experimental Rust APIs; they are not yet callable from `.mtn` programs. The RustDactyl hosting launcher and Tallo.chat adapter remain unimplemented pending their exact runtime/API contracts.

## Shared bot contract

A platform adapter should expose only capabilities supported by that platform:

- Client creation and authenticated startup.
- Event subscription and typed event payloads.
- Command/interaction registration where available.
- Message/reply operations where available.
- Permission checks and platform error types.
- Rate-limit handling, retries, reconnects, and graceful shutdown.
- Test client and recorded/mock events.

Platform-specific IDs and payloads must remain available even when a common abstraction is provided. Adapters must document feature differences rather than silently dropping fields.

## Security requirements

- Never hard-code bot tokens or API keys in source files.
- Read secrets from environment variables or an explicit secret provider.
- Redact credentials from logs and error messages.
- Request only required intents, scopes, and permissions.
- Validate inbound webhook signatures where the platform supports signing.
- Apply timeouts, rate limits, payload size limits, and retry budgets.
- Keep privileged actions explicit and auditable.
- Do not run untrusted bot scripts with unrestricted filesystem, network, or process access.

## Web and application contract

The web package should provide:

- HTTP methods and route parameters.
- Typed request and response objects.
- Middleware with a documented execution order.
- JSON/body parsing with size limits.
- Secure cookie and session primitives.
- WebSocket lifecycle and message limits.
- Static files and templates with safe escaping by default.
- Database connection pooling, parameterized queries, transactions, and migrations.
- Graceful shutdown and health/readiness endpoints.

Frontend UI frameworks should be integrations, not hardwired into the language runtime. Mountain should be able to serve HTML and APIs without requiring a specific frontend framework.

## Deployment contract

A project should declare its entry point, runtime version, dependencies, environment variable names, and required capabilities in `mountain.toml`. Deployment targets may provide platform-specific launchers, but the application should remain portable.

For RustDactyl hosting, the project should ultimately provide a documented build/start command, health endpoint, port binding behavior, and persistent-storage guidance. The exact hosting contract must be verified against the actual host before an adapter is marked supported.

## Integration maturity labels

- **Planned:** design only.
- **Experimental:** implementation exists but may change and may lack complete coverage.
- **Supported:** documented API, automated tests, working example, and CI coverage.
- **Deprecated:** migration path documented; no new features.

No platform integration should be labelled supported until it has been tested against that platform's current API and terms.
