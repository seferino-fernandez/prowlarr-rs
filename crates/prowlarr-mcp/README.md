# prowlarr-mcp

MCP server exposing the Prowlarr API as tools for LLM clients.

Built on [rmcp](https://docs.rs/rmcp) 3.x and [prowlarr-core](https://docs.rs/prowlarr-core).

Implements the MCP [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28)
specification, and negotiates down to every earlier version `rmcp` supports.

The server speaks MCP over stdio, for Claude Desktop, Claude Code, and other
local MCP clients.

## Installation

```sh
brew install seferino-fernandez/tools/prowlarr-mcp
cargo binstall prowlarr-mcp
cargo install prowlarr-mcp
```

Use any one of these. From a checkout, `just install-mcp` builds and installs it.

## Destructive tools

Destructive tools request form confirmation from clients that support form
elicitation: MCP 2026-07-28+ clients confirm through a stateless sealed MRTR
round-trip (bound to the tool and its arguments, expiring after five minutes,
single-use with replay protection), and MCP 2025-06-18 through 2025-11-25
clients confirm through server-initiated `elicitation/create` requests.
Arguments are checked before the client is asked, so a malformed call never
prompts.

`[mcp] confirm_destructive` (env `PROWLARR_MCP_CONFIRM_DESTRUCTIVE`) chooses
what happens:

| Value            | Client can confirm | Client cannot confirm |
| ---------------- | ------------------ | --------------------- |
| `auto` (default) | asks               | runs                  |
| `require`        | asks               | refuses               |
| `off`            | runs               | runs                  |

## Results

Collections come back as `{ items, count }`; paged reads (history, logs and
provider templates) add `page`, `page_size` and `total_records`. List tools for
large records and the bulk edit tool return compact summaries unless called with
`verbose: true`; get tools always return the full record. Every tool advertises
an output schema describing what it returns.

A full record has every field Prowlarr sent, including fields this version
doesn't know. Results are unmasked: `prowlarr_get_host_config` includes the API
key and passwords, and release download links carry the API key. Connect only
clients you trust with those credentials. Prowlarr itself sends `********` for
the provider secrets it hides, and keeps the stored value when an update sends
that back.

## Read-only mode

Use `--read-only` to expose and execute only tools whose advertised
`read_only_hint` is explicitly true. Write tools and tools without this hint are
hidden and refused before argument validation or destructive confirmation,
without contacting Prowlarr. Unknown tool names retain their usual error.

Precedence: `--read-only` (enables) > `PROWLARR_MCP_READ_ONLY` >
`[mcp] read_only` > `false`. The environment variable accepts `1/true/yes/on`
or `0/false/no/off`, case-insensitive and trimmed. Unset or empty values leave
config unchanged; other values are errors.

## Quick start

Save your Prowlarr API key to a file and register the server with your client.
For Claude Code, read-only to start with:

```sh
claude mcp add prowlarr \
  -e PROWLARR_BASE_URL=http://localhost:9696 \
  -e PROWLARR_API_KEY_FILE=/path/to/prowlarr-api-key \
  -e PROWLARR_MCP_READ_ONLY=true \
  -- prowlarr-mcp
```

The [workspace README](https://github.com/seferino-fernandez/prowlarr-rs/blob/main/README.md#mcp-server)
shows the JSON entry for other clients. The client launches the server and
talks to it over stdin and stdout; logs go to stderr. Without an API key the
server exits at startup.

## Logging verbosity

`-v`/`--verbose` and `-q`/`--quiet` adjust the log level (`-q` silent; `-v` warn,
`-vv` info, `-vvv` debug, `-vvvv` trace). Default level precedence, highest first:

`RUST_LOG` -> `-v`/`-q` (when passed) -> `PROWLARR_LOG_LEVEL` / config `log.level` -> default (`info`)

So `prowlarr-mcp -q` quiets a run without touching config, while
config / `PROWLARR_LOG_LEVEL` still apply when no flag is given.

The log never holds the API key, tool arguments or tool results, with one
exception: `RUST_LOG` can turn on `debug` or `trace` output from `rmcp`, the MCP
library, which prints whole messages. The flags and config above cap it at
`info`.

## Tools

The server exposes 47 Prowlarr-prefixed tools. Tool metadata reports whether a
call is read-only, idempotent, destructive, or able to contact an external
service.

| Group                | Tools | Capabilities                                      |
| -------------------- | ----: | ------------------------------------------------- |
| System               |    10 | Status, health, host config, tasks, updates, ping, backups, restart, shutdown. |
| Releases             |     3 | Search and enqueue release grabs.                 |
| Providers            |    11 | CRUD, bulk updates, schemas, tests, and actions for indexers, indexer proxies, applications, download clients, and notifications, selected by `kind`. |
| Indexers             |     4 | Status, stats, triage, and categories.            |
| Applications         |     1 | Sync checks.                                      |
| Application profiles |     6 | CRUD and schema discovery.                        |
| Tags                 |     4 | Read tags and which resources use them.           |
| Commands             |     2 | Run allowlisted background commands and wait.     |
| History              |     3 | Read paged, recent, and per-indexer history.      |
| Logs                 |     3 | Read log entries, log files, and a log-file tail. |

Clients receive the complete tool catalog through `tools/list` by default;
read-only mode limits it to explicitly read-only tools. Results are
structured JSON with a configurable byte budget. Release grabs, provider
tests, provider actions, process control, and delete operations can produce
external side effects.

## Shell completions

`prowlarr-mcp` supports static completions for bash, elvish, fish, nushell,
powershell, and zsh, plus dynamic completions for every shell except nushell.

Static: generate a script and install it where your shell looks for it

```sh
prowlarr-mcp completions zsh > ~/.zsh/completions/_prowlarr-mcp
```

```sh
prowlarr-mcp completions nushell > ~/.config/nushell/completions/prowlarr-mcp.nu
```

Dynamic: let the binary drive completions at runtime (re-source after upgrades)

```sh
echo 'source <(COMPLETE=zsh prowlarr-mcp)' >> ~/.zshrc
```

Running `prowlarr-mcp` with no subcommand still starts the server as usual.

## Man pages

Generate ROFF man pages for the server and every subcommand into a directory
(created if missing):

```sh
prowlarr-mcp man ./man
man -l ./man/prowlarr-mcp.1
```

## Configuration

Config file default: `prowlarr/config.toml` in the platform's configuration
directory when that file exists, otherwise `~/.config/prowlarr/config.toml` (or
`--config` / `PROWLARR_CONFIG`).

| Variable                            | Description                          |
| ----------------------------------- | ------------------------------------ |
| `PROWLARR_BASE_URL`                    | Upstream API base URL                |
| `PROWLARR_API_KEY`                     | API key sent as `X-Api-Key`          |
| `PROWLARR_MCP_READ_ONLY`               | `[mcp] read_only`; `--read-only` enables (default: false) |
| `PROWLARR_MCP_CONFIRM_DESTRUCTIVE`      | `auto`, `require` or `off` (default: auto) |
| `PROWLARR_MCP_MAX_RESPONSE_BYTES`       | Tool-result size cap (default: 65536) |

An unset or empty variable falls through to `config.toml`, then the default; a
set but malformed value is a configuration error naming the variable, reported
the same way as by the `prowlarr` CLI.

See [config.toml.example](https://github.com/seferino-fernandez/prowlarr-rs/blob/main/config.toml.example) for all available fields.
