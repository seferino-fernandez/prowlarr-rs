# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/seferino-fernandez/prowlarr-rs/compare/v0.1.1...v0.2.0) - 2026-12-25

### Added

- *(cli)* [**breaking**] show the severity of health checks
- [**breaking**] take syncing out of the application sync check
- [**breaking**] return exactly what Prowlarr sends, and page large MCP reads ([#7](https://github.com/seferino-fernandez/prowlarr-rs/pull/7))
- [**breaking**] return Prowlarr's data unmasked ([#4](https://github.com/seferino-fernandez/prowlarr-rs/pull/4))
- *(core)* [**breaking**] allow new enum values and query fields without a breaking release
- *(mcp)* [**breaking**] return the page properties this client does not know
- *(mcp)* [**breaking**] return the sort order of history and log pages

### Fixed

- [**breaking**] show Prowlarr's message for other failed requests too
- *(cli)* do not say that a failed read may have reached Prowlarr
- [**breaking**] return Prowlarr's error messages exactly as sent
- *(mcp)* [**breaking**] name the action and its targets in a confirmation
- *(cli)* draw readable tables on a terminal that reports 0 columns
- name the directory that man pages cannot be written to
- [**breaking**] name the releases that a bulk grab left out
- *(cli)* exit on a connect timeout during a stalled DNS lookup
- *(cli)* [**breaking**] show one row per provider in test-all
- *(cli)* show Prowlarr's reason for a refused request
- *(cli)* keep terminal control characters out of tables and messages
- *(core)* ask only for the tokio features the library uses
- *(core)* [**breaking**] report a broken answer for what it is
- *(core)* [**breaking**] refuse config values that cannot work
- *(core)* [**breaking**] refuse unknown keys in a bulk body
- say where a JSON body is wrong
- *(core)* [**breaking**] refuse an update whose body has another id
- *(core)* [**breaking**] report any HTTP 400 without test results as an API error
- *(core)* mask any unusable base URL in the Debug output of overrides
- *(core)* [**breaking**] refuse an update whose body spells `id` in another case
- *(core)* [**breaking**] order command priorities from low to high
- *(core)* [**breaking**] return NotFound for a missing tag detail or command
- *(core)* refuse a path segment with a tab or line break
- *(core)* mask a base URL's password in the Debug output of overrides
- *(core)* [**breaking**] name the file and the reason in config errors
- *(core)* report every validation failure of a rejected save
- *(core)* mask credentials in the Debug output of releases and history
- *(core)* keep logged errors readable after saving a masked resource
- *(core)* keep credentials that Prowlarr marks as normal out of logs
- *(core)* read every failed provider test
- *(mcp)* do not repeat a bad sort direction in the history error
- say in a confirmation that a bulk delete names no ids
- *(mcp)* tell clients that provider deletes and bulk edits reach other apps
- *(mcp)* refuse an unknown protocol in the indexer statistics filter
- *(mcp)* [**breaking**] check a request body before asking for confirmation
- keep the carriage returns of a log file
- *(mcp)* advertise provider results as open objects
- *(mcp)* give a next step that fits every oversized result
- *(mcp)* report a completion script that cannot be written
- *(mcp)* write no colour codes to a log that is not a terminal
- *(mcp)* do not warn about a retry after a failed read
- *(mcp)* say that a write with an oversized result was carried out
- *(mcp)* never run a cancelled call after a late confirmation

### Other

- *(cli)* check that error text cannot send escape codes
- correct statements that disagree with the code
- run the tests on macOS and Windows
- make the weak tests able to fail
- *(catalog)* [**breaking**] classify an outcome from the typed result
- correct help and docs that disagree with the code
- *(cli)* keep one output snapshot per command
- install the library with cargo add
- *(core)* [**breaking**] remove two unused items
- keep the config tests off the developer's own config
- *(core)* build the secret matchers only for a failed request
- *(mcp)* describe the receipts and commands that tools return now

## [0.1.1](https://github.com/seferino-fernandez/prowlarr-rs/compare/v0.1.0...v0.1.1) - 2026-12-23

### Other

- fix broken links in the crate READMEs ([#2](https://github.com/seferino-fernandez/prowlarr-rs/pull/2))
