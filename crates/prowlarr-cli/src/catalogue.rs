//! The CLI adapter over the operation catalogue: every curated command, its
//! arguments and its dispatch come from [`prowlarr_catalog::visit`].

mod invocation;
mod tree;

pub(crate) use invocation::{Invocation, invocation};
pub(crate) use tree::{augment, has_command};

#[cfg(test)]
mod inventory_tests;
#[cfg(test)]
mod tests;
