//! What the catalogue declares about an operation besides its types: its id,
//! title and policy, and the face each compiled adapter shows.

use std::borrow::Cow;

/// Text that is either written out or built once from shared vocabulary.
#[derive(Clone, Copy, Debug)]
pub enum Text {
    /// Literal text.
    Static(&'static str),
    /// Text built from constants, such as a provider family's nouns.
    Computed(fn() -> String),
}

impl From<&'static str> for Text {
    fn from(text: &'static str) -> Self {
        Self::Static(text)
    }
}

impl Text {
    /// Returns the resolved text.
    #[must_use]
    pub fn get(&self) -> Cow<'static, str> {
        match self {
            Self::Static(text) => Cow::Borrowed(text),
            Self::Computed(build) => Cow::Owned(build()),
        }
    }
}

/// Where an operation appears in the CLI's command tree, and how the CLI
/// shows its output.
#[cfg(feature = "cli")]
#[derive(Clone, Copy, Debug)]
pub struct CliFace {
    /// Top-level command group, one of [`GROUPS`](crate::GROUPS).
    pub group: &'static str,
    /// Leaf command name within the group.
    pub name: &'static str,
    /// One-line help.
    pub about: Text,
    /// Long help shown by `--help`, when it differs from `about`.
    pub long_about: Option<&'static str>,
    /// Text shown after the options by `--help`, such as examples.
    pub after_long_help: Option<Text>,
    /// Explicit position in the group's command list; otherwise the
    /// operation's position in [`visit`](crate::visit()) decides.
    pub display_order: Option<usize>,
    /// A top-level alias command for the same operation, such as `status`.
    pub shortcut: Option<Shortcut>,
    /// Table and CSV view of the output.
    pub view: crate::View,
}

/// A top-level CLI command that runs an operation outside its group.
#[cfg(feature = "cli")]
#[derive(Clone, Copy, Debug)]
pub struct Shortcut {
    /// Top-level command name.
    pub name: &'static str,
    /// One-line help.
    pub about: &'static str,
}

/// How an operation appears as an MCP tool.
#[cfg(feature = "mcp")]
#[derive(Clone, Copy, Debug)]
pub struct McpFace {
    /// Tool name.
    pub name: &'static str,
    /// Tool description.
    pub description: Text,
    /// Operation ids this tool also serves.
    ///
    /// Each listed operation is hidden from MCP because this tool covers it,
    /// such as every family's `list` for the kind-keyed provider list, or the
    /// whole list that a paged tool reads a page of.
    pub covers: &'static [&'static str],
}

/// Whether an adapter exposes an operation.
#[derive(Clone, Copy, Debug)]
pub enum Exposure<F> {
    /// The adapter exposes the operation with this face.
    Exposed(F),
    /// The adapter deliberately leaves the operation out.
    Hidden {
        /// Why the adapter leaves it out.
        reason: &'static str,
    },
}

impl<F> Exposure<F> {
    /// Returns the face when the adapter exposes the operation.
    #[must_use]
    pub const fn face(&self) -> Option<&F> {
        match self {
            Self::Exposed(face) => Some(face),
            Self::Hidden { .. } => None,
        }
    }
}

/// An operation's safety policy: the source of the MCP tool annotations and
/// of whether an adapter asks for confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// The operation only reads.
    pub read_only: bool,
    /// The operation may destroy data or interrupt service.
    pub destructive: Option<bool>,
    /// Repeating the operation with the same input has no further effect.
    pub idempotent: bool,
    /// The operation may contact services outside Prowlarr.
    pub open_world: bool,
}

impl Policy {
    /// Reads Prowlarr's own state.
    pub const READ: Self = Self {
        read_only: true,
        destructive: Some(false),
        idempotent: true,
        open_world: false,
    };
    /// Reads through external indexers.
    pub const SEARCH: Self = Self {
        open_world: true,
        ..Self::READ
    };
    /// Creates a resource whose validation may contact an external service.
    pub const EXTERNAL_CREATE: Self = Self {
        read_only: false,
        destructive: Some(false),
        idempotent: false,
        open_world: true,
    };
    /// Replaces a resource whose validation may contact an external service.
    pub const EXTERNAL_UPDATE: Self = Self {
        idempotent: true,
        ..Self::EXTERNAL_CREATE
    };
    /// Creates a resource without contacting an external service.
    pub const CLOSED_CREATE: Self = Self {
        open_world: false,
        ..Self::EXTERNAL_CREATE
    };
    /// Replaces a resource without contacting an external service.
    pub const CLOSED_UPDATE: Self = Self {
        open_world: false,
        ..Self::EXTERNAL_UPDATE
    };
    /// Permanently deletes resources.
    pub const DELETE: Self = Self {
        read_only: false,
        destructive: Some(true),
        idempotent: true,
        open_world: false,
    };
    /// Permanently deletes resources, which Prowlarr may also remove from its
    /// downstream applications.
    pub const EXTERNAL_DELETE: Self = Self {
        open_world: true,
        ..Self::DELETE
    };
    /// Tests, actions and grabs that contact external services.
    pub const EXTERNAL_ACTION: Self = Self::EXTERNAL_CREATE;
    /// External work that may also destroy data, such as a background command.
    pub const DESTRUCTIVE_EXTERNAL_ACTION: Self = Self {
        destructive: Some(true),
        ..Self::EXTERNAL_ACTION
    };
    /// Restarts or stops the Prowlarr process.
    pub const PROCESS_ACTION: Self = Self {
        read_only: false,
        destructive: Some(true),
        idempotent: false,
        open_world: false,
    };

    /// Reports whether an adapter must confirm the operation before running it.
    ///
    /// Returns `true` when [`Self::destructive`] is `Some(true)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_catalog::Policy;
    ///
    /// assert!(!Policy::READ.needs_confirmation());
    /// assert!(Policy::DELETE.needs_confirmation());
    /// ```
    #[must_use]
    pub const fn needs_confirmation(&self) -> bool {
        matches!(self.destructive, Some(true))
    }
}

/// Everything the catalogue declares about one operation besides its types.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Snake-case operation id, such as `indexers_delete`.
    pub id: &'static str,
    /// Sentence-case human title, such as `Delete Prowlarr indexer`.
    pub title: &'static str,
    /// Safety policy.
    pub policy: Policy,
    /// The CLI command, or why the CLI leaves the operation out.
    #[cfg(feature = "cli")]
    pub cli: Exposure<CliFace>,
    /// The MCP tool, or why the MCP server leaves the operation out.
    #[cfg(feature = "mcp")]
    pub mcp: Exposure<McpFace>,
}
