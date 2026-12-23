//! MCP tools for the Prowlarr API, registered from the operation catalogue.

mod arguments;
mod catalogue;
mod confirm;
mod handler;
mod pipeline;
mod schema;
mod server;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
mod types;

pub(crate) use handler::AppTools;
