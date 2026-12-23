//! Runs the MCP server over standard input and output.

use rmcp::ServiceExt;

use crate::config::ServerConfig;
use crate::tools::AppTools;

/// Serves the MCP server over stdio with an already-built `api_client`.
pub(crate) async fn serve(
    config: &ServerConfig,
    api_client: prowlarr_core::ProwlarrClient,
) -> anyhow::Result<()> {
    let tools = AppTools::new(api_client, &config.mcp);
    let service = tools.serve(rmcp::transport::io::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
