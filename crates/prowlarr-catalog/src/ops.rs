//! The operations, one module per CLI command group.
//!
//! Each operation is a unit type implementing [`Operation`](crate::Operation)
//! and, with the matching features, its CLI and MCP faces. Provider families
//! share generic operations in [`providers`].

pub mod app_profiles;
pub mod applications;
pub mod commands;
mod faces;
pub mod history;
pub mod indexers;
pub mod logs;
mod macros;
pub mod providers;
pub mod releases;
pub mod system;
pub mod tags;

#[cfg(feature = "mcp")]
use faces::mcp;
#[cfg(feature = "cli")]
use faces::{cli, with_examples};
pub(crate) use macros::{cli_without_args, mcp_by_id, mcp_without_args, spec};
