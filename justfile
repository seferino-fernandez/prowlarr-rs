[private]
default:
    @just --list

# Run the complete non-mutating repository gate
verify:
    just hygiene
    cargo fmt --all --check
    just lint
    just test
    just doc
    cargo deny check
    cargo shear

# Run fast hygiene checks without modifying files
hygiene:
    typos
    tombi format --check
    tombi lint --error-on-warnings
    ast-grep scan . .github
    ast-grep test

# Lint with strict Clippy: every feature, then default features
lint:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked -p prowlarr-core --lib --no-default-features -- -D warnings

# Run tests and doctests across default, all, and feature-sliced configurations
test:
    cargo nextest run --workspace --all-targets
    cargo nextest run --workspace --all-targets --all-features
    cargo test --doc --workspace
    cargo test --doc --workspace --all-features
    cargo test --doc -p prowlarr-core --no-default-features
    cargo test --doc -p prowlarr-catalog --no-default-features
    cargo test --doc -p prowlarr-catalog --features cli
    cargo test --doc -p prowlarr-catalog --features mcp

# Build API docs, failing on rustdoc warnings, across workspace and feature slices
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --all-features
    RUSTDOCFLAGS="-D warnings" cargo doc --document-private-items --no-deps --workspace --all-features
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p prowlarr-core --no-default-features
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p prowlarr-catalog --no-default-features
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p prowlarr-catalog --features cli
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p prowlarr-catalog --features mcp

# Build API docs with every feature and open them in a browser
docs-open:
    cargo doc --no-deps --workspace --all-features --open

# Format code with rustfmt and apply Clippy's auto-fixable suggestions
fmt:
    cargo fmt --all
    cargo clippy --all-targets --all-features --fix --allow-dirty --allow-staged

# Generate an HTML coverage report from nextest runs and open it in a browser
coverage:
    cargo llvm-cov nextest --open --html

# Check prowlarr-core for semver-breaking changes against the last published release
semver-check:
    cargo semver-checks check-release -p prowlarr-core

# Build the project in debug mode
build:
    cargo build

# Print a static CLI completion script (bash|elvish|fish|nushell|powershell|zsh); redirect to install
completions shell="zsh":
    cargo run --quiet -p prowlarr-cli -- completions {{shell}}

# Print a static MCP-server completion script (bash|elvish|fish|nushell|powershell|zsh); redirect to install
completions-mcp shell="zsh":
    cargo run --quiet -p prowlarr-mcp -- completions {{shell}}

# Generate man pages for the CLI into <dir> (created if missing; default ./man)
man dir="man":
    cargo run --quiet -p prowlarr-cli -- man {{dir}}

# Generate man pages for the MCP server into <dir> (created if missing; default ./man)
man-mcp dir="man":
    cargo run --quiet -p prowlarr-mcp -- man {{dir}}

# Install both the CLI and MCP server in parallel
[parallel]
install: install-cli install-mcp

# Install the prowlarr CLI tool
install-cli:
    cargo install --path crates/prowlarr-cli

# Install the prowlarr MCP server
install-mcp:
    cargo install --path crates/prowlarr-mcp

# Launch the MCP Inspector UI against the debug build of prowlarr-mcp over stdio (requires `just build` first)
inspect:
    npx -y @modelcontextprotocol/inspector@latest ./target/debug/prowlarr-mcp

# Print instructions for cutting a release via release-plz
release:
    @printf '%s\n' \
        'Releases are automated by release-plz (.github/workflows/release-plz.yml):' \
        '  1. Merge conventional commits to main; release-plz opens/updates a release PR.' \
        '  2. Review and merge the release PR to publish crates via crates.io Trusted Publishing' \
        '     and create the v<version> GitHub Release.' \
        '  3. Publishing the GitHub Release triggers release-binaries.yml to build/upload' \
        '     release archives and update the Homebrew tap.'

# Build with cargo-audit (dependency metadata embedded), then scan the binaries for known vulnerabilities
audit:
    cargo auditable build --release
    cargo audit bin target/release/prowlarr
    cargo audit bin target/release/prowlarr-mcp

# Remove the target directory and all build artifacts
clean:
    cargo clean
