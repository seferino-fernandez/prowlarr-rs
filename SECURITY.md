# Security policy

## Supported versions

Only the latest release of each crate (`prowlarr-core`, `prowlarr-catalog`,
`prowlarr-cli`, `prowlarr-mcp`) gets security fixes. Upgrade before reporting
if you can.

## Reporting a vulnerability

Report it privately through GitHub:
[open a private security advisory](https://github.com/seferino-fernandez/prowlarr-rs/security/advisories/new).
Please don't open a public issue, discussion or pull request for it.

Include:

- the affected crate and version, and the Prowlarr version if it matters;
- what an attacker can do, and the steps or input that show it;
- any fix you have in mind.

The advisory thread is where the fix is discussed and the disclosure is
coordinated. Reporters are credited in the published advisory unless they ask
not to be.

## In scope

Anything that could expose a Prowlarr API key or other secret in logs or process
listings, let an MCP client run a destructive tool that read-only mode or
confirmation should have blocked, or send requests somewhere other than the
configured Prowlarr server. The one exception for logs is documented under
[Logging](README.md#logging).

Command output, MCP tool results and the error messages that quote Prowlarr are
not masked: they carry the values Prowlarr returned, including API keys,
passwords, cookies and download links that hold the API key. A secret there is expected, so give an MCP client access
only if you trust it with your Prowlarr credentials.

Vulnerabilities in Prowlarr itself belong to the
[Prowlarr project](https://github.com/Prowlarr/Prowlarr).
