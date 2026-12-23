//! The trait an operation implements to be served as an MCP tool.

use std::future::Future;

use prowlarr_core::ProwlarrClient;
use prowlarr_core::redact::Redacted;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::{Failure, Operation};

/// An operation the `prowlarr-mcp` server exposes as a tool.
pub trait McpOperation: Operation {
    /// The tool's JSON arguments; [`NoArgs`] for a tool without input.
    type Args: DeserializeOwned + JsonSchema + Send + 'static;
    /// Adapter-only input that shapes the result, such as `verbose`.
    type Shape: Send;
    /// The structured tool result.
    type Result: Serialize + JsonSchema + 'static;

    /// Validates the arguments and splits them into parameters and shape.
    ///
    /// # Errors
    ///
    /// Returns a body-safe [`Failure`] for invalid input.
    fn params(args: Self::Args) -> Result<(Self::Params, Self::Shape), Failure>;

    /// Shapes the shared output into the tool result.
    fn result(output: Self::Output, shape: Self::Shape) -> Self::Result;

    /// Runs the tool and redacts its shaped result once.
    ///
    /// # Errors
    ///
    /// Returns the [`Failure`] of [`McpOperation::params`], of the call, or of
    /// serializing the result.
    fn handle_tool(
        client: &ProwlarrClient,
        args: Self::Args,
    ) -> impl Future<Output = Result<Redacted<Self::Result>, Failure>> + Send {
        async move {
            let (params, shape) = Self::params(args)?;
            let output = Self::call(client, params).await?;
            Ok(Redacted::new(&Self::result(output, shape))?)
        }
    }
}

/// Arguments of a tool without input: only the empty object decodes, as the
/// tool's empty input schema advertises.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}
