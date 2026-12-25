# prowlarr-cli

Terminal CLI for the [Prowlarr](https://prowlarr.com) API, built on [prowlarr-core](https://docs.rs/prowlarr-core).

## Installation

```sh
brew install seferino-fernandez/tools/prowlarr
cargo binstall prowlarr-cli
cargo install prowlarr-cli
```

Use any one of these. From a checkout, `just install-cli` builds and installs it.

The crate installs the `prowlarr` binary. The workspace README covers
[shell completions](https://github.com/seferino-fernandez/prowlarr-rs/blob/main/README.md#shell-completions),
[man pages](https://github.com/seferino-fernandez/prowlarr-rs/blob/main/README.md#man-pages) and [logging](https://github.com/seferino-fernandez/prowlarr-rs/blob/main/README.md#logging).

## Commands

Commands are `prowlarr <noun> <verb>`, with plural kebab-case nouns and the
verbs `list`, `get`, `create`, `update`, `delete`, `bulk-edit`, `bulk-delete`,
`test`, `test-all` and `schema`, plus a few Prowlarr-specific verbs. A
resource's own ID is positional; any other ID is an `--<noun>-id` option, such
as `--indexer-id`.

| Command group      | Description                                      |
| ------------------ | ------------------------------------------------ |
| `status`, `system` | Show status, ping, and restart or shut down the process. |
| `health-checks`    | Read the current health checks.                   |
| `tasks`            | Read scheduled tasks.                             |
| `backups`          | Read stored backup archives.                      |
| `updates`          | Read installed and available updates.             |
| `settings`         | Read server-side settings (`settings get host`).  |
| `releases`         | Search configured indexers and grab releases.     |
| `indexers`         | Manage indexers, schemas, tests, and statistics.  |
| `indexer-proxies`  | Manage indexer proxies and their actions.         |
| `applications`     | Manage downstream applications and check which indexers they receive. |
| `app-profiles`     | Manage application profiles.                      |
| `download-clients` | Manage download clients, schemas, tests, and actions. |
| `notifications`    | Manage notifications, schemas, tests, and actions. |
| `tags`             | Read tags.                                        |
| `tag-details`      | Read tags with the resources that use them.       |
| `commands`         | Run allowlisted background commands and wait.     |
| `history`          | Read paged, recent, and per-indexer history.      |
| `logs`             | Read paged log entries.                           |
| `log-files`        | Read the log-file list and log-file text.         |
| `completions`      | Generate static shell completions.                |
| `man`              | Generate manual pages for every command.          |

Run `prowlarr <COMMAND> --help` for the complete options and nested command
surface; the main commands end their help with examples.

Examples:

```sh
prowlarr status
prowlarr releases search --query "example" --indexer-id 7
prowlarr indexers stats
prowlarr indexers triage --history-limit 5
prowlarr history list --page 2 --page-size 100
prowlarr applications sync-check
```

Paged reads (`history list`, `logs list`) take `--page` (from 1) and
`--page-size` (1 to 1000, default 50).

## Global options

Every command accepts these options, listed under "Global options" in `--help`:

| Option | Meaning |
|---|---|
| `-o, --output table\|json\|csv` | Output format (default `table`); piping does not change it. |
| `--config <PATH>` | Config file (`PROWLARR_CONFIG`). |
| `--base-url <URL>` | Prowlarr base URL (`PROWLARR_BASE_URL`). |
| `--api-key <KEY>` | API key (`PROWLARR_API_KEY`); prefer the variable or config so the key stays out of process listings. |
| `-y, --yes` | Run destructive commands without asking. |
| `-v` / `-q` | More or less logging. |

## Destructive commands

Deletes, bulk deletes, `system restart`, `system shutdown` and `commands run`
are destructive. Before sending anything, such a command asks on stderr when
stdin is a terminal:

```text
prowlarr: about to delete Prowlarr indexer 7. Proceed? [y/N]
```

Only `y` or `yes` runs it; any other answer exits 1 with
`aborted; nothing was sent`. Without a terminal on stdin, as in scripts and
pipes, the command exits 2 without sending anything unless `--yes` is given.

## Output formats

`-o, --output table|json|csv` (default: `table`) is a global flag accepted by every command.
Logs go to stderr, so stdout carries only structured data when `-o json` or
`-o csv` is active, which makes it safe to pipe.

```sh
prowlarr -o json status | jq '{appName, version}'
prowlarr -o csv status
```

- **table**: one line per row. On a terminal the table fits its width and
  cuts long cells with a Unicode ellipsis (U+2026); piped, it is never cut. Booleans read `Yes`/`No`,
  release ages are rounded to one decimal and control characters are spaces, so
  that text cannot restyle the terminal (CSV and JSON keep the exact value),
  and an empty list shows its header and a `(none)` row. A single resource
  is a `Field | Value` card with nested keys as dotted paths.
- **csv**: a header row, then one row per item. The headers are the `snake_case`
  JSON keys, except in `test-all` and `applications sync-check`, which
  summarize each test in one column. A field holding `,`, `"`, a newline or a carriage return is quoted.
- **json**: Prowlarr's response under Prowlarr's names, including fields this
  version doesn't know. Keys are sorted. Prowlarr leaves out a field without a
  value; one sent as `null` may be left out too.

Nothing is masked: API keys, passwords and download links are printed as Prowlarr
returned them, and so are its error messages on stderr, where only control
characters become spaces. Logs do mask credentials.

A write prints what Prowlarr answered. A delete, which Prowlarr answers without a
resource, prints a receipt: `Operation`,
`<Noun> IDs`, `Count` and `Queued` in a table; `operation,<noun>_ids,count,queued`
in CSV, with ids joined by `;`; and
`{"operation", "<noun>Ids", "count", "queued"}` in JSON.

A format a command cannot write is a usage error before any request:
`prowlarr --output csv log-files get prowlarr.txt` exits 2.

Table headers and the `prowlarr:` prefix of error lines are coloured on a
terminal. `NO_COLOR` turns colour off; `CLICOLOR_FORCE` turns it on when
piped.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success, or a broken pipe |
| 1 | Runtime error, including a failed stdout write and input errors found after parsing |
| 2 | Usage error, including non-interactive destructive refusal without `--yes` |
| 3 | The check or command ran and reported failure |
| 4 | A command is only queued, or a queued command's outcome is unknown |

Code 3 covers invalid provider tests, failed application sync checks, a
`releases bulk-grab` that Prowlarr could only partly do, and waited-for commands
that finish without `completed`. Code 4 covers `commands run` without
`--wait` when the command has not finished, timeouts, missing command status, and status-read errors after queuing. Check the queued command's status
before retrying. Malformed JSON bodies and core input validation errors use code 1.

## Configuration

Config file default location: `prowlarr/config.toml` in the platform's
configuration directory when that file exists, otherwise
`~/.config/prowlarr/config.toml` (override with `--config <PATH>` or
`PROWLARR_CONFIG`).

Resolution precedence per key (highest first): CLI flag, then `PROWLARR_*` env,
then `PROWLARR_*_FILE` env, then `config.toml`, then built-in defaults. Only the
winning source is used, so a lower layer's API-key file is never opened. An
unset or empty variable falls through to the next source; a set but malformed
winning value, such as a non-numeric timeout or a base URL that is not
`http`/`https`, is a configuration error naming the variable.

| Flag / Env                      | Description                                           |
| ------------------------------- | ----------------------------------------------------- |
| `--base-url` / `PROWLARR_BASE_URL` | Upstream API base URL.                                |
| `--api-key` / `PROWLARR_API_KEY`   | API key sent as the `X-Api-Key` header.               |
| `PROWLARR_API_KEY_FILE`            | Path to a file containing the API key.                |
| `--config` / `PROWLARR_CONFIG`     | Path to `config.toml`.                                |
| `PROWLARR_LOG_LEVEL`               | Log level: `trace`, `debug`, `info`, `warn`, `error`. |

Prefer `PROWLARR_API_KEY` or config over `--api-key` to avoid exposing the key in
process listings (e.g. `ps`).

See [config.toml.example](https://github.com/seferino-fernandez/prowlarr-rs/blob/main/config.toml.example) for all fields and defaults.
