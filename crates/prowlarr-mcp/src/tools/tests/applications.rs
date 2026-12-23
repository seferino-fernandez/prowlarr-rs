use super::coverage::Coverage;

mod profile_tests {
    use crate::tools::test_support::{
        Mock, Reply, Upstream, all_tools, assert_sent, call_tool, structured, tools_for,
    };
    use prowlarr_catalog::mcp::McpOperation as _;
    use prowlarr_catalog::ops::app_profiles;
    use prowlarr_core::Method;
    use rmcp::ServerHandler as _;
    use serde_json::{Value, json};

    const PROFILE_TOOL_NAMES: [&str; 6] = [
        "prowlarr_create_app_profile",
        "prowlarr_delete_app_profile",
        "prowlarr_get_app_profile",
        "prowlarr_get_app_profile_schema",
        "prowlarr_list_app_profiles",
        "prowlarr_update_app_profile",
    ];

    fn profile(id: i32, name: &str) -> Value {
        json!({
            "id": id,
            "name": name,
            "enableRss": true,
            "enableAutomaticSearch": false,
            "enableInteractiveSearch": true,
            "minimumSeeders": 6
        })
    }

    #[tokio::test]
    pub(super) async fn list_get_and_schema_use_exact_routes_and_typed_result_shapes() {
        let server = Upstream::new();
        Mock::given(Method::GET, "/api/v1/appprofile")
            .respond_with(Reply::new(200).json([profile(7, "Standard"), profile(8, "Search")]))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/appprofile/7")
            .respond_with(Reply::new(200).json(profile(7, "Standard")))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/appprofile/schema")
            .respond_with(Reply::new(200).json(profile(0, "Default")))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let listed = structured(call_tool(&tools, "prowlarr_list_app_profiles", json!({})).await);
        assert_eq!(listed["count"], 2);
        assert_eq!(listed["items"][0], profile(7, "Standard"));

        let got = structured(call_tool(&tools, "prowlarr_get_app_profile", json!({"id": 7})).await);
        assert_eq!(got, profile(7, "Standard"));

        let schema =
            structured(call_tool(&tools, "prowlarr_get_app_profile_schema", json!({})).await);
        let mut expected = profile(0, "Default");
        expected.as_object_mut().expect("object").remove("id");
        assert_eq!(schema, expected);
        assert!(schema.get("id").is_none());
    }

    /// Create and update bodies become their params unchanged, and the update
    /// id is the argument's, independent of the body's; the request those
    /// params send is the catalogue's contract.
    #[test]
    fn create_and_update_arguments_become_complete_bodies_and_independent_ids() {
        let create_body = profile(41, "Create input");
        let (created, ()) = app_profiles::Create::params(
            serde_json::from_value(json!({"body": create_body})).expect("arguments decode"),
        )
        .expect("create params");
        assert_eq!(
            serde_json::to_value(created).expect("serializes"),
            create_body
        );

        let update_body = profile(41, "Update input");
        let ((id, updated), ()) = app_profiles::Update::params(
            serde_json::from_value(json!({"id": 17, "body": update_body}))
                .expect("arguments decode"),
        )
        .expect("update params");
        assert_eq!(id.get(), 17);
        assert_eq!(
            serde_json::to_value(updated).expect("serializes"),
            update_body
        );
    }

    #[tokio::test]
    pub(super) async fn create_and_update_route_and_return_the_saved_profiles() {
        let server = Upstream::new();
        let create_body = profile(41, "Create input");
        let update_body = profile(41, "Update input");
        Mock::given(Method::POST, "/api/v1/appprofile")
            .respond_with(Reply::new(201).json(profile(7, "Created")))
            .expect(1)
            .mount(&server);
        Mock::given(Method::PUT, "/api/v1/appprofile/17")
            .respond_with(Reply::new(200).json(profile(17, "Updated")))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let created = structured(
            call_tool(
                &tools,
                "prowlarr_create_app_profile",
                json!({"body": create_body}),
            )
            .await,
        );
        assert_eq!(created, profile(7, "Created"));

        let updated = structured(
            call_tool(
                &tools,
                "prowlarr_update_app_profile",
                json!({"id": 17, "body": update_body}),
            )
            .await,
        );
        assert_eq!(updated, profile(17, "Updated"));
    }

    #[tokio::test]
    pub(super) async fn delete_is_immediate_and_returns_a_receipt() {
        let server = Upstream::new();
        Mock::given(Method::DELETE, "/api/v1/appprofile/7")
            .respond_with(Reply::new(204))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let deleted =
            structured(call_tool(&tools, "prowlarr_delete_app_profile", json!({"id": 7})).await);
        assert_eq!(
            deleted,
            json!({"operation": "app_profiles_delete", "appProfileIds": [7], "count": 1, "queued": false})
        );
    }

    #[tokio::test]
    async fn typed_ids_and_complete_bodies_are_validated_before_io_without_leaks() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for (name, arguments) in [
            ("prowlarr_get_app_profile", json!({"id": 0})),
            (
                "prowlarr_update_app_profile",
                json!({"id": -1, "body": profile(41, "Input")}),
            ),
            ("prowlarr_delete_app_profile", json!({"id": 0})),
        ] {
            let result = call_tool(&tools, name, arguments).await;
            assert_eq!(result.is_error, Some(true), "{name}");
        }

        let sentinel = "sentinel-app-profile-secret";
        for name in ["prowlarr_create_app_profile", "prowlarr_update_app_profile"] {
            let arguments = if name == "prowlarr_update_app_profile" {
                json!({"id": 7, "body": {"id": sentinel}})
            } else {
                json!({"body": {"id": sentinel}})
            };
            let result = call_tool(&tools, name, arguments).await;
            assert_eq!(result.is_error, Some(true), "{name}");
            assert!(!format!("{result:?}").contains(sentinel));
        }

        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn six_tools_have_exact_names_annotations_closed_schemas_and_no_extra_controls() {
        let server = Upstream::new();
        let tools = tools_for(&server);
        let actual = all_tools(&tools)
            .iter()
            .cloned()
            .filter_map(|tool| {
                let name = tool.name.to_string();
                PROFILE_TOOL_NAMES.contains(&name.as_str()).then_some(name)
            })
            .collect::<Vec<_>>();
        assert_eq!(actual, PROFILE_TOOL_NAMES);

        for name in PROFILE_TOOL_NAMES {
            let tool = tools
                .get_tool(name)
                .unwrap_or_else(|| panic!("missing tool {name}"));
            let annotations = tool.annotations.as_ref().expect("annotations exist");
            let (read_only, destructive, idempotent) = match name {
                "prowlarr_create_app_profile" => (false, Some(false), false),
                "prowlarr_update_app_profile" => (false, Some(false), true),
                "prowlarr_delete_app_profile" => (false, Some(true), true),
                _ => (true, Some(false), true),
            };
            assert_eq!(annotations.read_only_hint, Some(read_only), "{name}");
            assert_eq!(annotations.destructive_hint, destructive, "{name}");
            assert_eq!(annotations.idempotent_hint, Some(idempotent), "{name}");
            assert_eq!(annotations.open_world_hint, Some(false), "{name}");
            assert_eq!(tool.input_schema["additionalProperties"], false, "{name}");

            let input = Value::Object((*tool.input_schema).clone()).to_string();
            assert!(!input.contains("force"), "{name}: {input}");
            assert!(!input.contains("confirm"), "{name}: {input}");

            let output = tool
                .output_schema
                .as_ref()
                .unwrap_or_else(|| panic!("{name} advertises typed output"));
            crate::tools::schema::test_support::assert_every_object_is_closed(
                &Value::Object((**output).clone()),
                name,
                "output",
            );
        }
    }
}

mod sync_check_tests {
    use std::time::Duration;

    use crate::tools::test_support::{
        Mock, Reply, Upstream, assert_sent, call_tool, method_named, structured, tools_for,
    };
    use crate::tools::tests::provider_fixtures;
    use prowlarr_catalog::mcp::McpOperation as _;
    use prowlarr_catalog::ops::applications::SyncCheck;
    use prowlarr_core::ApplicationSyncCheckOptions;
    use prowlarr_core::Method;
    use prowlarr_core::client::ApplicationSyncRequest;
    use rmcp::ServerHandler as _;
    use rmcp::model::CallToolResult;
    use serde_json::{Value, json};

    const SENTINEL: &str = "sentinel-application-secret";
    const TOOL: &str = "prowlarr_check_application_sync";

    /// No `sync` checks without syncing; `sync` requests one, with
    /// `force_sync` as its argument and a 60-second default timeout. The
    /// command those options queue is the catalogue's contract.
    #[test]
    fn sync_check_arguments_become_the_requested_sync() {
        let sync = |force_sync, seconds| {
            Some(ApplicationSyncRequest {
                force_sync,
                wait: prowlarr_core::CommandWaitOptions::new(
                    Duration::from_secs(1),
                    Duration::from_secs(seconds),
                )
                .unwrap(),
            })
        };
        for (arguments, expected) in [
            (json!({}), None),
            (
                json!({"sync": true, "force_sync": true, "timeout_secs": 5}),
                sync(true, 5),
            ),
            (json!({"sync": true, "timeout_secs": 1}), sync(false, 1)),
            (json!({"sync": true}), sync(false, 60)),
        ] {
            let (options, ()) =
                SyncCheck::params(serde_json::from_value(arguments.clone()).expect("decodes"))
                    .expect("sync-check params");
            assert_eq!(
                options,
                ApplicationSyncCheckOptions { sync: expected },
                "{arguments}"
            );
        }
    }

    /// The shared application fixture at `sync_level` with `tags`.
    fn application(id: i32, name: &str, sync_level: &str, tags: &[i32]) -> Value {
        let mut application = provider_fixtures::application(id, name, "Sonarr", "Sonarr");
        application["syncLevel"] = json!(sync_level);
        application["tags"] = json!(tags);
        application["enable"] = json!(sync_level != "disabled");
        application
    }

    fn indexer(id: i32, name: &str, enable: bool, tags: &[i32]) -> Value {
        json!({
            "id": id,
            "name": name,
            "implementation": "Newznab",
            "implementationName": "Newznab",
            "configContract": "NewznabSettings",
            "fields": [{"name": "apiKey", "value": SENTINEL, "privacy": "apiKey"}],
            "tags": tags,
            "enable": enable,
            "protocol": "usenet",
            "privacy": "private",
            "priority": 25,
            "appProfileId": 1,
            "added": "2026-07-15T12:20:30Z"
        })
    }

    fn command_record(status: &str) -> Value {
        json!({
            "id": 42,
            "name": "ApplicationIndexerSync",
            "commandName": "Application Indexer Sync",
            "message": format!("synced via https://radarr.invalid/api?apikey={SENTINEL}"),
            "status": status,
            "queued": "2026-10-21T18:00:00Z",
            "trigger": "manual"
        })
    }

    /// Mounts the shared configuration with one valid and one invalid test.
    fn mount_configuration(server: &Upstream) {
        mount_configuration_with(
            server,
            Reply::new(400).json(json!([
                {"id": 1, "isValid": true, "validationFailures": []},
                {
                    "id": 2,
                    "isValid": false,
                    "validationFailures": [
                        {"propertyName": "ApiKey", "errorMessage": format!("rejected {SENTINEL}")},
                        {
                            "propertyName": "BaseUrl",
                            "errorMessage": format!(
                                "request to https://radarr.invalid/api?apikey={SENTINEL} failed"
                            )
                        }
                    ]
                }
            ])),
        );
    }

    /// Mounts three applications, three indexers, one tag, and `test_all`.
    fn mount_configuration_with(server: &Upstream, test_all: Reply) {
        Mock::given(Method::GET, "/api/v1/applications")
            .respond_with(Reply::new(200).json(json!([
                application(1, "Sonarr", "fullSync", &[]),
                application(2, "Radarr", "addOnly", &[7]),
                application(3, "Lidarr", "disabled", &[]),
            ])))
            .expect(1)
            .mount(server);
        Mock::given(Method::GET, "/api/v1/indexer")
            .respond_with(Reply::new(200).json(json!([
                indexer(10, "Movies Tracker", true, &[7]),
                indexer(11, "General Usenet", true, &[]),
                indexer(12, "Retired Tracker", false, &[7]),
            ])))
            .expect(1)
            .mount(server);
        Mock::given(Method::GET, "/api/v1/tag/detail")
            .respond_with(Reply::new(200).json(json!([{
                "id": 7,
                "label": "movies",
                "notificationIds": [],
                "indexerIds": [10, 12],
                "indexerProxyIds": [],
                "applicationIds": [2]
            }])))
            .expect(1)
            .mount(server);
        Mock::given(Method::POST, "/api/v1/applications/testall")
            .respond_with(test_all)
            .expect(1)
            .mount(server);
    }

    fn error_text(result: &CallToolResult) -> &str {
        assert_eq!(result.is_error, Some(true), "{result:?}");
        result
            .content
            .first()
            .and_then(|content| content.as_text())
            .map_or_default(|text| text.text.as_str())
    }

    #[tokio::test]
    async fn check_without_sync_reports_tag_eligibility_and_redacted_tests_without_a_command() {
        let server = Upstream::new();
        mount_configuration(&server);
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("queued")))
            .expect(0)
            .mount(&server);
        let tools = tools_for(&server);

        let report = structured(call_tool(&tools, TOOL, json!({})).await);

        assert_eq!(
            report["applications"][0]["eligibleIndexers"],
            json!([
                {"id": 10, "name": "Movies Tracker"},
                {"id": 11, "name": "General Usenet"}
            ])
        );
        assert_eq!(
            report["applications"][1]["eligibleIndexers"],
            json!([{"id": 10, "name": "Movies Tracker"}])
        );
        assert_eq!(report["applications"][2]["eligibleIndexers"], json!([]));
        assert_eq!(
            report["applications"][1]["tags"],
            json!([{"id": 7, "label": "movies"}])
        );
        assert_eq!(report["applications"][2]["test"], Value::Null);
        assert_eq!(report["unsyncedIndexers"], json!([]));
        assert_eq!(report["sync"], Value::Null);
        assert_eq!(
            report["applications"][1]["test"],
            json!({
                "isValid": false,
                "validationFailures": [
                    {
                        "propertyName": "ApiKey",
                        "errorMessage": "********"
                    },
                    {
                        "propertyName": "BaseUrl",
                        "errorMessage": "request to https://radarr.invalid/api?apikey=******** failed"
                    }
                ]
            })
        );
        assert!(!report.to_string().contains(SENTINEL));
    }

    #[tokio::test]
    pub(super) async fn check_with_sync_queues_one_sync_and_returns_the_redacted_final_command() {
        let server = Upstream::new();
        mount_configuration(&server);
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("queued")))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/command/42")
            .respond_with(Reply::new(200).json(command_record("completed")))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let report = structured(
            call_tool(
                &tools,
                TOOL,
                json!({"sync": true, "force_sync": true, "timeout_secs": 5}),
            )
            .await,
        );

        assert_eq!(report["sync"]["id"], 42);
        assert_eq!(report["sync"]["status"], "completed");
        assert_eq!(
            report["sync"]["message"],
            "synced via https://radarr.invalid/api?apikey=********"
        );
        assert!(!report.to_string().contains(SENTINEL));
    }

    #[tokio::test]
    async fn a_failed_sync_poll_names_the_queued_command_id() {
        let server = Upstream::new();
        mount_configuration(&server);
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("queued")))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/command/42")
            .respond_with(Reply::new(500).text("test-key leaked"))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let result = call_tool(&tools, TOOL, json!({"sync": true})).await;

        assert_eq!(
            error_text(&result),
            "Prowlarr API request failed with status 500; command 42 is already queued; \
             check with prowlarr_get_command"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_sync_still_running_at_timeout_secs_returns_its_last_status() {
        let server = Upstream::new();
        mount_configuration_with(
            &server,
            Reply::new(200).json(json!([
                {"id": 1, "isValid": true, "validationFailures": []},
                {"id": 2, "isValid": true, "validationFailures": []}
            ])),
        );
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("queued")))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/command/42")
            .respond_with(Reply::new(200).json(command_record("started")))
            .expect(1..=2)
            .mount(&server);
        let tools = tools_for(&server);

        let report =
            structured(call_tool(&tools, TOOL, json!({"sync": true, "timeout_secs": 1})).await);

        assert_eq!(report["sync"]["id"], 42);
        assert_eq!(report["sync"]["status"], "started");
        server.verify();
    }

    #[tokio::test]
    async fn a_failed_application_list_with_sync_has_no_queued_wording_and_queues_no_sync() {
        let server = Upstream::new();
        Mock::given(Method::GET, "/api/v1/applications")
            .respond_with(Reply::new(500).text("database is locked"))
            .expect(1)
            .mount(&server);
        for (method_name, route) in [
            ("GET", "/api/v1/indexer"),
            ("GET", "/api/v1/tag/detail"),
            ("POST", "/api/v1/applications/testall"),
        ] {
            Mock::given(method_named(method_name), route)
                .respond_with(Reply::new(200).json(json!([])))
                .mount(&server);
        }
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("queued")))
            .expect(0)
            .mount(&server);
        let tools = tools_for(&server);

        let result = call_tool(&tools, TOOL, json!({"sync": true})).await;

        let text = error_text(&result);
        assert_eq!(text, "Prowlarr API request failed with status 500");
        assert!(!text.contains("queued"), "{text}");
    }

    #[tokio::test]
    async fn sync_options_without_sync_and_out_of_range_timeouts_are_rejected_before_any_request() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for (arguments, reason) in [
            (json!({"force_sync": true}), "force_sync requires sync"),
            (json!({"timeout_secs": 5}), "timeout_secs requires sync"),
            (
                json!({"sync": true, "timeout_secs": 0}),
                "timeout_secs must be from 1 to 120",
            ),
            (
                json!({"sync": true, "timeout_secs": 121}),
                "timeout_secs must be from 1 to 120",
            ),
            (json!({"sync": "yes"}), "invalid type"),
            (json!({"wait_seconds": 5}), "unknown argument"),
        ] {
            let result = call_tool(&tools, TOOL, arguments.clone()).await;
            let text = error_text(&result);
            assert!(
                text.starts_with("invalid_arguments:") && text.contains(reason),
                "{arguments}: {text}"
            );
        }
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn tool_has_test_all_annotations_and_closed_typed_schemas() {
        let server = Upstream::new();
        let tools = tools_for(&server);
        let tool = tools.get_tool(TOOL).expect("tool is advertised");
        let test_all = tools
            .get_tool("prowlarr_test_all_providers")
            .expect("test-all is advertised");

        let annotations = tool.annotations.as_ref().expect("annotations exist");
        let test_all = test_all.annotations.as_ref().expect("annotations exist");
        assert_eq!(annotations.read_only_hint, Some(false));
        assert_eq!(annotations.destructive_hint, Some(false));
        assert_eq!(annotations.idempotent_hint, Some(false));
        assert_eq!(annotations.open_world_hint, Some(true));
        assert_eq!(annotations.read_only_hint, test_all.read_only_hint);
        assert_eq!(annotations.destructive_hint, test_all.destructive_hint);
        assert_eq!(annotations.idempotent_hint, test_all.idempotent_hint);
        assert_eq!(annotations.open_world_hint, test_all.open_world_hint);

        let input = Value::Object((*tool.input_schema).clone());
        assert_eq!(input["additionalProperties"], false);
        assert_eq!(input["properties"]["timeout_secs"]["maximum"], 120);
        crate::tools::schema::test_support::assert_every_object_is_closed(&input, TOOL, "input");
        let output = tool.output_schema.as_ref().expect("typed output");
        let output = Value::Object((**output).clone());
        for property in ["applications", "unsyncedIndexers", "sync"] {
            assert!(
                output["properties"].get(property).is_some(),
                "output omits {property}: {output}"
            );
        }
        crate::tools::schema::test_support::assert_every_object_is_closed(&output, TOOL, "output");
    }
}

/// The body test of each tool in this group.
pub(super) const COVERAGE: Coverage = &[
    (
        "prowlarr_list_app_profiles",
        profile_tests::list_get_and_schema_use_exact_routes_and_typed_result_shapes,
    ),
    (
        "prowlarr_get_app_profile",
        profile_tests::list_get_and_schema_use_exact_routes_and_typed_result_shapes,
    ),
    (
        "prowlarr_get_app_profile_schema",
        profile_tests::list_get_and_schema_use_exact_routes_and_typed_result_shapes,
    ),
    (
        "prowlarr_create_app_profile",
        profile_tests::create_and_update_route_and_return_the_saved_profiles,
    ),
    (
        "prowlarr_update_app_profile",
        profile_tests::create_and_update_route_and_return_the_saved_profiles,
    ),
    (
        "prowlarr_delete_app_profile",
        profile_tests::delete_is_immediate_and_returns_a_receipt,
    ),
    (
        "prowlarr_check_application_sync",
        sync_check_tests::check_with_sync_queues_one_sync_and_returns_the_redacted_final_command,
    ),
];
