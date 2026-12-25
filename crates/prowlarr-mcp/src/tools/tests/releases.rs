use super::coverage::Coverage;

mod tests {
    use crate::tools::test_support::{
        Mock, Reply, Upstream, assert_sent, call_tool, structured, tool, tools_for,
    };
    use prowlarr_catalog::mcp::McpOperation as _;
    use prowlarr_catalog::ops::releases;
    use prowlarr_core::Method;
    use prowlarr_core::SearchQuery;
    use prowlarr_core::models::{IndexerId, Offset, SearchLimit, SearchType};
    use serde_json::{Value, json};

    const SENTINEL_URL: &str =
        "https://indexer.invalid/download?apikey=sentinel-release-api-key&release=ubuntu";

    fn release(guid: &str) -> Value {
        json!({
            "guid": guid,
            "title": "Ubuntu 26.04 amd64",
            "indexerId": 7,
            "size": 1024,
            "protocol": "usenet",
            "downloadUrl": SENTINEL_URL
        })
    }

    /// Search arguments become an ordered query with the MCP default limit
    /// of 25, and each grab body becomes its params unchanged; the request
    /// those params send is the catalogue's contract.
    #[test]
    fn release_arguments_become_an_ordered_query_and_complete_bodies() {
        let search = json!({
            "query": "ubuntu",
            "type": "search",
            "indexer_ids": [8, 7],
            "categories": [5000, 2000],
            "offset": 3
        });
        let (query, ()) =
            releases::Search::params(serde_json::from_value(search).expect("arguments decode"))
                .expect("search params");
        let expected = SearchQuery::default()
            .limit(SearchLimit::new_const::<25>())
            .offset(Offset::new_const::<3>())
            .query("ubuntu")
            .search_type(SearchType::Search)
            .indexer(IndexerId::new(8).expect("positive"))
            .indexer(IndexerId::new(7).expect("positive"))
            .category(prowlarr_core::models::CategoryId::new(5000).expect("positive"))
            .category(prowlarr_core::models::CategoryId::new(2000).expect("positive"));
        assert_eq!(format!("{query:?}"), format!("{expected:?}"));

        let single = release("single-input");
        let (grab, ()) = releases::Grab::params(
            serde_json::from_value(json!({ "body": single })).expect("arguments decode"),
        )
        .expect("grab params");
        assert_eq!(serde_json::to_value(grab).expect("serializes"), single);

        let bulk = json!([release("bulk-second"), release("bulk-first")]);
        let (grabs, ()) = releases::GrabBulk::params(
            serde_json::from_value(json!({ "body": bulk })).expect("arguments decode"),
        )
        .expect("bulk grab params");
        assert_eq!(serde_json::to_value(grabs).expect("serializes"), bulk);
    }

    #[tokio::test]
    async fn a_bulk_grab_lists_the_releases_prowlarr_left_out() {
        let server = Upstream::new();
        Mock::given(Method::POST, "/api/v1/search/bulk")
            .respond_with(Reply::new(200).json([release("grabbed")]))
            .expect(1)
            .mount(&server);
        let left_out = release("left-out");

        let result = structured(
            call_tool(
                &tools_for(&server),
                "prowlarr_grab_releases",
                json!({ "body": [left_out, release("grabbed")] }),
            )
            .await,
        );

        assert_eq!(result["count"], 1);
        assert_eq!(result["items"], json!([release("grabbed")]));
        assert_eq!(
            result["failed"],
            json!([{
                "indexerId": left_out["indexerId"],
                "guid": "left-out",
                "title": left_out["title"],
            }])
        );
    }

    #[tokio::test]
    pub(super) async fn release_tools_route_and_return_working_download_links() {
        let server = Upstream::new();
        Mock::given(Method::GET, "/api/v1/search")
            .respond_with(Reply::new(200).json([release("search-result")]))
            .expect(1)
            .mount(&server);
        Mock::given(Method::POST, "/api/v1/search")
            .respond_with(Reply::new(200).json(release("single-result")))
            .expect(1)
            .mount(&server);
        Mock::given(Method::POST, "/api/v1/search/bulk")
            .respond_with(Reply::new(200).json([release("bulk-second"), release("bulk-first")]))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let searched = structured(
            call_tool(
                &tools,
                "prowlarr_search_releases",
                json!({
                    "query": "ubuntu",
                    "type": "search",
                    "indexer_ids": [8, 7],
                    "categories": [5000, 2000],
                    "offset": 3
                }),
            )
            .await,
        );
        assert_eq!(searched["count"], 1);
        assert_eq!(searched["items"][0]["guid"], "search-result");

        let grabbed = structured(
            call_tool(
                &tools,
                "prowlarr_grab_release",
                json!({ "body": release("single-input") }),
            )
            .await,
        );
        assert_eq!(grabbed["guid"], "single-result");

        let bulk = structured(
            call_tool(
                &tools,
                "prowlarr_grab_releases",
                json!({ "body": [release("bulk-second"), release("bulk-first")] }),
            )
            .await,
        );
        assert_eq!(bulk["count"], 2);
        assert_eq!(bulk["items"][0]["guid"], "bulk-second");
        assert_eq!(bulk["items"][1]["guid"], "bulk-first");

        for release in [&searched["items"][0], &grabbed, &bulk["items"][0]] {
            assert_eq!(release["downloadUrl"], SENTINEL_URL, "{release}");
        }
    }

    #[tokio::test]
    async fn release_search_rejects_invalid_limits_offsets_and_indexers_before_io() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for arguments in [
            json!({ "limit": -1 }),
            json!({ "limit": 101 }),
            json!({ "offset": -1 }),
            json!({ "indexer_ids": [0] }),
        ] {
            let result = call_tool(&tools, "prowlarr_search_releases", arguments).await;
            assert_eq!(result.is_error, Some(true));
        }

        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn release_tool_annotations_match_the_approved_policy() {
        let server = Upstream::new();
        let tools = tools_for(&server);
        let expected = [
            ("prowlarr_search_releases", true, Some(false), true, true),
            ("prowlarr_grab_release", false, Some(false), false, true),
            ("prowlarr_grab_releases", false, Some(false), false, true),
        ];

        for (name, read_only, destructive, idempotent, open_world) in expected {
            let tool = tool(&tools, name).unwrap_or_else(|| panic!("missing tool {name}"));
            assert!(
                tool.description
                    .as_ref()
                    .is_some_and(|description| !description.is_empty()),
                "{name}"
            );
            let annotations = tool.annotations.as_ref().expect("annotations exist");
            assert!(
                annotations
                    .title
                    .as_ref()
                    .is_some_and(|title| !title.is_empty()),
                "{name}"
            );
            assert_eq!(annotations.read_only_hint, Some(read_only), "{name}");
            assert_eq!(annotations.destructive_hint, destructive, "{name}");
            assert_eq!(annotations.idempotent_hint, Some(idempotent), "{name}");
            assert_eq!(annotations.open_world_hint, Some(open_world), "{name}");
        }
    }

    #[tokio::test]
    async fn unknown_search_type_is_rejected_before_any_request() {
        let server = Upstream::new();
        let tools = tools_for(&server);
        let result = call_tool(
            &tools,
            "prowlarr_search_releases",
            json!({"type": "unknown"}),
        )
        .await;
        assert_eq!(result.is_error, Some(true));
        let rendered = serde_json::to_string(&result).unwrap();
        assert!(
            rendered.contains("invalid_arguments: type: unknown variant; expected")
                && rendered.contains("`search`, `tvsearch`, `movie`, `music`, `book`"),
            "{rendered}"
        );
        assert_sent(&server, &[]);
    }
}

/// The body test of each tool in this group.
pub(super) const COVERAGE: Coverage = &[
    (
        "prowlarr_search_releases",
        tests::release_tools_route_and_return_working_download_links,
    ),
    (
        "prowlarr_grab_release",
        tests::release_tools_route_and_return_working_download_links,
    ),
    (
        "prowlarr_grab_releases",
        tests::release_tools_route_and_return_working_download_links,
    ),
];
