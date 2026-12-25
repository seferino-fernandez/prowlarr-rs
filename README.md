# prowlarr-rs

[![crates.io](https://img.shields.io/crates/v/prowlarr-cli.svg)](https://crates.io/crates/prowlarr-cli)
[![docs.rs](https://img.shields.io/docsrs/prowlarr-core)](https://docs.rs/prowlarr-core)
[![CI](https://github.com/seferino-fernandez/prowlarr-rs/actions/workflows/pr-check.yml/badge.svg?branch=main)](https://github.com/seferino-fernandez/prowlarr-rs/actions/workflows/pr-check.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A command-line tool and MCP server for people who run
[Prowlarr](https://prowlarr.com). Search your indexers, see which ones are
failing and why, and manage indexers, applications and download clients from
the terminal, with table, JSON or CSV output you can pipe into scripts. Or let
an LLM client such as Claude do it through an MCP server that can be locked to
read-only and asks for confirmation before destructive tools when the client
supports it. Both ship as prebuilt binaries for macOS, Linux and Windows.
Underneath is `prowlarr-core`, a typed async Rust client you can use on its
own.

![prowlarr listing and triaging indexers, then searching for a Linux ISO and piping JSON into jq](assets/demo.gif)

**Scope.** Speaks Prowlarr's v1 API. The MCP server speaks stdio only. The CLI
and MCP server cover a curated set of operations, not every endpoint; the
library's raw request reaches the rest.

prowlarr-rs is an unofficial project, not affiliated with or endorsed by the
Prowlarr team.

## Installation

Install prebuilt binaries with Homebrew (macOS and Linux), which also installs
completions and man pages:

```shell
brew install seferino-fernandez/tools/prowlarr
brew install seferino-fernandez/tools/prowlarr-mcp
```

Or with [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```shell
cargo binstall prowlarr-cli
cargo binstall prowlarr-mcp
```

Or build from [crates.io](https://crates.io):

```shell
cargo install prowlarr-cli
cargo install prowlarr-mcp
```

The archives are also on
[GitHub Releases](https://github.com/seferino-fernandez/prowlarr-rs/releases).
The `prowlarr-cli` crate installs the `prowlarr` binary. To use the library,
add `prowlarr-core = "0.1"` to `[dependencies]`. From a checkout,
`just install` builds and installs both binaries.

Both binaries need CA certificates to start a connection, even to a plain
`http://` server. On a system without any, such as a minimal container, they
fail with `cannot reach Prowlarr: TLS handshake failed`. Set `SSL_CERT_FILE` to
the path of a CA bundle to fix it.

## Quick start

Point the CLI at your Prowlarr and check that it answers:

```shell
export PROWLARR_BASE_URL=http://localhost:9696
export PROWLARR_API_KEY=your-api-key   # Prowlarr: Settings > General > Security
prowlarr status
prowlarr indexers triage
```

To give Claude Code access to the same server, save the API key to a file and
register `prowlarr-mcp` with both variables set, read-only to start with:

```shell
claude mcp add prowlarr \
  -e PROWLARR_BASE_URL=http://localhost:9696 \
  -e PROWLARR_API_KEY_FILE=/path/to/prowlarr-api-key \
  -e PROWLARR_MCP_READ_ONLY=true \
  -- prowlarr-mcp
```

Without an API key the server exits at startup. Drop `PROWLARR_MCP_READ_ONLY`
to allow writes. [MCP server](#mcp-server) covers other clients.

## Crates

| Crate              | Description                                            |
| ------------------ | ------------------------------------------------------ |
| `prowlarr-core`    | Async Prowlarr API client library                      |
| `prowlarr-catalog` | Internal operation catalog shared by `prowlarr-cli` and `prowlarr-mcp` |
| `prowlarr-cli`     | Terminal CLI (`prowlarr`)                              |
| `prowlarr-mcp`     | MCP server (`prowlarr-mcp`) for LLM clients            |

The CLI and the MCP server both depend on the core library, so the request,
auth, config, and error handling live in one place. Each curated operation is
described once, in the operation catalog; the CLI builds its commands and the
MCP server its tools from it:

```text
            prowlarr-core  (ProwlarrClient, Config, models, errors)
                  |
            prowlarr-catalog  (operations: names, policy, params, handlers, views)
              /     \
       prowlarr-cli   prowlarr-mcp
     (clap CLI)   (rmcp: stdio)
```

## API client

`ProwlarrClient` groups the API into borrowed resource handles such as
`system()`, `indexers()` and `search()`:

```rust,no_run
use prowlarr_core::{Config, ConfigOverrides, ProwlarrClient};

# async fn run() -> prowlarr_core::Result<()> {
let config = Config::load(None, &ConfigOverrides::default())?;
let client = ProwlarrClient::from_config(&config)?;

let status = client.system().status().await?;
println!("Prowlarr {}", status.version.unwrap_or_default());

for indexer in client.indexers().status().await? {
    println!("{indexer:?}");
}
# Ok(())
# }
```

See the [`prowlarr-core` README](crates/prowlarr-core/README.md) for the
feature flags and modules.

## CLI

Commands are `prowlarr <noun> <verb>` (`indexers list`, `tasks get 3`,
`settings get host`, `releases search`, ...). Run `prowlarr <COMMAND> --help`
for the options of each; the main commands end their help with examples. The
global options (`-o/--output`, `--config`, `--base-url`, `--api-key`, `-v/-q`,
`-y/--yes`) are listed under "Global options". See the
[`prowlarr-cli` README](crates/prowlarr-cli/README.md) for the command groups
and output formats.

Destructive commands (deletes, bulk deletes, `system restart|shutdown`,
`commands run`) ask `Proceed? [y/N]` on stderr when stdin is a terminal. Without
a terminal they refuse to run unless `--yes` is given, so a script never
destroys anything it did not opt into.

### Exit codes

| Code | Meaning                                                        |
| ---- | -------------------------------------------------------------- |
| 0    | Success, or stdout closed early (broken pipe)                  |
| 1    | Runtime error, including input errors found after parsing      |
| 2    | Usage error, or non-interactive destructive refusal without `--yes` |
| 3    | The check ran and reported failure                             |
| 4    | A queued command is still pending, or its outcome is unknown   |

### Shell completions

`prowlarr` and `prowlarr-mcp` both generate static completions for bash, elvish,
fish, nushell, powershell, and zsh, plus dynamic completions for every shell
except nushell. The examples use `prowlarr`; substitute `prowlarr-mcp` for the
server.

**Static**: generate a script once and install it where your shell looks for it:

```shell
prowlarr completions bash    | sudo tee /usr/share/bash-completion/completions/prowlarr
```

```shell
prowlarr completions zsh     > ~/.zsh/completions/_prowlarr
```

```shell
prowlarr completions fish    > ~/.config/fish/completions/prowlarr.fish
```

```shell
prowlarr completions nushell > ~/.config/nushell/completions/prowlarr.nu
```

**Dynamic**: let the binary drive completions at runtime through the `COMPLETE`
environment variable. Add one line to your shell startup file:

```shell
echo 'source <(COMPLETE=bash prowlarr)' >> ~/.bashrc
```

```shell
echo 'source <(COMPLETE=zsh prowlarr)'  >> ~/.zshrc
```

```shell
echo 'COMPLETE=fish prowlarr | source'  >> ~/.config/fish/completions/prowlarr.fish
```

### Man pages

Both binaries write ROFF man pages for themselves and every subcommand into a
directory (created if missing):

```shell
prowlarr man ~/.local/share/man/man1
prowlarr-mcp man ~/.local/share/man/man1
```

## MCP server

`prowlarr-mcp` implements MCP **2026-07-28** (`rmcp 3.x`) and exposes the same
operations to local LLM clients such as Claude Desktop and Claude Code over
stdio. Older clients still negotiate down: the server accepts every protocol
version rmcp knows.

Register it with your client as a stdio server. For Claude Desktop
(`claude_desktop_config.json`) or a project's `.mcp.json`:

```json
{
  "mcpServers": {
    "prowlarr": {
      "command": "prowlarr-mcp",
      "env": {
        "PROWLARR_BASE_URL": "http://localhost:9696",
        "PROWLARR_API_KEY_FILE": "/path/to/prowlarr-api-key"
      }
    }
  }
}
```

For Claude Code, pass the same variables with `-e`, as in
[Quick start](#quick-start). Prefer `PROWLARR_API_KEY_FILE` or `config.toml`
to an API key in the client's config.

Tool input schemas are closed (`additionalProperties: false`) and tool results
are capped to a configurable byte budget.

**Read-only mode**: `prowlarr-mcp --read-only`, `PROWLARR_MCP_READ_ONLY=true` or
`[mcp] read_only = true` hides and refuses every write tool.

**Confirmation**: destructive tools ask the user to confirm through form
elicitation when the client supports it. With the default
`[mcp] confirm_destructive = "auto"`, clients without that capability run them
directly; `"require"` refuses them instead and `"off"` never asks.

The [`prowlarr-mcp` README](crates/prowlarr-mcp/README.md) lists the tools.

## Configuration

Both binaries read the same configuration. Each key is resolved on its own,
highest precedence first: CLI flag, then `PROWLARR_*` env, then
`PROWLARR_*_FILE` env, then `config.toml`, then built-in defaults. Only the
winning source is used: a lower layer's API-key file is never opened, while a
blank winning API key is an error rather than a fall-through. The config file
itself is always checked, so a wrong type or a timeout of `0` in it is an error
even when an environment variable overrides that key.

The config file defaults to `prowlarr/config.toml` in the platform's
configuration directory (`~/Library/Application Support` on macOS, `%APPDATA%`
on Windows) when that file exists, and otherwise to
`~/.config/prowlarr/config.toml`. Override it with `--config` or
`PROWLARR_CONFIG`.

| TOML key                     | Environment variable                  | Default                 |
| ---------------------------- | ------------------------------------- | ----------------------- |
| `base_url`                   | `PROWLARR_BASE_URL`                   | `http://localhost:9696` |
| `api_key`                    | `PROWLARR_API_KEY`                    | none                    |
| `api_key_file`               | `PROWLARR_API_KEY_FILE`               | none                    |
| `log.level`                  | `PROWLARR_LOG_LEVEL`                  | see [Logging](#logging) |
| `http.timeout_secs`          | `PROWLARR_HTTP_TIMEOUT_SECS`          | `30`, at least `1`      |
| `http.transfer_timeout_secs` | `PROWLARR_HTTP_TRANSFER_TIMEOUT_SECS` | `300`, at least `1`     |
| `mcp.read_only`              | `PROWLARR_MCP_READ_ONLY`              | `false`                 |
| `mcp.confirm_destructive`    | `PROWLARR_MCP_CONFIRM_DESTRUCTIVE`    | `auto`                  |
| `mcp.max_response_bytes`     | `PROWLARR_MCP_MAX_RESPONSE_BYTES`     | `65536` (64 KiB)        |

The API key is sent to Prowlarr as the `X-Api-Key` header. Some layer must
supply one; prefer the variables or the config file to `--api-key`, which other
users can see in process listings. The `mcp.*` keys apply to `prowlarr-mcp`
only. [`config.toml.example`](config.toml.example) describes every setting.

## Logging

Both binaries take `-v`/`--verbose` and `-q`/`--quiet` flags; repeat `-v` to
step up:

- `-q` silent
- `-v` warn, `-vv` info, `-vvv` debug, `-vvvv` trace

Without a flag, `PROWLARR_LOG_LEVEL` or `[log] level` in `config.toml` sets the
level. With none of them set, the CLI reports only errors and the MCP server
logs at `info`.

The flag works before or after the subcommand. Setting `RUST_LOG`
overrides the flags and the configured level entirely
(e.g. `RUST_LOG=prowlarr_core=trace,reqwest=debug`).

Logs and error messages mask your API key and the secrets in a request, with two
exceptions. With `RUST_LOG` set to `debug` or `trace` for the MCP server, on its
own or as `rmcp=debug`, the MCP library prints whole messages. And when a
background command fails, the CLI quotes Prowlarr's own message and masks only
what it recognizes as a credential. Command output and MCP tool results are not
masked, so they can hold secrets.

## License

[MIT](LICENSE)
