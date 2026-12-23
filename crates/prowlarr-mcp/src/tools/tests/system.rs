use super::coverage::Coverage;

mod tests {
    use crate::tools::test_support::{
        Mock, Reply, Upstream, assert_sent, call_tool, method_named, structured, tool, tools_for,
    };
    use prowlarr_core::Method;
    use prowlarr_core::redact::MASKED_VALUE;
    use serde_json::json;

    #[tokio::test]
    pub(super) async fn system_tools_route_all_four_operations_and_return_typed_results() {
        let server = Upstream::new();
        for (verb, route, response) in [
            (
                "GET",
                "/api/v1/system/status",
                json!({
                    "appName": "Prowlarr",
                    "instanceName": "Prowlarr Test",
                    "version": "2.0.0",
                    "packageAuthor": "Servarr"
                }),
            ),
            (
                "GET",
                "/api/v1/health",
                json!([{
                    "id": 7,
                    "source": "IndexerStatusCheck",
                    "type": "warning",
                    "message": "One indexer is unavailable",
                    "wikiUrl": "https://wiki.servarr.com/prowlarr/system"
                }]),
            ),
            (
                "POST",
                "/api/v1/system/restart",
                json!({ "restarting": true }),
            ),
            (
                "POST",
                "/api/v1/system/shutdown",
                json!({ "shuttingDown": true }),
            ),
        ] {
            Mock::given(method_named(verb), route)
                .respond_with(Reply::new(200).json(response))
                .expect(1)
                .mount(&server);
        }
        let tools = tools_for(&server);

        let status = structured(call_tool(&tools, "prowlarr_get_system_status", json!({})).await);
        assert_eq!(status["instanceName"], "Prowlarr Test");
        assert_eq!(status["packageAuthor"], "Servarr");

        let health = structured(call_tool(&tools, "prowlarr_list_health_checks", json!({})).await);
        assert_eq!(health["count"], 1);
        assert_eq!(health["items"][0]["source"], "IndexerStatusCheck");

        assert_eq!(
            structured(call_tool(&tools, "prowlarr_restart_system", json!({})).await),
            json!({ "operation": "system_restart", "systemIds": [], "count": 0, "queued": false })
        );
        assert_eq!(
            structured(call_tool(&tools, "prowlarr_shutdown_system", json!({})).await),
            json!({ "operation": "system_shutdown", "systemIds": [], "count": 0, "queued": false })
        );
    }

    #[tokio::test]
    pub(super) async fn system_read_tools_route_tasks_updates_ping_and_backups_and_return_typed_results()
     {
        let server = Upstream::new();
        let task = json!({
            "id": 3,
            "name": "Check Health",
            "taskName": "CheckHealth",
            "interval": 360,
            "lastExecution": "2026-10-21T06:00:00Z",
            "lastStartTime": "2026-10-21T05:59:58Z",
            "nextExecution": "2026-10-21T12:00:00Z",
            "lastDuration": "00:00:01.5000000"
        });
        for (route, response) in [
            ("/api/v1/system/task", json!([task.clone()])),
            ("/api/v1/system/task/3", task),
            (
                "/api/v1/update",
                json!([{
                    "version": "2.1.0.5200",
                    "branch": "master",
                    "releaseDate": "2026-10-15T00:00:00Z",
                    "installed": false,
                    "installable": true,
                    "latest": true,
                    "changes": { "new": ["Scheduled task reads"], "fixed": [] }
                }]),
            ),
            ("/ping", json!({ "status": "OK" })),
            (
                "/api/v1/system/backup",
                json!([{
                    "id": 12,
                    "name": "prowlarr_backup_v2.0.5.5160_2026.10.20_00.00.00.zip",
                    "path": "/backup/scheduled/prowlarr_backup_v2.0.5.5160_2026.10.20_00.00.00.zip",
                    "type": "scheduled",
                    "size": 524_288,
                    "time": "2026-10-20T00:00:00Z"
                }]),
            ),
        ] {
            Mock::given(Method::GET, route)
                .respond_with(Reply::new(200).json(response))
                .expect(1)
                .mount(&server);
        }
        let tools = tools_for(&server);

        let tasks = structured(call_tool(&tools, "prowlarr_list_system_tasks", json!({})).await);
        assert_eq!(tasks["count"], 1);
        assert_eq!(tasks["items"][0]["name"], "Check Health");
        assert_eq!(tasks["items"][0]["nextExecution"], "2026-10-21T12:00:00Z");

        let one_task =
            structured(call_tool(&tools, "prowlarr_get_system_task", json!({ "id": 3 })).await);
        assert_eq!(one_task["id"], 3);
        assert_eq!(one_task["lastDuration"], "00:00:01.5000000");

        let updates = structured(call_tool(&tools, "prowlarr_list_updates", json!({})).await);
        assert_eq!(updates["count"], 1);
        assert_eq!(updates["items"][0]["version"], "2.1.0.5200");
        assert_eq!(updates["items"][0]["latest"], true);
        assert_eq!(updates["items"][0]["installable"], true);

        assert_eq!(
            structured(call_tool(&tools, "prowlarr_ping_system", json!({})).await),
            json!({ "status": "OK" })
        );

        let backups = structured(call_tool(&tools, "prowlarr_list_backups", json!({})).await);
        assert_eq!(backups["count"], 1);
        assert_eq!(backups["items"][0]["type"], "scheduled");
        assert_eq!(backups["items"][0]["size"], 524_288);
    }

    #[tokio::test]
    async fn get_system_task_tool_rejects_a_non_positive_id_without_a_request() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        let result = call_tool(&tools, "prowlarr_get_system_task", json!({ "id": 0 })).await;

        assert_eq!(result.is_error, Some(true));
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn ping_tool_reports_an_unhealthy_database_as_a_tool_error() {
        let server = Upstream::new();
        Mock::given(Method::GET, "/ping")
            .respond_with(Reply::new(500).json(json!({ "status": "Error" })))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let result = call_tool(&tools, "prowlarr_ping_system", json!({})).await;

        assert_eq!(result.is_error, Some(true), "{result:?}");
        assert!(result.structured_content.is_none());
    }

    #[tokio::test]
    pub(super) async fn host_config_tool_masks_every_credential_in_structured_and_text_content() {
        const SENTINEL: &str = "host-secret-sentinel";
        let server = Upstream::new();
        Mock::given(Method::GET, "/api/v1/config/host")
            .respond_with(Reply::new(200).json(json!({
                "id": 1,
                "username": "admin",
                "password": SENTINEL,
                "passwordConfirmation": SENTINEL,
                "apiKey": SENTINEL,
                "sslCertPassword": SENTINEL,
                "proxyUsername": "proxy-user",
                "proxyPassword": SENTINEL,
                "allowedHosts": "prowlarr.example.invalid",
                "trustedNetworks": "10.0.0.0/8"
            })))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let result = call_tool(&tools, "prowlarr_get_host_config", json!({})).await;
        let text = serde_json::to_string(&result.content).expect("content serializes");
        let host = structured(result);

        assert!(
            !text.contains(SENTINEL),
            "text content leaked a secret: {text}"
        );
        assert!(
            !host.to_string().contains(SENTINEL),
            "structured content leaked a secret: {host}"
        );
        for secret in [
            "password",
            "passwordConfirmation",
            "apiKey",
            "sslCertPassword",
            "proxyPassword",
        ] {
            assert_eq!(host[secret], MASKED_VALUE, "{secret}");
        }
        assert_eq!(host["username"], "admin");
        assert_eq!(host["proxyUsername"], "proxy-user");
        assert_eq!(host["allowedHosts"], "prowlarr.example.invalid");
        assert_eq!(host["trustedNetworks"], "10.0.0.0/8");
        assert!(text.contains("prowlarr.example.invalid"), "{text}");
    }

    #[tokio::test]
    async fn system_tool_annotations_match_the_approved_policy() {
        let server = Upstream::new();
        let tools = tools_for(&server);
        let expected = [
            ("prowlarr_get_system_status", true, Some(false), true, false),
            (
                "prowlarr_list_health_checks",
                true,
                Some(false),
                true,
                false,
            ),
            ("prowlarr_get_host_config", true, Some(false), true, false),
            ("prowlarr_list_system_tasks", true, Some(false), true, false),
            ("prowlarr_get_system_task", true, Some(false), true, false),
            ("prowlarr_list_updates", true, Some(false), true, false),
            ("prowlarr_ping_system", true, Some(false), true, false),
            ("prowlarr_list_backups", true, Some(false), true, false),
            ("prowlarr_restart_system", false, Some(true), false, false),
            ("prowlarr_shutdown_system", false, Some(true), false, false),
        ];

        for (name, read_only, destructive, idempotent, open_world) in expected {
            let tool = tool(&tools, name).unwrap_or_else(|| panic!("missing tool {name}"));
            let annotations = tool.annotations.as_ref().expect("annotations exist");
            assert_eq!(annotations.read_only_hint, Some(read_only), "{name}");
            assert_eq!(annotations.destructive_hint, destructive, "{name}");
            assert_eq!(annotations.idempotent_hint, Some(idempotent), "{name}");
            assert_eq!(annotations.open_world_hint, Some(open_world), "{name}");
        }
    }
}

/// The body test of each tool in this group.
pub(super) const COVERAGE: Coverage = &[
    (
        "prowlarr_get_system_status",
        tests::system_tools_route_all_four_operations_and_return_typed_results,
    ),
    (
        "prowlarr_list_health_checks",
        tests::system_tools_route_all_four_operations_and_return_typed_results,
    ),
    (
        "prowlarr_restart_system",
        tests::system_tools_route_all_four_operations_and_return_typed_results,
    ),
    (
        "prowlarr_shutdown_system",
        tests::system_tools_route_all_four_operations_and_return_typed_results,
    ),
    (
        "prowlarr_list_system_tasks",
        tests::system_read_tools_route_tasks_updates_ping_and_backups_and_return_typed_results,
    ),
    (
        "prowlarr_get_system_task",
        tests::system_read_tools_route_tasks_updates_ping_and_backups_and_return_typed_results,
    ),
    (
        "prowlarr_list_updates",
        tests::system_read_tools_route_tasks_updates_ping_and_backups_and_return_typed_results,
    ),
    (
        "prowlarr_ping_system",
        tests::system_read_tools_route_tasks_updates_ping_and_backups_and_return_typed_results,
    ),
    (
        "prowlarr_list_backups",
        tests::system_read_tools_route_tasks_updates_ping_and_backups_and_return_typed_results,
    ),
    (
        "prowlarr_get_host_config",
        tests::host_config_tool_masks_every_credential_in_structured_and_text_content,
    ),
];
