//! [`Operation`]: crate::Operation
//! [`Spec`]: crate::Spec
//! [`Policy`]: crate::Policy
//! [`Policy::needs_confirmation`]: crate::Policy::needs_confirmation
//! [`Receipt`]: crate::Receipt
//! [`visit`]: crate::visit()
#![cfg_attr(feature = "cli", doc = "[`View`]: crate::View")]
#![cfg_attr(feature = "cli", doc = "[`CliFace`]: crate::CliFace")]
#![cfg_attr(feature = "mcp", doc = "[`McpFace`]: crate::McpFace")]
#![doc = include_str!("../README.md")]

#[cfg(feature = "cli")]
pub mod cli;
#[cfg(any(feature = "cli", feature = "mcp"))]
pub mod decode;
mod failure;
mod groups;
#[cfg(feature = "mcp")]
pub mod mcp;
mod operation;
pub mod ops;
mod receipt;
mod spec;
#[cfg(feature = "cli")]
pub mod view;
#[cfg(feature = "cli")]
pub mod views;
mod visit;

pub use failure::Failure;
pub use groups::{GROUPS, Group};
pub use operation::Operation;
pub use receipt::Receipt;
#[cfg(feature = "mcp")]
pub use spec::McpFace;
#[cfg(feature = "cli")]
pub use spec::{CliFace, Shortcut};
pub use spec::{Exposure, Policy, Spec, Text};
#[cfg(feature = "cli")]
pub use view::{Column, View};
pub use visit::{Visitor, visit};

#[cfg(test)]
mod tests;
