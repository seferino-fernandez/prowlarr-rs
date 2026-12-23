//! Builders for the CLI and MCP faces of operations with literal text.

/// A CLI leaf with a literal one-line help.
#[cfg(feature = "cli")]
pub(super) const fn cli(
    group: &'static str,
    name: &'static str,
    about: &'static str,
    view: crate::View,
) -> crate::CliFace {
    crate::CliFace {
        group,
        name,
        about: crate::Text::Static(about),
        long_about: None,
        after_long_help: None,
        display_order: None,
        shortcut: None,
        view,
    }
}

/// `face` with `examples` shown after its options by `--help`.
#[cfg(feature = "cli")]
pub(super) const fn with_examples(face: crate::CliFace, examples: &'static str) -> crate::CliFace {
    crate::CliFace {
        after_long_help: Some(crate::Text::Static(examples)),
        ..face
    }
}

/// An MCP tool with a literal description.
#[cfg(feature = "mcp")]
pub(super) const fn mcp(name: &'static str, description: &'static str) -> crate::McpFace {
    crate::McpFace {
        name,
        description: crate::Text::Static(description),
        covers: &[],
    }
}
