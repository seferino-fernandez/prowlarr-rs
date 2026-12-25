# prowlarr-core

Async Rust client for the [Prowlarr](https://prowlarr.com) indexer-management API.

Use [`ProwlarrClient`] for grouped, authenticated workflows such as release search,
provider management and settings updates. Client clones share private transport
state; all routes encode individual path segments and preserve base URL prefixes.
The [`models`] modules provide request and response types.

`Config.base_url` is a [`BaseUrl`], validated when it is parsed
(absolute `http`/`https`, no user info). Search uses [`models::SearchType`],
[`models::SearchLimit`] and [`models::Offset`]; paged reads use
[`models::Page`] and [`models::PageSize`], history filters use
[`models::HistoryEventFilter`], per-indexer history uses [`models::HistoryLimit`],
and indexer triage uses [`models::TriageHistoryLimit`]. Each bounded value rejects an out-of-range value when it
is parsed or deserialized, before any request, and takes an optional tighter
`MAX` such as `PageSize<100>`.

## Features

- Authenticated HTTP workflows through `ProwlarrClient`.
- Layered configuration: caller overrides, `PROWLARR_*` environment variables,
  `PROWLARR_*_FILE` secret files, `config.toml`, then defaults.
- Typed errors for invalid input, transport failures, authentication, rate
  limiting, upstream responses, and decoding.
- Response values returned unmasked and complete: a property a model does not
  define is kept in its `extra` field and serializes back with the rest, and
  `ApiError::message` is Prowlarr's own text. Only what ends up in logs masks
  credentials: the `Display` and `Debug` output of errors, and the `Debug`
  output of providers, settings, test results, releases and history records;
  other models, such as `Log`, print their fields as they are.

## Installation

```shell
cargo add prowlarr-core
```

## Quick start

Build a client from a base URL and an API key:

```rust
use std::time::Duration;

use prowlarr_core::{BaseUrl, ProwlarrClient, SecretString};

let client = ProwlarrClient::builder()
    .base_url(BaseUrl::parse("http://localhost:9696")?)
    .api_key(SecretString::from("your-api-key"))
    .timeout(Duration::from_secs(30))
    .build()?;
assert!(format!("{client:?}").contains("http://localhost:9696/"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

Or load the layered configuration and build the client from it:

```rust,no_run
use prowlarr_core::{Config, ConfigOverrides, ProwlarrClient};

# async fn run() -> prowlarr_core::Result<()> {
let config = Config::load(None, &ConfigOverrides::default())?;
let client = ProwlarrClient::from_config(&config)?;

let status = client.system().status().await?;
assert!(
    status
        .version
        .as_ref()
        .is_some_and(|version| !version.is_empty())
);
# Ok(())
# }
```

Set the API key via `PROWLARR_API_KEY`, `PROWLARR_API_KEY_FILE`, or `api_key` in `config.toml`
before constructing the client.

`ProwlarrClientBuilder::http_client` sends requests through your own
`reqwest::Client`. Build it with `redirect(reqwest::redirect::Policy::none())`:
the API key is attached to every request, and a followed redirect would carry
it to another origin.

## Raw requests

`ProwlarrClient::request` reaches an endpoint the typed handles do not cover.
It takes the path as segments and goes through the same checks as every typed
call: segments are percent-encoded, `.` and `..` are refused, and error bodies
are capped at 8 KiB.

```rust,no_run
use prowlarr_core::models::Tag;
use prowlarr_core::{Method, ProwlarrClient, SecretString};

# async fn run() -> prowlarr_core::Result<()> {
let client = ProwlarrClient::builder()
    .api_key(SecretString::from("your-api-key"))
    .build()?;
let tags = client
    .request(Method::GET, ["api", "v1", "tag"])
    .send::<Vec<Tag>>()
    .await?;
# drop(tags);
# Ok(())
# }
```

## Waiting for commands

`Commands::wait` and `Commands::run_and_wait` read a background command every
poll interval until it finishes or the timeout elapses, then return the last
record read. `CommandWaitOptions::new` rejects a zero poll interval and one
longer than the timeout, and is the only way to build the options:

```rust,compile_fail
use std::time::Duration;

let options = prowlarr_core::CommandWaitOptions {
    poll_interval: Duration::ZERO,
    timeout: Duration::from_secs(1),
};
```

`ApiError` is built only by the client, which masks the credentials in its
`Display` and `Debug` output:

```rust,compile_fail
let error = prowlarr_core::error::ApiError {
    status: 500,
    message: String::new(),
};
```

## Cancellation

Dropping the future of any async method stops local response handling and leaves
the client usable. Reads are cancel safe and can be retried. Writes are not:
once a request has been sent, Prowlarr may already have acted on it,
so a dropped write leaves the outcome unknown, as [`Error::outcome_unknown`]
reports for a failed one: read the resource back before retrying.

## Feature flags

- `config` (default): `Config`, `ConfigOverrides`, the `config` and `env`
  modules and `ProwlarrClient::from_config`. Without it the client is built
  with `ProwlarrClient::builder` alone, and `toml` and `dirs` are not compiled.
- `clap`: implements `clap::ValueEnum` for wire enums over their known values, for strict CLI argument parsing.
- `schema`: derives `schemars::JsonSchema` for public API models.
- `test-util`: the `testing` module and `ProwlarrClientBuilder::transport`.
  `testing::InMemory` answers requests from queued responses, keyed by
  method and route template, and records each request exactly as the client
  built it, so code built on the client is tested without an HTTP server.
  Not covered by semver.

## Modules

- [`base_url`] validates Prowlarr base URLs.
- [`client`] groups the primary high-level workflows.
- [`config`] documents configuration sources and precedence (`config` feature).
- [`env`] abstracts environment-variable lookup (`config` feature).
- [`error`] defines typed client, configuration, and decoding errors.
- [`models`] contains request and response types.
- [`prelude`] re-exports the client, its error type and the identifier newtypes.
- [`redact`] masks credentials in text you are about to log.
- [`testing`] provides the in-memory transport (`test-util` feature).

[`ProwlarrClient`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/client/struct.ProwlarrClient.html
[`BaseUrl`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/base_url/struct.BaseUrl.html
[`Error::outcome_unknown`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/error/enum.Error.html#method.outcome_unknown
[`base_url`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/base_url/index.html
[`client`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/client/index.html
[`config`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/config/index.html
[`env`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/env/index.html
[`error`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/error/index.html
[`models`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/models/index.html
[`models::SearchType`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/models/enum.SearchType.html
[`models::SearchLimit`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/models/query_value/struct.SearchLimit.html
[`models::Offset`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/models/query_value/struct.Offset.html
[`models::Page`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/models/query_value/struct.Page.html
[`models::PageSize`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/models/query_value/struct.PageSize.html
[`models::HistoryEventFilter`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/models/history_event_type/enum.HistoryEventFilter.html
[`models::HistoryLimit`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/models/query_value/struct.HistoryLimit.html
[`models::TriageHistoryLimit`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/models/query_value/struct.TriageHistoryLimit.html
[`prelude`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/prelude/index.html
[`redact`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/redact/index.html
[`testing`]: https://docs.rs/prowlarr-core/latest/prowlarr_core/testing/index.html

## License

[MIT](https://github.com/seferino-fernandez/prowlarr-rs/blob/main/LICENSE)
