use super::coverage::Coverage;

mod tests {
    use crate::tools::test_support::{assert_sent, call_tool, structured, tool, tools_for};
    use prowlarr_core::Method;
    use prowlarr_core::testing::InMemory;
    use serde_json::json;

    #[tokio::test]
    pub(super) async fn tag_tools_route_all_four_reads_and_return_typed_results() {
        let server = InMemory::new();
        for (route, response) in [
            (
                "/api/v1/tag",
                json!([
                    { "id": 1, "label": "movies" },
                    { "id": 2, "label": "private" }
                ]),
            ),
            ("/api/v1/tag/{id}", json!({ "id": 2, "label": "private" })),
            (
                "/api/v1/tag/detail",
                json!([{
                    "id": 1,
                    "label": "movies",
                    "notificationIds": [],
                    "indexerIds": [4, 9],
                    "indexerProxyIds": [],
                    "applicationIds": [2]
                }]),
            ),
            (
                "/api/v1/tag/detail/{id}",
                json!({
                    "id": 1,
                    "label": "movies",
                    "notificationIds": [3],
                    "indexerIds": [4, 9],
                    "indexerProxyIds": [5],
                    "applicationIds": [2]
                }),
            ),
        ] {
            server.respond_json(Method::GET, route, 200, &response);
        }
        let tools = tools_for(&server);

        let tags = structured(call_tool(&tools, "prowlarr_list_tags", json!({})).await);
        assert_eq!(tags["count"], 2);
        assert_eq!(tags["items"][1]["label"], "private");

        let tag = structured(call_tool(&tools, "prowlarr_get_tag", json!({ "id": 2 })).await);
        assert_eq!(tag, json!({ "id": 2, "label": "private" }));

        let details = structured(call_tool(&tools, "prowlarr_list_tag_details", json!({})).await);
        assert_eq!(details["count"], 1);
        assert_eq!(details["items"][0]["indexerIds"], json!([4, 9]));

        let detail =
            structured(call_tool(&tools, "prowlarr_get_tag_details", json!({ "id": 1 })).await);
        assert_eq!(detail["label"], "movies");
        assert_eq!(detail["notificationIds"], json!([3]));
        assert_eq!(detail["indexerProxyIds"], json!([5]));
        assert_sent(
            &server,
            &[
                ("GET", "/api/v1/tag"),
                ("GET", "/api/v1/tag/2"),
                ("GET", "/api/v1/tag/detail"),
                ("GET", "/api/v1/tag/detail/1"),
            ],
        );
    }

    #[tokio::test]
    async fn tag_get_tools_reject_non_positive_ids_without_a_request() {
        let server = InMemory::new();
        let tools = tools_for(&server);

        for name in ["prowlarr_get_tag", "prowlarr_get_tag_details"] {
            let result = call_tool(&tools, name, json!({ "id": 0 })).await;
            assert_eq!(result.is_error, Some(true), "{name}");
        }
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn tag_tool_annotations_match_the_approved_policy() {
        let tools = tools_for(&InMemory::new());

        for name in [
            "prowlarr_list_tags",
            "prowlarr_get_tag",
            "prowlarr_list_tag_details",
            "prowlarr_get_tag_details",
        ] {
            let tool = tool(&tools, name).unwrap_or_else(|| panic!("missing tool {name}"));
            let annotations = tool.annotations.as_ref().expect("annotations exist");
            assert_eq!(annotations.read_only_hint, Some(true), "{name}");
            assert_eq!(annotations.destructive_hint, Some(false), "{name}");
            assert_eq!(annotations.idempotent_hint, Some(true), "{name}");
            assert_eq!(annotations.open_world_hint, Some(false), "{name}");
        }
    }
}

/// The body test of each tool in this group.
pub(super) const COVERAGE: Coverage = &[
    (
        "prowlarr_list_tags",
        tests::tag_tools_route_all_four_reads_and_return_typed_results,
    ),
    (
        "prowlarr_get_tag",
        tests::tag_tools_route_all_four_reads_and_return_typed_results,
    ),
    (
        "prowlarr_list_tag_details",
        tests::tag_tools_route_all_four_reads_and_return_typed_results,
    ),
    (
        "prowlarr_get_tag_details",
        tests::tag_tools_route_all_four_reads_and_return_typed_results,
    ),
];
