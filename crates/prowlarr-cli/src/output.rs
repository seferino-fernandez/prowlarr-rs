//! Command results and the CLI's single output boundary.

mod card;
mod cell;
mod csv;
mod emit;
mod format;
mod receipt;
mod table;

pub(crate) use cell::printable;
pub(crate) use emit::{Output, emit};
pub(crate) use format::OutputFormat;
pub(crate) use prowlarr_catalog::View;
pub(crate) use prowlarr_catalog::cli::Outcome;
pub(crate) use table::{TableStyle, TableWidth};

#[cfg(test)]
mod tests;
