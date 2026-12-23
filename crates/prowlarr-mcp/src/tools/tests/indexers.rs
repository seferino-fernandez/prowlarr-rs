use super::coverage::Coverage;

mod read_tests {
    use crate::tools::test_support::{
        Mock, Reply, Upstream, assert_sent, call_tool, structured, tools_for,
    };
    use prowlarr_catalog::mcp::McpOperation as _;
    use prowlarr_catalog::ops::indexers;
    use prowlarr_core::IndexerStatisticsQuery;
    use prowlarr_core::Method;
    use prowlarr_core::models::{DownloadProtocol, IndexerId, TagId};
    use serde_json::json;

    const SENTINEL: &str = "sentinel-indexer-secret";

    #[tokio::test]
    async fn indexer_summary_omits_a_null_name() {
        let server = Upstream::new();
        Mock::given(Method::GET, "/api/v1/indexer")
            .respond_with(Reply::new(200).json(json!([{ "id": 7, "name": null }])))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let compact = structured(
            call_tool(
                &tools,
                "prowlarr_list_providers",
                json!({ "kind": "indexer", "verbose": false }),
            )
            .await,
        );

        assert_eq!(compact["items"][0], json!({ "id": 7 }));
    }

    /// The stats filters become the statistics query in argument order; the
    /// query string that order produces is the catalogue's contract.
    #[test]
    fn stats_arguments_become_an_ordered_statistics_query() {
        let (query, ()) = indexers::Stats::params(
            serde_json::from_value(json!({
                "start": "2026-07-01T00:00:00Z",
                "end": "2026-07-17T12:30:00Z",
                "indexers": [8, 7],
                "protocols": ["torrent", "usenet"],
                "tags": [5, 3]
            }))
            .expect("arguments decode"),
        )
        .expect("stats params");
        let expected = IndexerStatisticsQuery::default()
            .start_date("2026-07-01T00:00:00Z".parse().expect("timestamp"))
            .end_date("2026-07-17T12:30:00Z".parse().expect("timestamp"))
            .indexer(IndexerId::new(8).expect("positive"))
            .indexer(IndexerId::new(7).expect("positive"))
            .protocol(DownloadProtocol::Torrent)
            .protocol(DownloadProtocol::Usenet)
            .tag(TagId::new(5).expect("positive"))
            .tag(TagId::new(3).expect("positive"));
        assert_eq!(format!("{query:?}"), format!("{expected:?}"));
    }

    #[tokio::test]
    pub(super) async fn status_stats_and_categories_route_and_shape_their_results() {
        let server = Upstream::new();
        Mock::given(Method::GET, "/api/v1/indexerstatus")
            .respond_with(Reply::new(200).json(json!([{
                "indexerId": 7,
                "disabledTill": "2026-07-18T00:00:00Z"
            }])))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/indexerstats")
            .respond_with(Reply::new(200).json(json!({
                "id": 9,
                "indexers": [{"indexerId": 7, "numberOfQueries": 12}],
                "hosts": [{
                    "host": format!("https://indexer.invalid/api?apikey={SENTINEL}"),
                    "numberOfQueries": 12
                }]
            })))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/indexer/categories")
            .respond_with(Reply::new(200).json(json!([{
                "id": 2000,
                "name": "Movies",
                "subCategories": [{"id": 2010, "name": "Movies/Foreign"}]
            }])))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let statuses =
            structured(call_tool(&tools, "prowlarr_list_indexer_statuses", json!({})).await);
        assert_eq!(statuses["count"], 1);
        assert_eq!(statuses["items"][0]["indexerId"], 7);

        let stats = structured(
            call_tool(
                &tools,
                "prowlarr_get_indexer_stats",
                json!({
                    "start": "2026-07-01T00:00:00Z",
                    "end": "2026-07-17T12:30:00Z",
                    "indexers": [8, 7],
                    "protocols": ["torrent", "usenet"],
                    "tags": [5, 3]
                }),
            )
            .await,
        );
        assert_eq!(stats["id"], 9);
        assert_eq!(
            stats["hosts"][0]["host"],
            "https://indexer.invalid/api?apikey=********"
        );
        assert!(!stats.to_string().contains(SENTINEL));

        let categories =
            structured(call_tool(&tools, "prowlarr_list_indexer_categories", json!({})).await);
        assert_eq!(categories["count"], 1);
        assert_eq!(categories["items"][0]["subCategories"][0]["id"], 2010);
    }

    #[tokio::test]
    async fn stats_rejects_nonpositive_ids_and_reversed_dates_before_io() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for arguments in [
            json!({ "indexers": [0] }),
            json!({ "tags": [-1] }),
            json!({
                "start": "2026-07-18T00:00:00Z",
                "end": "2026-07-17T00:00:00Z"
            }),
        ] {
            let result = call_tool(&tools, "prowlarr_get_indexer_stats", arguments).await;
            assert_eq!(result.is_error, Some(true));
        }

        assert_sent(&server, &[]);
    }
}

mod write_tests {
    use crate::tools::test_support::{Mock, Reply, Upstream, call_tool, structured, tools_for};
    use prowlarr_catalog::mcp::McpOperation as _;
    use prowlarr_catalog::ops::providers::UpdateProvider;
    use prowlarr_core::Method;
    use serde_json::json;

    const SENTINEL: &str = "sentinel-indexer-secret";

    #[tokio::test]
    async fn update_keeps_unknown_fields_in_its_params_and_masks_an_unknown_api_key() {
        let server = Upstream::new();
        let body = json!({
            "id": 17,
            "name": "Updated",
            "implementation": "Cardigann",
            "futureIndexerSetting": {"mode": "strict"},
            "apiKey": SENTINEL
        });
        let ((id, resource, _force), ()) = UpdateProvider::params(
            serde_json::from_value(json!({"kind": "indexer", "id": 17, "body": body}))
                .expect("arguments decode"),
        )
        .expect("update params");
        assert_eq!(id.get(), 17);
        assert_eq!(
            serde_json::to_value(resource).expect("serializes"),
            body,
            "the complete body, unknown fields included, becomes the params"
        );
        Mock::given(Method::PUT, "/api/v1/indexer/17")
            .respond_with(Reply::new(202).json(body.clone()))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let updated = structured(
            call_tool(
                &tools,
                "prowlarr_update_provider",
                json!({"kind": "indexer", "id": 17, "body": body}),
            )
            .await,
        );

        assert_eq!(updated["futureIndexerSetting"], json!({"mode": "strict"}));
        assert_eq!(updated["apiKey"], "********");
        assert!(!updated.to_string().contains(SENTINEL));
    }
}

mod triage_tests {
    use crate::tools::schema::test_support::assert_every_object_is_closed;
    use crate::tools::test_support::{Mock, Reply, Upstream, assert_sent, call_tool, tools_for};
    use prowlarr_core::Method;
    use rmcp::ServerHandler as _;
    use serde_json::{Value, json};

    const SENTINEL: &str = "sentinel-triage-secret";

    fn mount_fixture(server: &Upstream) {
        mount_indexers_and_health(server);
        mount_statistics_and_history(server);
    }

    fn mount_indexers_and_health(server: &Upstream) {
        Mock::given(Method::GET, "/api/v1/indexer")
            .respond_with(Reply::new(200).json(json!([
                {
                    "id": 8,
                    "name": "Bravo",
                    "implementation": "Newznab",
                    "enable": false,
                    "protocol": "usenet",
                    "priority": 25,
                    "fields": [{ "name": "apiKey", "privacy": "apiKey", "value": SENTINEL }]
                },
                {
                    "id": 7,
                    "name": "Alpha",
                    "implementation": "Newznab",
                    "enable": true,
                    "protocol": "usenet",
                    "priority": 25,
                    "fields": [{ "name": "apiKey", "privacy": "apiKey", "value": SENTINEL }]
                }
            ])))
            .expect(1)
            .mount(server);
        Mock::given(Method::GET, "/api/v1/indexerstatus")
            .respond_with(Reply::new(200).json(json!([])))
            .expect(1)
            .mount(server);
        Mock::given(Method::GET, "/api/v1/health").respond_with(Reply::new(200).json(json!([
                {
                    "source": "IndexerLongTermStatusCheck",
                    "type": "error",
                    "message": "Indexers unavailable due to failures for more than 6 hours: Bravo",
                    "wikiUrl": "https://wiki.servarr.com/prowlarr/system#indexers-are-unavailable-due-to-failures"
                },
                {
                    "source": "UpdateCheck",
                    "type": "error",
                    "message": "Cannot install update",
                    "wikiUrl": "https://wiki.servarr.com/prowlarr/system#cannot-install-update"
                }
            ]))).expect(1).mount(server);
    }

    fn mount_statistics_and_history(server: &Upstream) {
        Mock::given(Method::GET, "/api/v1/indexerstats")
            .query(&[
                ("startDate", "2026-07-16T12:00:00+00:00"),
                ("endDate", "2026-07-17T12:00:00+00:00"),
            ])
            .respond_with(Reply::new(200).json(json!({
                "id": 0,
                "indexers": [{
                    "indexerId": 7,
                    "indexerName": "Alpha",
                    "averageResponseTime": 300,
                    "numberOfQueries": 4,
                    "numberOfGrabs": 1,
                    "numberOfFailedQueries": 0,
                    "numberOfFailedGrabs": 0
                }],
                "userAgents": [],
                "hosts": []
            })))
            .expect(1)
            .mount(server);
        Mock::given(Method::GET, "/api/v1/history/indexer")
            .query(&[("indexerId", "8"), ("limit", "3")])
            .respond_with(Reply::new(200).json(json!([{
                "id": 80,
                "indexerId": 8,
                "date": "2026-07-17T11:00:00Z",
                "successful": false,
                "eventType": "indexerQuery",
                "data": { "url": format!("https://indexer.invalid/api?apikey={SENTINEL}") }
            }])))
            .expect(1)
            .mount(server);
        Mock::given(Method::POST, "/api/v1/indexer/testall")
            .respond_with(Reply::new(200).json(json!([])))
            .expect(0)
            .mount(server);
    }

    #[tokio::test]
    pub(super) async fn triage_routes_to_one_typed_redacted_verdict_per_indexer_without_testing() {
        let server = Upstream::new();
        mount_fixture(&server);
        let tools = tools_for(&server);

        let result = call_tool(
            &tools,
            "prowlarr_triage_indexers",
            json!({
                "start": "2026-07-16T12:00:00Z",
                "end": "2026-07-17T12:00:00Z",
                "history_limit": 3
            }),
        )
        .await;

        assert_ne!(result.is_error, Some(true), "{result:?}");
        let report = result
            .structured_content
            .expect("typed tools return structured content");
        assert_eq!(report["windowStart"], "2026-07-16T12:00:00Z");
        assert_eq!(report["windowEnd"], "2026-07-17T12:00:00Z");
        assert_eq!(report["indexers"][0]["name"], "Alpha");
        assert_eq!(report["indexers"][0]["verdict"], "healthy");
        assert_eq!(report["indexers"][0]["queries"], 4);
        assert_eq!(report["indexers"][0]["recentHistory"], json!([]));
        assert_eq!(report["indexers"][1]["name"], "Bravo");
        assert_eq!(report["indexers"][1]["verdict"], "disabled");
        assert_eq!(
            report["indexers"][1]["reasons"],
            json!(["indexer is not enabled"])
        );
        assert_eq!(
            report["indexers"][1]["recentHistory"][0]["data"]["url"],
            "https://indexer.invalid/api?apikey=********"
        );
        assert_eq!(
            report["healthChecks"],
            json!([{
                "source": "IndexerLongTermStatusCheck",
                "type": "error",
                "message": "Indexers unavailable due to failures for more than 6 hours: Bravo",
                "wikiUrl": "https://wiki.servarr.com/prowlarr/system#indexers-are-unavailable-due-to-failures"
            }])
        );
        assert!(!report.to_string().contains(SENTINEL));
    }

    #[tokio::test]
    async fn triage_rejects_out_of_range_history_limits_and_reversed_windows_before_io() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for (arguments, expected) in [
            (
                json!({ "history_limit": 0 }),
                "invalid input for history_limit: must be an integer from 1 through 50",
            ),
            (
                json!({ "history_limit": 51 }),
                "invalid input for history_limit: must be an integer from 1 through 50",
            ),
            (
                json!({
                    "start": "2026-07-18T00:00:00Z",
                    "end": "2026-07-17T00:00:00Z"
                }),
                "start_date",
            ),
        ] {
            let result = call_tool(&tools, "prowlarr_triage_indexers", arguments.clone()).await;
            assert_eq!(result.is_error, Some(true), "{arguments}");
            let text = result
                .content
                .first()
                .and_then(|content| content.as_text())
                .map_or_default(|text| text.text.as_str());
            assert!(text.contains(expected), "{arguments}: {text}");
        }

        assert_sent(&server, &[]);
    }

    #[test]
    fn triage_is_read_only_idempotent_closed_world_with_a_closed_typed_output_schema() {
        let tools = tools_for(&Upstream::new());
        let tool = tools
            .get_tool("prowlarr_triage_indexers")
            .expect("triage tool is advertised");

        let annotations = tool.annotations.as_ref().expect("annotations exist");
        assert_eq!(annotations.read_only_hint, Some(true));
        assert_eq!(annotations.destructive_hint, Some(false));
        assert_eq!(annotations.idempotent_hint, Some(true));
        assert_eq!(annotations.open_world_hint, Some(false));
        assert_eq!(tool.input_schema["additionalProperties"], false);
        let history_limit = &tool.input_schema["properties"]["history_limit"];
        assert_eq!(history_limit["minimum"], 1, "{history_limit}");
        assert_eq!(history_limit["maximum"], 50, "{history_limit}");

        let output = Value::Object(
            (**tool
                .output_schema
                .as_ref()
                .expect("triage advertises typed output"))
            .clone(),
        );
        assert_every_object_is_closed(&output, "prowlarr_triage_indexers", "output");
        for property in [
            "evaluatedAt",
            "windowStart",
            "windowEnd",
            "indexers",
            "healthChecks",
        ] {
            assert!(
                output["properties"].get(property).is_some(),
                "output schema names {property}: {output}"
            );
        }
    }
}

/// The body test of each tool in this group.
pub(super) const COVERAGE: Coverage = &[
    (
        "prowlarr_list_indexer_statuses",
        read_tests::status_stats_and_categories_route_and_shape_their_results,
    ),
    (
        "prowlarr_get_indexer_stats",
        read_tests::status_stats_and_categories_route_and_shape_their_results,
    ),
    (
        "prowlarr_list_indexer_categories",
        read_tests::status_stats_and_categories_route_and_shape_their_results,
    ),
    (
        "prowlarr_triage_indexers",
        triage_tests::triage_routes_to_one_typed_redacted_verdict_per_indexer_without_testing,
    ),
];
