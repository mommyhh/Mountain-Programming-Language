# Bot, website, and application development

Mountain is being designed as a general-purpose language rather than a Discord-only scripting language.

## Planned bot targets

- Discord
- Yapper.website
- baff.gg
- Mountain hosting at mountain.rustdactyl.tech
- Tallo.chat

These are separate platforms. Each needs a dedicated adapter that matches its own API, authentication, event model, rate limits, and permissions. A common bot interface can make shared tasks easier, but it must not pretend every platform supports the same features.

## Planned shared bot API

The future bot core is expected to cover:

- Client startup and graceful shutdown.
- Event registration and typed event data.
- Command routing and argument validation.
- Middleware and permission checks.
- Retry, reconnect, timeout, and rate-limit handling.
- Mock clients and test events for local development.
- Structured logs with secrets redacted.

The names and syntax of the final APIs are not frozen. No built-in SDK should be considered available until it is implemented and documented with a runnable example.

## Planned web and application APIs

The web runtime is expected to grow support for:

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
