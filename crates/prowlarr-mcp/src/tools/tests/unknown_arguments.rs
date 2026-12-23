//! An undeclared argument is refused for every tool, before confirmation and
//! before any request.

use prowlarr_core::testing::InMemory;
use serde_json::json;

use crate::tools::test_support::{
    Client, assert_sent, call_as, catalogue_tool_count, complete, error_text, list_tools, request,
    tools_for,
};

#[tokio::test]
async fn every_listed_tool_refuses_an_unknown_argument_without_contacting_prowlarr() {
    let upstream = InMemory::new();
    let tools = tools_for(&upstream);
    let listed = list_tools(&tools, Client::Eliciting).await;
    assert_eq!(listed.len(), catalogue_tool_count());

    let mut cases = 0_usize;
    for tool in &listed {
        let name = tool.name.as_ref();
        let result = complete(
            call_as(
                &tools,
                Client::Eliciting,
                request(name, json!({"__unknown": 1})),
            )
            .await,
        );
        let text = error_text(&result);
        assert!(
            text.starts_with(r#"invalid_arguments: unknown argument "__unknown"; "#),
            "{name}: {text}"
        );
        cases = cases.saturating_add(1);
    }

    assert_eq!(cases, listed.len());
    assert_sent(&upstream, &[]);
}
