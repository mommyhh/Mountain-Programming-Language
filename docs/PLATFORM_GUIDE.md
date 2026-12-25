# Bot, website, and application development

Mountain is being designed as a general-purpose language rather than a Discord-only scripting language.

## Bot targets and current status

- Discord
- Yapper.website
- baff.gg
- Mountain hosting at mountain.rustdactyl.tech
- Tallo.chat

These are separate platforms. Experimental Rust-side adapters now exist for Discord HTTP message operations, baff.gg REST + authenticated gateway connection, and Yapper.website REST + long-poll events. The shared async command router can use these adapters for sending replies. These are not yet complete production bot runtimes: Discord Gateway lifecycle, baff.gg reconnect/heartbeat and event dispatch, and Yapper event-to-command dispatch remain unfinished. RustDactyl is a deployment target rather than a chat API adapter and needs its actual hosting contract. Tallo.chat remains unimplemented until its correct developer/API documentation is supplied.

## Experimental shared bot API

The future bot core is expected to cover:

- Client startup and graceful shutdown.
- Event registration and typed event data.
- Command routing and argument validation.
- Middleware and permission checks.
- Retry, reconnect, timeout, and rate-limit handling.
- Mock clients and test events for local development.
- Structured logs with secrets redacted.

Rust APIs currently exist in `src/bot.rs` and `src/adapters/`. They are experimental and are not yet exposed to `.mtn` scripts. The names and syntax of the final language APIs are not frozen.

## Experimental web and application APIs

The Rust-side web core now has parameterised routes, middleware, response helpers, and an Axum HTTP server with a 2 MiB request-body cap. It is not yet exposed to `.mtn` programs. Remaining web work includes:

- HTTP routing and request/response objects.
- Middleware, JSON APIs, HTML rendering, and static files.
- WebSockets and server-sent events.
- Sessions and secure cookie handling.
- Database connections, migrations, parameterized queries, and transactions.
- Background tasks, scheduled work, health checks, and graceful shutdown.

Frontend frameworks should remain optional integrations. Mountain should be able to power a backend without requiring a particular frontend.

## Safe configuration

Applications should load tokens and credentials from environment variables or a dedicated secret provider, never from committed source code. Logs should redact secrets. Network and file access should be explicit, bounded, and testable.

## Support labels

- **Planned:** design only.
- **Experimental:** implementation exists but may change or lack full coverage.
- **Supported:** documented API, working example, automated tests, and CI coverage.
- **Deprecated:** migration path documented; no new features.

For the implementation sequence, see [the roadmap](ROADMAP.md).
