# Prowlarr MCP server

Rules for every tool; each tool's description covers the rest.

- IDs are positive integers. Zero or a negative ID is rejected before anything is sent to Prowlarr.
- List tools return compact summaries wherever records are large; their descriptions name the summary fields. Pass `verbose: true` for full records, or use the matching get tool. Paged lists also return `page`, `page_size` and `total_records`.
- Body-bearing tools take a complete JSON body. Updates take the route `id` separately and never merge the body with what is stored.
- Results are what Prowlarr returned, including any API key, password or cookie in them. Do not repeat such values unless asked. Prowlarr itself sends `********` for some stored provider secrets; send it back unchanged in an update to keep the stored value.
- Destructive tools may ask for confirmation through form elicitation; each confirmation is good for one call. Depending on the server's `confirm_destructive` setting, a client without form elicitation either runs them unasked or is refused with `confirmation_required`. Arguments are checked before any confirmation.
- In read-only mode only reading tools are listed, and any other tool is refused with `read_only`.
- `response_too_large` means the result did not fit the response budget. Narrow a read with a smaller `page_size`, a filter or a get tool. When the error says that the call was carried out, do not repeat it.
- Background commands are asynchronous. The record of a command may still say that it is queued or running; read it again by its id until its status is final.
- Deletes return a receipt with the ids that were asked for: `{"operation", "<noun>Ids", "count", "queued"}`. Prowlarr also accepts the id of a provider that does not exist, so a receipt does not prove that it did.
- Tool annotations state each tool's policy: read-only, destructive, idempotent, and whether it may contact external services.
