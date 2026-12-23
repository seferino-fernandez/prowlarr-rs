//! [`AppTools`]: the rmcp tool handler. Owns the API client and the per-tool
//! entry table every call is checked against, built once per handler.

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::Arc;

use rmcp::model::Tool;

use prowlarr_core::ProwlarrClient;

use super::catalogue::{ToolEntry, entries};
use super::confirm::Confirmations;
use crate::config::{ConfirmDestructive, McpConfig};

/// MCP tool handler for the Prowlarr API.
///
/// A cheap handle: cloning it bumps one reference count, so every clone shares
/// the client, the tool table and the spent confirmations.
#[derive(Clone)]
pub(crate) struct AppTools(Arc<Inner>);

/// The state every [`AppTools`] handle shares.
pub(crate) struct Inner {
    pub(super) client: ProwlarrClient,
    /// Every tool by name, its schemas already closed.
    pub(super) entries: HashMap<&'static str, ToolEntry>,
    /// Every tool, sorted by name, as `tools/list` advertises it.
    pub(super) all_tools: Arc<[Tool]>,
    /// The read-only tools, sorted by name, as `tools/list` advertises them in
    /// read-only mode.
    pub(super) read_only_tools: Arc<[Tool]>,
    /// Maximum exact serialized size (bytes) of a tool result before it is
    /// replaced with a bounded `response_too_large` tool error.
    pub(super) max_response_bytes: usize,
    /// When destructive tools ask the client for confirmation.
    pub(super) confirm_destructive: ConfirmDestructive,
    /// Seals confirmation requests and remembers the spent ones.
    pub(super) confirmations: Confirmations,
    /// Whether only explicitly read-only tools are exposed and callable.
    pub(super) read_only: bool,
}

impl AppTools {
    /// Builds a handler around an already-constructed client with the MCP
    /// settings `mcp`.
    ///
    /// Registers every catalogue tool and closes each tool's schemas once, so
    /// requests never rebuild routes or copy schemas.
    pub(crate) fn new(client: ProwlarrClient, mcp: &McpConfig) -> Self {
        let entries: HashMap<_, _> = entries().into_iter().collect();
        let mut all_tools: Vec<Tool> = entries.values().map(|entry| entry.tool.clone()).collect();
        all_tools.sort_by(|left, right| left.name.cmp(&right.name));
        let read_only_tools = all_tools
            .iter()
            .filter(|tool| {
                entries
                    .get(tool.name.as_ref())
                    .is_some_and(|entry| entry.read_only)
            })
            .cloned()
            .collect();
        Self(Arc::new(Inner {
            client,
            entries,
            all_tools: all_tools.into(),
            read_only_tools,
            max_response_bytes: mcp.max_response_bytes,
            confirm_destructive: mcp.confirm_destructive,
            confirmations: Confirmations::new(),
            read_only: mcp.read_only,
        }))
    }
}

impl Deref for AppTools {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}
