//! Goldens of the whole `tools/call` result an agent receives: a list, a
//! tool error, and a success replaced because it exceeds the budget.

use prowlarr_core::Method;
use prowlarr_core::testing::InMemory;
use serde_json::json;

use crate::tools::test_support::{call_tool, tools_for, tools_with_budget};

fn tags(count: i32) -> serde_json::Value {
    (1..=count)
        .map(|id| json!({ "id": id, "label": format!("tag {id}") }))
        .collect()
}

#[tokio::test]
async fn a_list_result_carries_items_as_structured_content_and_text() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/tag", 200, &tags(2));

    let result = call_tool(&tools_for(&server), "prowlarr_list_tags", json!({})).await;

    insta::assert_json_snapshot!("list_result", result);
}

#[tokio::test]
async fn a_failed_call_is_a_tool_error_with_its_public_message() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/tag/{id}",
        404,
        &json!({ "message": "NotFound" }),
    );

    let result = call_tool(&tools_for(&server), "prowlarr_get_tag", json!({ "id": 9 })).await;

    insta::assert_json_snapshot!("tool_error", result);
}

#[tokio::test]
async fn an_oversized_success_becomes_a_response_too_large_tool_error() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/tag", 200, &tags(40));

    let result = call_tool(
        &tools_with_budget(&server, 512),
        "prowlarr_list_tags",
        json!({}),
    )
    .await;

    insta::assert_json_snapshot!("response_too_large", result);
}
