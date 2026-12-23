//! The MCP face of an operation: its JSON parameters, how they become the
//! operation's parameters, and the shape of its tool result.

mod items;
mod macros;
mod operation;
mod params;
pub mod views;

pub use items::{Items, OpaqueResult};
pub use operation::{McpOperation, NoArgs};
pub use params::{
    BodyParams, IdBodyParams, IdParams, VerboseParams, decode_body, id_list_schema,
    optional_timestamp, timestamp,
};

#[cfg(test)]
mod tests;
