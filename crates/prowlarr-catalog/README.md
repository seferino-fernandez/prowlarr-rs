# prowlarr-catalog

Internal operation catalog crate shared by `prowlarr-cli` (`prowlarr`) and
`prowlarr-mcp`. It is published so those crates can depend on it on crates.io,
and is not intended as a standalone public API; direct library consumers should
depend on `prowlarr-core` instead.

Each curated Prowlarr operation is described once, as a type
implementing [`Operation`]:

- its [`Spec`]: a snake-case `id` (such as `indexers_delete`), a sentence-case
  `title`, its safety [`Policy`], and the face each adapter shows: the CLI
  command (group, name, help, table [`View`]) with the `cli` feature and the MCP
  tool (name, description) with the `mcp` feature;
- its typed parameters, built from `prowlarr-core`'s bounded types;
- `call`, which runs the parameters against a `ProwlarrClient`, and `handle`,
  which serializes the result to JSON without masking it.

Writes without a resource to return (deletes, bulk updates and deletes,
restart, shutdown, and commands run without waiting) return a [`Receipt`], such
as `{"operation": "indexers_delete", "indexerIds": [7], "count": 1, "queued": false}`.
[`Policy::needs_confirmation`] tells an adapter which operations to confirm.

[`visit`] walks the whole catalogue. The CLI builds its clap command tree and
dispatch from it, and the MCP server registers its tools from it, so the two
surfaces stay at parity by construction.

Where operations differ only in the resource they act on and share a safety
policy, the MCP server merges them into one tool keyed by an argument. Each
provider family keeps its own CLI command group, while one kind-keyed tool
per verb, such as `prowlarr_list_providers`, serves every family; its
`McpFace::covers` lists the per-family operations it serves, and those are
hidden from MCP.

An operation is declared separately for each surface only when the two need
different output. Prowlarr has no paging for history since a date, so
`prowlarr history since` prints the whole list while
`prowlarr_list_history_since` returns one page that fits an agent's context.
Decode only the page in such a tool, with a paged method in `prowlarr-core`.

## Example

```rust
use prowlarr_catalog::{Operation, Visitor, visit};

struct Ids(Vec<&'static str>);
impl Visitor for Ids {
    fn operation<O: Operation>(&mut self) {
        self.0.push(O::SPEC.id);
    }
}

let mut ids = Ids(Vec::new());
visit(&mut ids);
assert!(ids.0.contains(&"tags_list"));
```

## Features

- `cli`: each operation's [`CliFace`] and `CliOperation`, covering clap arguments, JSON
  bodies read from a file or stdin, table views and exit outcomes.
- `mcp`: each operation's [`McpFace`] and `McpOperation`, covering JSON parameters with
  their schemas, MCP-side caps, and the tool result shape (collections as
  `{items, count}`, provider summaries by default).

Genuine differences between the adapters live in these faces; everything else
is shared. Each face compiles only with its feature, so neither adapter's
binary carries the other's text.

## Adding an operation

1. Add the operation type, its `Spec`, its `call`, and its `cli` and `mcp`
   faces to the family module under `src/ops/`, and register it in `visit`.
2. Add its exact requests to the request table in `tests/it/requests.rs`.
3. Raise the one deliberate operation count in `src/tests.rs`.
4. Run the tests and accept the changed MCP tool inventory and CLI output
   snapshots with `cargo insta review`.
5. Put everything an agent needs to call the tool in its MCP description
   (the server instructions hold only rules for every tool), and document the
   command and tool in the CLI and MCP READMEs (the MCP README also states
   the tool count).

[`Operation`]: https://docs.rs/prowlarr-catalog/latest/prowlarr_catalog/trait.Operation.html
[`Spec`]: https://docs.rs/prowlarr-catalog/latest/prowlarr_catalog/struct.Spec.html
[`Policy`]: https://docs.rs/prowlarr-catalog/latest/prowlarr_catalog/struct.Policy.html
[`Policy::needs_confirmation`]: https://docs.rs/prowlarr-catalog/latest/prowlarr_catalog/struct.Policy.html#method.needs_confirmation
[`Receipt`]: https://docs.rs/prowlarr-catalog/latest/prowlarr_catalog/struct.Receipt.html
[`visit`]: https://docs.rs/prowlarr-catalog/latest/prowlarr_catalog/fn.visit.html
[`View`]: https://docs.rs/prowlarr-catalog/latest/prowlarr_catalog/view/enum.View.html
[`CliFace`]: https://docs.rs/prowlarr-catalog/latest/prowlarr_catalog/struct.CliFace.html
[`McpFace`]: https://docs.rs/prowlarr-catalog/latest/prowlarr_catalog/struct.McpFace.html
