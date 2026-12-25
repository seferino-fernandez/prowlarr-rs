use super::coverage::Coverage;

mod tests {
    use crate::tools::test_support::{
        Mock, Reply, Upstream, assert_sent, call_tool, structured, tool, tools_for,
    };
    use prowlarr_core::Method;
    use serde_json::{Value, json};

    const HISTORY_TOOLS: [&str; 3] = [
        "prowlarr_list_history",
        "prowlarr_list_history_since",
        "prowlarr_list_indexer_history",
    ];

    fn mount_history(
        server: &Upstream,
        route: &'static str,
        query: &'static [(&'static str, &'static str)],
        response: Value,
    ) {
        Mock::given(Method::GET, route)
            .query(query)
            .respond_with(Reply::new(200).json(response))
            .expect(1)
            .mount(server);
    }

    fn record(id: i32, event_type: &str) -> Value {
        json!({
            "id": id,
            "indexerId": 7,
            "date": "2026-07-01T12:00:00Z",
            "downloadId": "abc123",
            "successful": true,
            "eventType": event_type,
            "data": { "source": "Prowlarr" }
        })
    }

    #[tokio::test]
    pub(super) async fn list_history_sends_every_filter_and_returns_the_typed_page() {
        let server = Upstream::new();
        mount_history(
            &server,
            "/api/v1/history",
            &[
                ("page", "2"),
                ("pageSize", "100"),
                ("sortDirection", "descending"),
                ("eventType", "1"),
                ("eventType", "5"),
                ("successful", "false"),
                ("downloadId", "abc123"),
                ("indexerIds", "7"),
                ("indexerIds", "8"),
            ],
            json!({
                "page": 2,
                "pageSize": 100,
                "sortKey": "date",
                "sortDirection": "descending",
                "totalRecords": 101,
                "records": [record(41, "releaseGrabbed")]
            }),
        );
        let tools = tools_for(&server);

        let page = structured(
            call_tool(
                &tools,
                "prowlarr_list_history",
                json!({
                    "page": 2,
                    "page_size": 100,
                    "sort_direction": "descending",
                    "event_types": ["releaseGrabbed", "indexerInfo"],
                    "successful": false,
                    "download_id": "abc123",
                    "indexer_ids": [7, 8]
                }),
            )
            .await,
        );

        assert_eq!(page["total_records"], 101);
        assert_eq!(page["items"][0]["id"], 41);
        assert_eq!(page["items"][0]["eventType"], "releaseGrabbed");
    }

    #[tokio::test]
    async fn list_history_sends_a_default_page_size_of_25() {
        let server = Upstream::new();
        mount_history(
            &server,
            "/api/v1/history",
            &[("pageSize", "25")],
            json!({ "page": 1, "pageSize": 25, "totalRecords": 0, "records": [] }),
        );
        let tools = tools_for(&server);

        let page = structured(call_tool(&tools, "prowlarr_list_history", json!({})).await);

        assert_eq!(page["page_size"], 25);
        assert_eq!(page["items"], json!([]));
    }

    #[tokio::test]
    pub(super) async fn list_history_since_sends_the_date_and_event_type_name() {
        let server = Upstream::new();
        mount_history(
            &server,
            "/api/v1/history/since",
            &[
                ("date", "2026-07-01T00:00:00+00:00"),
                ("eventType", "indexerRss"),
            ],
            json!([record(3, "indexerRss")]),
        );
        let tools = tools_for(&server);

        let records = structured(
            call_tool(
                &tools,
                "prowlarr_list_history_since",
                json!({ "date": "2026-07-01T00:00:00Z", "event_type": "indexerRss" }),
            )
            .await,
        );

        assert_eq!(records["count"], 1);
        assert_eq!(records["items"][0]["eventType"], "indexerRss");
        assert_eq!(records["page"], 1);
        assert_eq!(records["page_size"], 25);
        assert_eq!(records["total_records"], 1);
    }

    #[tokio::test]
    async fn list_history_since_returns_the_requested_page_oldest_first() {
        let server = Upstream::new();
        mount_history(
            &server,
            "/api/v1/history/since",
            &[("date", "2026-07-01T00:00:00+00:00")],
            (1..=7).map(|id| record(id, "indexerRss")).collect(),
        );
        let tools = tools_for(&server);

        let records = structured(
            call_tool(
                &tools,
                "prowlarr_list_history_since",
                json!({ "date": "2026-07-01T00:00:00Z", "page": 2, "page_size": 3 }),
            )
            .await,
        );

        let ids: Vec<_> = records["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(|item| item["id"].clone())
            .collect();
        assert_eq!(ids, [4, 5, 6]);
        assert_eq!(records["page"], 2);
        assert_eq!(records["page_size"], 3);
        assert_eq!(records["total_records"], 7);
    }

    #[tokio::test]
    pub(super) async fn list_indexer_history_sends_a_default_limit_of_25() {
        let server = Upstream::new();
        mount_history(
            &server,
            "/api/v1/history/indexer",
            &[("indexerId", "7"), ("limit", "25")],
            json!([record(5, "indexerQuery")]),
        );
        let tools = tools_for(&server);

        let records = structured(
            call_tool(
                &tools,
                "prowlarr_list_indexer_history",
                json!({ "indexer_id": 7 }),
            )
            .await,
        );

        assert_eq!(records["count"], 1);
        assert_eq!(records["items"][0]["indexerId"], 7);
    }

    #[tokio::test]
    async fn list_indexer_history_sends_the_event_type_name_and_the_maximum_limit() {
        let server = Upstream::new();
        mount_history(
            &server,
            "/api/v1/history/indexer",
            &[
                ("indexerId", "7"),
                ("eventType", "indexerAuth"),
                ("limit", "100"),
            ],
            json!([]),
        );
        let tools = tools_for(&server);

        let records = structured(
            call_tool(
                &tools,
                "prowlarr_list_indexer_history",
                json!({ "indexer_id": 7, "event_type": "indexerAuth", "limit": 100 }),
            )
            .await,
        );

        assert_eq!(records, json!({ "items": [], "count": 0 }));
    }

    #[tokio::test]
    async fn history_tools_reject_out_of_range_counts_and_invalid_filters_before_io() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for (name, arguments) in [
            ("prowlarr_list_history", json!({ "page_size": 0 })),
            ("prowlarr_list_history", json!({ "page_size": 101 })),
            ("prowlarr_list_history", json!({ "page": 0 })),
            ("prowlarr_list_history", json!({ "indexer_ids": [0] })),
            (
                "prowlarr_list_history",
                json!({ "event_types": ["ReleaseGrabbed"] }),
            ),
            (
                "prowlarr_list_history",
                json!({ "sort_direction": "SENTINEL" }),
            ),
            (
                "prowlarr_list_history_since",
                json!({ "date": "2026-07-01" }),
            ),
            (
                "prowlarr_list_history_since",
                json!({ "date": "2026-07-01T00:00:00Z", "event_type": "grabbed" }),
            ),
            (
                "prowlarr_list_history_since",
                json!({ "date": "2026-07-01T00:00:00Z", "page_size": 101 }),
            ),
            (
                "prowlarr_list_indexer_history",
                json!({ "indexer_id": 7, "limit": 0 }),
            ),
            (
                "prowlarr_list_indexer_history",
                json!({ "indexer_id": 7, "limit": 101 }),
            ),
            ("prowlarr_list_indexer_history", json!({ "indexer_id": 0 })),
            (
                "prowlarr_list_indexer_history",
                json!({ "indexer_id": 7, "event_type": "1" }),
            ),
        ] {
            let result = call_tool(&tools, name, arguments.clone()).await;
            assert_eq!(result.is_error, Some(true), "{name} {arguments}");
            assert!(!format!("{result:?}").contains("SENTINEL"), "{result:?}");
        }
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn history_tool_annotations_match_the_read_only_policy() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for name in HISTORY_TOOLS {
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
        "prowlarr_list_history",
        tests::list_history_sends_every_filter_and_returns_the_typed_page,
    ),
    (
        "prowlarr_list_history_since",
        tests::list_history_since_sends_the_date_and_event_type_name,
    ),
    (
        "prowlarr_list_indexer_history",
        tests::list_indexer_history_sends_a_default_limit_of_25,
    ),
];
