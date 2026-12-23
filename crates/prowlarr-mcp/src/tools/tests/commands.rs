use super::coverage::Coverage;

mod tests {
    use std::time::Duration;

    use crate::tools::test_support::{
        Mock, Reply, Upstream, assert_sent, call_tool, structured, tool, tools_for,
    };
    use prowlarr_catalog::mcp::McpOperation as _;
    use prowlarr_catalog::ops::commands::{Run, RunCommand};
    use prowlarr_core::Method;
    use prowlarr_core::client::AllowedCommand;
    use serde_json::{Value, json};

    /// Each command name becomes its allowlisted command, `force_sync` its
    /// argument, and `wait_seconds` the wait, with 0 meaning no wait; the
    /// request each command sends is the catalogue's contract.
    #[test]
    fn run_command_arguments_become_the_allowed_command_and_its_wait() {
        let secs = |seconds| {
            Some(
                prowlarr_core::CommandWaitOptions::new(
                    Duration::from_secs(1),
                    Duration::from_secs(seconds),
                )
                .unwrap(),
            )
        };
        for (arguments, command, wait) in [
            (
                json!({ "command": "backup", "wait_seconds": 0 }),
                AllowedCommand::Backup,
                None,
            ),
            (
                json!({ "command": "application_indexer_sync", "force_sync": true }),
                AllowedCommand::ApplicationIndexerSync { force_sync: true },
                None,
            ),
            (
                json!({ "command": "application_indexer_sync", "wait_seconds": 30 }),
                AllowedCommand::ApplicationIndexerSync { force_sync: false },
                secs(30),
            ),
            (
                json!({ "command": "check_health", "wait_seconds": 30 }),
                AllowedCommand::CheckHealth,
                secs(30),
            ),
            (
                json!({ "command": "clean_up_history", "wait_seconds": 5 }),
                AllowedCommand::CleanUpHistory,
                secs(5),
            ),
            (
                json!({ "command": "indexer_definition_update" }),
                AllowedCommand::IndexerDefinitionUpdate,
                None,
            ),
            (
                json!({ "command": "backup", "wait_seconds": 120 }),
                AllowedCommand::Backup,
                secs(120),
            ),
        ] {
            let (run, ()) =
                Run::params(serde_json::from_value(arguments.clone()).expect("arguments decode"))
                    .expect("run params");
            assert_eq!(run, RunCommand { command, wait }, "{arguments}");
        }
    }

    #[test]
    fn run_command_description_names_the_core_outcome_of_each_finished_status() {
        let description = <Run as prowlarr_catalog::Operation>::SPEC
            .mcp
            .face()
            .expect("run command is a tool")
            .description
            .get();
        assert!(
            description.contains(
                "Read status: completed means the command succeeded; failed, aborted, \
                 cancelled, or orphaned mean it finished without succeeding; any other \
                 status means it is still running"
            ),
            "{description}"
        );
    }

    fn command_record(name: &str, status: &str) -> Value {
        json!({
            "id": 42,
            "name": name,
            "commandName": name,
            "status": status,
            "queued": "2026-10-19T18:00:00Z",
            "trigger": "manual"
        })
    }

    #[tokio::test]
    async fn run_command_without_wait_returns_a_queued_receipt() {
        let server = Upstream::new();
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("Backup", "queued")))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let command = structured(
            call_tool(
                &tools,
                "prowlarr_run_command",
                json!({ "command": "backup", "wait_seconds": 0 }),
            )
            .await,
        );

        assert_eq!(
            command,
            json!({"operation": "commands_run", "commandIds": [42], "count": 1, "queued": true})
        );
    }

    #[tokio::test]
    async fn run_command_with_force_sync_returns_a_queued_receipt() {
        let server = Upstream::new();
        Mock::given(Method::POST, "/api/v1/command")
            .body_json(json!({"name": "ApplicationIndexerSync", "forceSync": true}))
            .respond_with(Reply::new(201).json(command_record("ApplicationIndexerSync", "queued")))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let command = structured(
            call_tool(
                &tools,
                "prowlarr_run_command",
                json!({ "command": "application_indexer_sync", "force_sync": true }),
            )
            .await,
        );

        assert_eq!(command["commandIds"], json!([42]));
        assert_eq!(command["queued"], true);
    }

    #[tokio::test]
    pub(super) async fn run_command_with_wait_returns_the_finished_record() {
        let server = Upstream::new();
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("CheckHealth", "queued")))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/command/42")
            .respond_with(Reply::new(200).json(command_record("CheckHealth", "completed")))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let command = structured(
            call_tool(
                &tools,
                "prowlarr_run_command",
                json!({ "command": "check_health", "wait_seconds": 30 }),
            )
            .await,
        );

        assert_eq!(command["status"], "completed");
    }

    #[tokio::test]
    async fn run_command_names_the_queued_id_when_the_status_poll_fails() {
        let server = Upstream::new();
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("CleanUpHistory", "queued")))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/command/42")
            .respond_with(Reply::new(500).text("test-key leaked"))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let result = call_tool(
            &tools,
            "prowlarr_run_command",
            json!({ "command": "clean_up_history", "wait_seconds": 5 }),
        )
        .await;

        assert_eq!(result.is_error, Some(true), "{result:?}");
        let text = result
            .content
            .first()
            .and_then(|content| content.as_text())
            .map_or_default(|text| text.text.as_str());
        assert_eq!(
            text,
            "Prowlarr API request failed with status 500; command 42 is already queued; \
             check with prowlarr_get_command"
        );
    }

    #[tokio::test]
    async fn run_command_accepts_the_maximum_wait() {
        let server = Upstream::new();
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("Backup", "queued")))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/command/42")
            .respond_with(Reply::new(200).json(command_record("Backup", "completed")))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let command = structured(
            call_tool(
                &tools,
                "prowlarr_run_command",
                json!({ "command": "backup", "wait_seconds": 120 }),
            )
            .await,
        );

        assert_eq!(command, command_record("Backup", "completed"));
    }

    #[tokio::test]
    async fn command_tools_redact_credentials_in_returned_records() {
        const SECRET_MESSAGE: &str = "Syncing to http://user:hunter2@sonarr:8989";
        const MASKED_MESSAGE: &str = "Syncing to http://user:********@sonarr:8989";
        let mut queued = command_record("ApplicationIndexerSync", "queued");
        queued["message"] = json!(SECRET_MESSAGE);
        let mut completed = command_record("ApplicationIndexerSync", "completed");
        completed["message"] = json!(SECRET_MESSAGE);
        let server = Upstream::new();
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(queued))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/command/42")
            .respond_with(Reply::new(200).json(completed))
            .expect(2)
            .mount(&server);
        let tools = tools_for(&server);

        for (name, arguments) in [
            (
                "prowlarr_run_command",
                json!({ "command": "application_indexer_sync", "wait_seconds": 30 }),
            ),
            ("prowlarr_get_command", json!({ "id": 42 })),
        ] {
            let command = structured(call_tool(&tools, name, arguments.clone()).await);
            assert!(
                !command.to_string().contains("hunter2"),
                "{name} {arguments}: {command}"
            );
            assert_eq!(command["message"], MASKED_MESSAGE, "{name} {arguments}");
        }
    }

    #[tokio::test]
    async fn run_command_rejects_invalid_params_without_a_request() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for (arguments, reason) in [
            (
                json!({ "command": "backup", "force_sync": true }),
                "force_sync applies only to application_indexer_sync",
            ),
            (
                json!({ "command": "check_health", "force_sync": true }),
                "force_sync applies only to application_indexer_sync",
            ),
            (
                json!({ "command": "backup", "wait_seconds": 121 }),
                "wait_seconds must be at most 120",
            ),
            (
                json!({ "command": "backup", "wait_seconds": -1 }),
                "invalid value",
            ),
            (json!({ "command": "reset_api_key" }), "unknown variant"),
            (
                json!({ "command": "application_update_check" }),
                "unknown variant",
            ),
            (json!({ "command": "ClearHistory" }), "unknown variant"),
            (json!({}), "missing field `command`"),
        ] {
            // rmcp reports parameter deserialization failures as invalid-params
            // tool errors so the model can correct its arguments.
            let result = call_tool(&tools, "prowlarr_run_command", arguments.clone()).await;
            assert_eq!(result.is_error, Some(true), "{arguments}");
            let text = result
                .content
                .first()
                .and_then(|content| content.as_text())
                .map_or_default(|text| text.text.as_str());
            assert!(
                text.starts_with("invalid_arguments:") && text.contains(reason),
                "{arguments}: {text}"
            );
        }
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn command_tools_reject_unknown_argument_keys_without_a_request() {
        let server = Upstream::new();
        Mock::given(Method::POST, "/api/v1/command")
            .respond_with(Reply::new(201).json(command_record("Backup", "queued")))
            .expect(0)
            .mount(&server);
        let tools = tools_for(&server);

        for (name, arguments) in [
            (
                "prowlarr_run_command",
                json!({ "command": "application_indexer_sync", "forceSync": true }),
            ),
            (
                "prowlarr_run_command",
                json!({ "command": "backup", "forceSync": true }),
            ),
            ("prowlarr_get_command", json!({ "id": 1, "extra": true })),
        ] {
            let result = call_tool(&tools, name, arguments.clone()).await;
            assert_eq!(result.is_error, Some(true), "{name} {arguments}");
            let text = result
                .content
                .first()
                .and_then(|content| content.as_text())
                .map_or_default(|text| text.text.as_str());
            assert!(
                text.starts_with("invalid_arguments:") && text.contains("unknown argument"),
                "{name} {arguments}: {text}"
            );
        }
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    pub(super) async fn get_command_reads_one_command_and_rejects_non_positive_ids() {
        let server = Upstream::new();
        Mock::given(Method::GET, "/api/v1/command/42")
            .respond_with(Reply::new(200).json(command_record("Backup", "started")))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);

        let command =
            structured(call_tool(&tools, "prowlarr_get_command", json!({ "id": 42 })).await);
        assert_eq!(command, command_record("Backup", "started"));

        let result = call_tool(&tools, "prowlarr_get_command", json!({ "id": 0 })).await;
        assert_eq!(result.is_error, Some(true));
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn run_command_advertises_a_closed_string_enum_and_bounded_wait() {
        let server = Upstream::new();
        let tools = tools_for(&server);
        let tool = tool(&tools, "prowlarr_run_command").expect("run tool exists");
        let properties = &tool.input_schema["properties"];

        assert_eq!(properties["command"]["type"], "string");
        assert_eq!(
            properties["command"]["enum"],
            json!([
                "application_indexer_sync",
                "check_health",
                "backup",
                "indexer_definition_update",
                "clean_up_history"
            ])
        );
        assert_eq!(properties["wait_seconds"]["maximum"], 120);
        assert_eq!(properties["force_sync"]["default"], false);
        assert_eq!(properties["wait_seconds"]["default"], 0);
    }

    #[tokio::test]
    async fn command_tool_annotations_match_the_approved_policy() {
        let server = Upstream::new();
        let tools = tools_for(&server);
        let expected = [
            ("prowlarr_run_command", false, Some(true), false, true),
            ("prowlarr_get_command", true, Some(false), true, false),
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
        "prowlarr_run_command",
        tests::run_command_with_wait_returns_the_finished_record,
    ),
    (
        "prowlarr_get_command",
        tests::get_command_reads_one_command_and_rejects_non_positive_ids,
    ),
];
