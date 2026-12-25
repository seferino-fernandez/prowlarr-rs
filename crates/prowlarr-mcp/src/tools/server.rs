use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, Implementation, PaginatedRequestParams,
    ProtocolVersion, ServerCapabilities, Tool,
};
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    model::{ListToolsResult, ServerConfig},
    service::{MaybeSendFuture, RequestContext},
};

use super::handler::AppTools;
use super::pipeline::Admitted;
use super::schema::enforce_response_budget;
use super::types::ToolError;

impl ServerHandler for AppTools {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::default();
        // Named explicitly rather than inherited from `ProtocolVersion::LATEST`,
        // so an SDK bump cannot change the advertised version unnoticed.
        info.protocol_version = ProtocolVersion::V_2026_07_28;
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
            .with_description(env!("CARGO_PKG_DESCRIPTION"));
        info.instructions = Some(include_str!("instructions.md").to_string());
        info
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, McpError>> + MaybeSendFuture + '_ {
        let tools = if self.read_only {
            &self.read_only_tools
        } else {
            &self.all_tools
        };
        std::future::ready(Ok(ListToolsResult::with_all_items(tools.to_vec())
            .with_ttl_ms(300_000)
            .with_cache_scope(CacheScope::Private)))
    }

    /// Every failure is a tool error the agent can read and act on; only an
    /// unknown tool name is a protocol error.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        tracing::info!(tool = %request.name, "call_tool");
        let Some(entry) = self.entries.get(request.name.as_ref()) else {
            return Err(McpError::invalid_params("tool not found", None));
        };
        Ok(match self.admit(entry, request, &context).await {
            Ok(Admitted::Run(call)) => {
                enforce_response_budget(call.await, self.max_response_bytes, entry.read_only).into()
            }
            Ok(Admitted::Confirm(input_required)) => input_required.into(),
            Err(message) => ToolError::new(message).into_result().into(),
        })
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.entries
            .get(name)
            .filter(|entry| !self.read_only || entry.read_only)
            .map(|entry| entry.tool.clone())
    }
}

#[cfg(test)]
mod tests {
    use crate::config::{ConfirmDestructive, McpConfig};
    use crate::tools::schema::test_support::assert_every_object_is_closed;
    use crate::tools::test_support::{
        Client, ElicitationResponder, LEGACY_ELICITATION_PROTOCOL, McpConnection, accept,
        all_tools, answering, assert_sent, call, call_as, catalogue_tool_count, complete,
        error_text, list_tools, read_only_tools, request, request_state, structured,
        tools_configured, tools_for, tools_with_budget,
    };
    use prowlarr_core::Method;
    use prowlarr_core::testing::InMemory;
    use rmcp::ServerHandler;
    use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, Tool};
    use serde_json::{Value, json};
    use std::sync::Arc;

    use super::AppTools;

    fn assert_read_only_refusal(result: &CallToolResult) {
        assert!(error_text(result).starts_with("read_only:"), "{result:?}");
    }

    #[tokio::test]
    async fn read_only_catalog_matches_router_annotations() {
        let full = tools_for(&InMemory::new());
        let limited = read_only_tools(&InMemory::new());
        let all = all_tools(&full).to_vec();
        assert_eq!(list_tools(&full, Client::Legacy).await, all);
        let expected: Vec<_> = all
            .iter()
            .filter(|tool| tool.annotations.as_ref().and_then(|a| a.read_only_hint) == Some(true))
            .cloned()
            .collect();
        let listed = list_tools(&limited, Client::Legacy).await;
        assert_ne!(listed, [] as [Tool; 0]);
        assert!(listed.len() < all.len());
        assert_eq!(listed, expected);
        for tool in &all {
            let fetched = ServerHandler::get_tool(&limited, &tool.name);
            if expected.contains(tool) {
                assert_eq!(fetched.as_ref(), Some(tool));
            } else {
                assert!(fetched.is_none(), "{} must be hidden", tool.name);
            }
        }
    }

    #[tokio::test]
    async fn read_only_write_refusal_sends_zero_requests() {
        let server = InMemory::new();
        server.respond(Method::DELETE, "/api/v1/indexer/{id}", 200, "");
        let tools = read_only_tools(&server);
        let result = complete(
            call(
                &tools,
                "prowlarr_delete_provider",
                json!({"kind": "indexer", "id": 7}),
            )
            .await,
        );
        // Verify upstream isolation before checking the refusal so inversion
        // independently proves that removing the gate causes a request.
        assert_sent(&server, &[]);
        assert_read_only_refusal(&result);
    }

    #[tokio::test]
    async fn read_only_refusal_precedes_argument_validation() {
        let tools = read_only_tools(&InMemory::new());
        assert_read_only_refusal(&complete(
            call(
                &tools,
                "prowlarr_delete_provider",
                json!({"unexpected_key": true}),
            )
            .await,
        ));
    }

    #[tokio::test]
    async fn read_only_refusal_precedes_confirmation() {
        let tools = read_only_tools(&InMemory::new());
        let result = complete(
            call_as(
                &tools,
                Client::Eliciting,
                request(
                    "prowlarr_delete_provider",
                    json!({"kind": "indexer", "id": 7}),
                ),
            )
            .await,
        );
        assert_read_only_refusal(&result);
    }

    #[tokio::test]
    async fn read_only_reads_work_as_before() {
        let server = InMemory::new();
        server.respond_json(Method::GET, "/api/v1/tag", 200, &json!([]));
        let tools = read_only_tools(&server);
        assert_eq!(
            structured(complete(
                call(&tools, "prowlarr_list_tags", json!({})).await
            )),
            json!({"count": 0, "items": []})
        );
        assert_sent(&server, &[("GET", "/api/v1/tag")]);
    }

    #[tokio::test]
    async fn read_only_unknown_names_are_unchanged() {
        let tools = read_only_tools(&InMemory::new());
        let error = call(&tools, "prowlarr_no_such_tool", json!({}))
            .await
            .unwrap_err();
        let full = tools_for(&InMemory::new());
        let original = call(&full, "prowlarr_no_such_tool", json!({}))
            .await
            .unwrap_err();
        assert_eq!(error, original);
    }

    #[tokio::test]
    async fn an_unknown_key_names_the_declared_arguments() {
        let tools = tools_for(&InMemory::new());
        let with_arguments = error_text(&complete(
            call(
                &tools,
                "prowlarr_delete_provider",
                json!({"kind": "indexer", "id": 7, "force": true}),
            )
            .await,
        ));
        assert_eq!(
            with_arguments,
            r#"invalid_arguments: unknown argument "force"; expected one of: id, kind"#
        );
        let without_arguments = error_text(&complete(
            call(&tools, "prowlarr_get_system_status", json!({"page": 1})).await,
        ));
        assert_eq!(
            without_arguments,
            r#"invalid_arguments: unknown argument "page"; this tool takes no arguments"#
        );
    }

    /// Calls `name` from a client that can confirm and asserts the call was
    /// refused as invalid arguments before any confirmation or upstream call.
    async fn assert_invalid_before_confirmation(name: &str, arguments: Value, expected: &str) {
        let server = InMemory::new();
        let tools = tools_for(&server);
        let response = call_as(&tools, Client::Eliciting, request(name, arguments)).await;
        let text = error_text(&complete(response));
        assert_sent(&server, &[]);
        assert_eq!(text, expected);
    }

    #[tokio::test]
    async fn an_undeclared_key_on_a_destructive_tool_is_refused_before_confirmation() {
        assert_invalid_before_confirmation(
            "prowlarr_delete_provider",
            json!({"kind": "indexer", "id": 7, "unexpected_key": true}),
            r#"invalid_arguments: unknown argument "unexpected_key"; expected one of: id, kind"#,
        )
        .await;
    }

    #[tokio::test]
    async fn an_invalid_value_on_a_destructive_tool_is_refused_before_confirmation() {
        assert_invalid_before_confirmation(
            "prowlarr_delete_provider",
            json!({"kind": "indexer", "id": -1}),
            "invalid_arguments: id: invalid input for provider_id: must be positive for an existing resource",
        )
        .await;
    }

    #[tokio::test]
    async fn a_decode_error_names_the_schema_path_but_never_the_submitted_value() {
        let tools = tools_for(&InMemory::new());
        for (name, arguments, expected) in [
            (
                "prowlarr_delete_provider",
                json!({"kind": "indexer", "id": "SENTINEL"}),
                "invalid_arguments: id: invalid type; expected i32",
            ),
            (
                "prowlarr_delete_provider",
                json!({"kind": "indexer"}),
                "invalid_arguments: missing field `id`",
            ),
            (
                "prowlarr_list_logs",
                json!({"sort_direction": "SENTINEL"}),
                "invalid_arguments: sort_direction: unknown variant; expected `ascending` or `descending`",
            ),
        ] {
            let text = error_text(&complete(call(&tools, name, arguments).await));
            assert_eq!(text, expected, "{name}");
            assert!(!text.contains("SENTINEL"), "{text}");
        }
    }

    #[tokio::test]
    async fn read_only_refusal_precedes_invalid_arguments_on_a_write_tool() {
        let tools = read_only_tools(&InMemory::new());
        assert_read_only_refusal(&complete(
            call(
                &tools,
                "prowlarr_delete_provider",
                json!({"kind": "indexer", "id": -1}),
            )
            .await,
        ));
    }

    #[tokio::test]
    async fn unknown_tool_is_a_protocol_error() {
        let tools = tools_for(&InMemory::new());

        let error = call(&tools, "prowlarr_no_such_tool", json!({}))
            .await
            .expect_err("an unknown tool is a protocol error");

        assert_eq!(error.message, "tool not found");
    }

    #[test]
    fn get_tool_does_not_copy_schemas() {
        let tools = tools_for(&InMemory::new());

        let first = ServerHandler::get_tool(&tools, "prowlarr_update_provider")
            .expect("tool is advertised");
        let second = ServerHandler::get_tool(&tools, "prowlarr_update_provider")
            .expect("tool is advertised");

        assert!(Arc::ptr_eq(&first.input_schema, &second.input_schema));
        let (Some(first_output), Some(second_output)) =
            (&first.output_schema, &second.output_schema)
        else {
            panic!("prowlarr_update_provider advertises an output schema");
        };
        assert!(Arc::ptr_eq(first_output, second_output));
    }

    #[tokio::test]
    async fn served_schemas_are_closed() {
        let tools = tools_for(&InMemory::new());

        for tool in list_tools(&tools, Client::Legacy).await {
            let name = tool.name.as_ref();
            let input = Value::Object((*tool.input_schema).clone());
            assert_every_object_is_closed(&input, name, "input");
            if let Some(output) = &tool.output_schema {
                let output = Value::Object((**output).clone());
                assert_every_object_is_closed(&output, name, "output");
            }
        }
    }

    /// A Prowlarr model listed here would drop the properties it does not know.
    #[tokio::test]
    async fn only_types_this_project_defines_are_closed() {
        let tools = tools_for(&InMemory::new());

        let listed = list_tools(&tools, Client::Legacy).await;
        let closed: std::collections::BTreeSet<&str> = listed
            .iter()
            .filter_map(|tool| tool.output_schema.as_ref()?.get("$defs")?.as_object())
            .flatten()
            .filter(|(_, schema)| schema["additionalProperties"] == false)
            .map(|(name, _)| name.as_str())
            .collect();

        assert_eq!(
            closed.into_iter().collect::<Vec<_>>(),
            [
                "ApplicationSyncEntry",
                "BackupSummary",
                "FailedGrab",
                "HealthSummary",
                "HistorySummary",
                "IndexerStatusSummary",
                "IndexerSummary",
                "IndexerTriageEntry",
                "LogSummary",
                "ProviderSummary",
                "ProviderTestResult",
                "TagSummary",
                "TaskSummary",
                "UpdateSummary",
            ]
        );
    }

    #[tokio::test]
    async fn list_tools_matches_get_tool() {
        let tools = tools_for(&InMemory::new());

        let listed = list_tools(&tools, Client::Legacy).await;

        assert_eq!(listed.len(), catalogue_tool_count());
        for tool in listed {
            let fetched = ServerHandler::get_tool(&tools, &tool.name)
                .unwrap_or_else(|| panic!("{} is fetchable", tool.name));
            assert_eq!(tool, fetched);
        }
    }

    #[tokio::test]
    async fn an_eliciting_client_lists_the_same_tools_as_a_legacy_one() {
        let tools = tools_for(&InMemory::new());

        assert_eq!(
            list_tools(&tools, Client::Eliciting).await,
            list_tools(&tools, Client::Legacy).await
        );
    }

    #[tokio::test]
    async fn an_oversize_success_becomes_a_response_too_large_tool_error() {
        let server = InMemory::new();
        let tags: Vec<Value> = (1..=50)
            .map(|id| json!({ "id": id, "label": format!("tag-{id}") }))
            .collect();
        server.respond_json(Method::GET, "/api/v1/tag", 200, &json!(tags));
        let tools = tools_with_budget(&server, 512);

        let result = complete(call(&tools, "prowlarr_list_tags", json!({})).await);

        assert_eq!(result.is_error, Some(true), "{result:?}");
        assert!(result.structured_content.is_none());
        let body: Value = serde_json::from_str(&error_text(&result)).expect("JSON body");
        assert_eq!(body["error"], "response_too_large");
        assert_eq!(body["limit"], 512);
        assert!(
            body["bytes"].as_u64().is_some_and(|bytes| bytes > 512),
            "{body}"
        );
        assert_eq!(
            body["hint"],
            "narrow: use page_size, a filter, or a get tool"
        );
        assert_sent(&server, &[("GET", "/api/v1/tag")]);
    }

    #[tokio::test]
    async fn an_oversize_write_is_an_error_that_says_it_was_carried_out() {
        let server = InMemory::new();
        server.respond_json(
            Method::POST,
            "/api/v1/system/restart",
            200,
            &json!({"restarting": true}),
        );
        let tools = tools_configured(
            &server,
            &McpConfig {
                max_response_bytes: 16,
                confirm_destructive: ConfirmDestructive::Off,
                ..McpConfig::default()
            },
        );

        let result = complete(
            call_as(
                &tools,
                Client::Legacy,
                CallToolRequestParams::new("prowlarr_restart_system"),
            )
            .await,
        );

        assert_eq!(result.is_error, Some(true), "{result:?}");
        assert_eq!(
            error_text(&result),
            "response_too_large: the call was carried out, so do not repeat it to see its result; \
             read the current state with a get, list or history tool"
        );
        assert_sent(&server, &[("POST", "/api/v1/system/restart")]);
    }

    /// A Prowlarr that accepts any number of `DELETE /api/v1/indexer/{id}`.
    fn deletable_indexer() -> InMemory {
        let server = InMemory::new();
        server.respond(Method::DELETE, "/api/v1/indexer/{id}", 200, "");
        server
    }

    fn delete_indexer() -> CallToolRequestParams {
        request(
            "prowlarr_delete_provider",
            json!({"kind": "indexer", "id": 7}),
        )
    }

    /// Asks for a confirmation of `prowlarr_delete_provider` and returns its
    /// sealed request state.
    async fn confirmation_state(tools: &AppTools) -> String {
        request_state(
            call_as(tools, Client::Eliciting, delete_indexer())
                .await
                .expect("first round succeeds"),
        )
    }

    /// Answers the confirmation sealed in `state` with `answer`.
    async fn answer(tools: &AppTools, state: &str, answer: Value) -> CallToolResult {
        complete(
            call_as(
                tools,
                Client::Eliciting,
                answering(delete_indexer(), state.to_string(), answer),
            )
            .await,
        )
    }

    #[tokio::test]
    async fn confirmed_destructive_tool_executes_upstream() {
        let server = deletable_indexer();
        let tools = tools_for(&server);

        let state = confirmation_state(&tools).await;
        assert_sent(&server, &[]);
        let result = answer(&tools, &state, accept()).await;

        assert_ne!(result.is_error, Some(true), "{result:?}");
        assert_sent(&server, &[("DELETE", "/api/v1/indexer/7")]);
    }

    #[tokio::test]
    async fn replaying_an_accepted_confirmation_is_refused() {
        let server = deletable_indexer();
        let tools = tools_for(&server);
        let state = confirmation_state(&tools).await;

        let first = answer(&tools, &state, accept()).await;
        assert_ne!(first.is_error, Some(true), "{first:?}");
        let replay = answer(&tools, &state, accept()).await;

        assert_eq!(
            error_text(&replay),
            "confirmation_replayed: request a new confirmation"
        );
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn a_replay_through_another_handle_of_the_same_server_is_refused() {
        let server = deletable_indexer();
        let tools = tools_for(&server);
        let state = confirmation_state(&tools).await;

        let first = answer(&tools, &state, accept()).await;
        assert_ne!(first.is_error, Some(true), "{first:?}");
        let replay = answer(&tools.clone(), &state, accept()).await;

        assert_eq!(
            error_text(&replay),
            "confirmation_replayed: request a new confirmation"
        );
    }

    #[tokio::test]
    async fn a_confirmation_sealed_by_another_server_is_invalid() {
        let server = deletable_indexer();
        let state = confirmation_state(&tools_for(&server)).await;

        let result = answer(&tools_for(&server), &state, accept()).await;

        assert!(
            error_text(&result).starts_with("confirmation_invalid:"),
            "{result:?}"
        );
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn a_declined_confirmation_can_be_answered_again() {
        let server = deletable_indexer();
        let tools = tools_for(&server);
        let state = confirmation_state(&tools).await;

        let declined = answer(&tools, &state, json!({"action": "decline"})).await;
        assert!(
            error_text(&declined).starts_with("confirmation_declined:"),
            "{declined:?}"
        );
        assert_sent(&server, &[]);

        let accepted = answer(&tools, &state, accept()).await;
        assert_ne!(accepted.is_error, Some(true), "{accepted:?}");
        assert_eq!(server.requests().len(), 1);
    }

    fn tools_confirming(server: &InMemory, confirm_destructive: ConfirmDestructive) -> AppTools {
        tools_configured(
            server,
            &McpConfig {
                confirm_destructive,
                ..McpConfig::default()
            },
        )
    }

    #[tokio::test]
    async fn require_refuses_a_destructive_tool_when_the_client_cannot_confirm() {
        let server = deletable_indexer();
        let tools = tools_confirming(&server, ConfirmDestructive::Require);

        let result = complete(call_as(&tools, Client::Legacy, delete_indexer()).await);

        assert_eq!(
            error_text(&result),
            "confirmation_required: this client cannot confirm destructive tools"
        );
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn require_asks_a_client_that_can_confirm() {
        let server = deletable_indexer();
        let tools = tools_confirming(&server, ConfirmDestructive::Require);

        confirmation_state(&tools).await;

        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn auto_runs_a_destructive_tool_when_the_client_cannot_confirm() {
        let server = deletable_indexer();
        let tools = tools_confirming(&server, ConfirmDestructive::Auto);

        let result = complete(call_as(&tools, Client::Legacy, delete_indexer()).await);

        assert_ne!(result.is_error, Some(true), "{result:?}");
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn off_never_asks_even_a_client_that_can_confirm() {
        let server = deletable_indexer();
        let tools = tools_confirming(&server, ConfirmDestructive::Off);

        let result = complete(call_as(&tools, Client::Eliciting, delete_indexer()).await);

        assert_ne!(result.is_error, Some(true), "{result:?}");
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn require_does_not_gate_a_tool_that_needs_no_confirmation() {
        let server = InMemory::new();
        server.respond_json(Method::GET, "/api/v1/tag", 200, &json!([]));
        let tools = tools_confirming(&server, ConfirmDestructive::Require);

        let result = complete(call(&tools, "prowlarr_list_tags", json!({})).await);

        assert_ne!(result.is_error, Some(true), "{result:?}");
    }

    #[tokio::test]
    async fn legacy_2025_06_18_client_accepting_elicitation_executes_destructive_tool() {
        for (protocol, capabilities) in [
            (LEGACY_ELICITATION_PROTOCOL, json!({ "elicitation": {} })),
            ("2025-11-25", json!({ "elicitation": { "form": {} } })),
        ] {
            let server = deletable_indexer();
            let tools = tools_for(&server);
            let mut conn = McpConnection::open_legacy(
                &tools,
                protocol,
                capabilities,
                Some(ElicitationResponder::Reply(accept())),
            )
            .await;

            let result = complete(conn.call(delete_indexer()).await);

            assert_ne!(result.is_error, Some(true), "{protocol}: {result:?}");
            assert_eq!(conn.elicitation_requests().len(), 1, "{protocol}");
            assert_eq!(
                conn.elicitation_requests()[0]["message"],
                "Tool 'prowlarr_delete_provider' will delete Prowlarr indexer 7. This cannot be undone. Confirm?",
                "{protocol}"
            );
            assert_sent(&server, &[("DELETE", "/api/v1/indexer/7")]);
        }
    }

    #[tokio::test]
    async fn legacy_2025_06_18_client_declining_or_failing_elicitation_aborts_upstream() {
        for (responder, expected_substring) in [
            (
                ElicitationResponder::Reply(json!({"action": "decline"})),
                "decline",
            ),
            (
                ElicitationResponder::Reply(json!({"action": "cancel"})),
                "cancel",
            ),
            (
                ElicitationResponder::Reply(
                    json!({"action": "accept", "content": {"confirm": false}}),
                ),
                "accept",
            ),
            (
                ElicitationResponder::Reply(json!({"action": "accept"})),
                "accept",
            ),
            (
                ElicitationResponder::Error {
                    code: -32603,
                    message: "user dismissed prompt",
                },
                "confirmation_declined:",
            ),
        ] {
            let server = deletable_indexer();
            let tools = tools_for(&server);
            let mut conn = McpConnection::open_legacy(
                &tools,
                LEGACY_ELICITATION_PROTOCOL,
                json!({ "elicitation": {} }),
                Some(responder),
            )
            .await;

            let result = complete(conn.call(delete_indexer()).await);
            let text = error_text(&result);

            assert!(
                text.starts_with("confirmation_declined:") && text.contains(expected_substring),
                "{text}"
            );
            assert_eq!(conn.elicitation_requests().len(), 1);
            assert_sent(&server, &[]);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn legacy_2025_06_18_elicitation_timeout_declines_without_calling_upstream() {
        let server = deletable_indexer();
        let tools = tools_for(&server);
        let mut conn = McpConnection::open_legacy(
            &tools,
            LEGACY_ELICITATION_PROTOCOL,
            json!({ "elicitation": {} }),
            Some(ElicitationResponder::Timeout),
        )
        .await;

        let result = complete(conn.call(delete_indexer()).await);
        let text = error_text(&result);

        assert!(text.starts_with("confirmation_declined:"), "{text}");
        assert_eq!(conn.elicitation_requests().len(), 1);
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn a_call_cancelled_before_its_confirmation_never_runs() {
        let server = deletable_indexer();
        server.respond_json(Method::GET, "/api/v1/tag", 200, &json!([]));
        let tools = tools_for(&server);
        let mut conn = McpConnection::open_legacy(
            &tools,
            LEGACY_ELICITATION_PROTOCOL,
            json!({ "elicitation": {} }),
            None,
        )
        .await;

        conn.cancel_then_answer(delete_indexer(), accept()).await;
        // Another call, answered after the cancelled one had its chance to run.
        let result = complete(conn.call(request("prowlarr_list_tags", json!({}))).await);

        assert_ne!(result.is_error, Some(true), "{result:?}");
        assert_sent(&server, &[("GET", "/api/v1/tag")]);
    }

    #[tokio::test]
    async fn legacy_2025_06_18_require_asks_and_executes_on_accept() {
        let server = deletable_indexer();
        let tools = tools_confirming(&server, ConfirmDestructive::Require);
        let mut conn = McpConnection::open_legacy(
            &tools,
            LEGACY_ELICITATION_PROTOCOL,
            json!({ "elicitation": {} }),
            Some(ElicitationResponder::Reply(accept())),
        )
        .await;
        let result = complete(conn.call(delete_indexer()).await);
        assert_ne!(result.is_error, Some(true), "{result:?}");
        assert_eq!(conn.elicitation_requests().len(), 1);
        assert_sent(&server, &[("DELETE", "/api/v1/indexer/7")]);
    }

    #[tokio::test]
    async fn legacy_2025_06_18_off_never_asks_and_executes_upstream() {
        let server = deletable_indexer();
        let tools = tools_confirming(&server, ConfirmDestructive::Off);
        let mut conn = McpConnection::open_legacy(
            &tools,
            LEGACY_ELICITATION_PROTOCOL,
            json!({ "elicitation": {} }),
            None,
        )
        .await;
        let result = complete(conn.call(delete_indexer()).await);
        assert_ne!(result.is_error, Some(true), "{result:?}");
        assert_eq!(conn.elicitation_requests().len(), 0);
        assert_sent(&server, &[("DELETE", "/api/v1/indexer/7")]);
    }

    #[tokio::test]
    async fn a_confirmation_names_the_action_and_its_targets() {
        let server = InMemory::new();
        let tools = tools_for(&server);
        for (name, arguments, action) in [
            (
                "prowlarr_delete_provider",
                json!({"kind": "download_client", "id": 7}),
                "delete Prowlarr download client 7",
            ),
            (
                "prowlarr_bulk_delete_providers",
                json!({"kind": "indexer", "body": {"ids": [8, 6]}}),
                "bulk delete Prowlarr indexers 8, 6",
            ),
            (
                "prowlarr_bulk_delete_providers",
                json!({"kind": "indexer", "body": {"ids": []}}),
                "bulk delete Prowlarr indexers (no ids given)",
            ),
            (
                "prowlarr_delete_app_profile",
                json!({"id": 3}),
                "delete Prowlarr app profile 3",
            ),
            (
                "prowlarr_shutdown_system",
                json!({}),
                "shut down Prowlarr system",
            ),
        ] {
            let CallToolResponse::InputRequired(asked) =
                call_as(&tools, Client::Eliciting, request(name, arguments))
                    .await
                    .expect("the call is answered")
            else {
                panic!("{name} runs without a confirmation");
            };
            let asked = serde_json::to_value(asked).expect("the request serializes");
            assert_eq!(
                asked["inputRequests"]["confirm"]["params"]["message"],
                format!("Tool '{name}' will {action}. This cannot be undone. Confirm?"),
                "{asked}"
            );
        }
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn a_malformed_body_fails_before_any_confirmation() {
        let server = InMemory::new();
        let tools = tools_for(&server);
        let bulk_delete = || {
            request(
                "prowlarr_bulk_delete_providers",
                json!({"kind": "indexer", "body": {"ids": "all"}}),
            )
        };
        // No responder: the connection panics when it is asked to confirm.
        let mut legacy = McpConnection::open_legacy(
            &tools,
            LEGACY_ELICITATION_PROTOCOL,
            json!({ "elicitation": {} }),
            None,
        )
        .await;

        for result in [
            legacy.call(bulk_delete()).await,
            call_as(&tools, Client::Eliciting, bulk_delete()).await,
        ] {
            let result = complete(result);
            assert!(error_text(&result).contains("ids"), "{result:?}");
        }
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn legacy_2025_06_18_invalid_arguments_fail_before_elicitation() {
        let server = deletable_indexer();
        let tools = tools_for(&server);
        let mut conn = McpConnection::open_legacy(
            &tools,
            LEGACY_ELICITATION_PROTOCOL,
            json!({ "elicitation": {} }),
            None,
        )
        .await;
        let result = complete(
            conn.call(request(
                "prowlarr_delete_provider",
                json!({"kind": "indexer", "id": -1}),
            ))
            .await,
        );
        assert!(error_text(&result).starts_with("invalid_arguments:"));
        assert_eq!(conn.elicitation_requests().len(), 0);
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn url_only_or_pre_2025_06_18_clients_cannot_confirm() {
        for (protocol, capabilities) in [
            (
                LEGACY_ELICITATION_PROTOCOL,
                json!({ "elicitation": { "url": {} } }),
            ),
            ("2025-03-26", json!({ "elicitation": {} })),
        ] {
            let require_server = deletable_indexer();
            let require_tools = tools_confirming(&require_server, ConfirmDestructive::Require);
            let mut require_conn =
                McpConnection::open_legacy(&require_tools, protocol, capabilities.clone(), None)
                    .await;
            let refused = complete(require_conn.call(delete_indexer()).await);
            assert_eq!(
                error_text(&refused),
                "confirmation_required: this client cannot confirm destructive tools",
                "{protocol}"
            );
            assert_sent(&require_server, &[]);

            let auto_server = deletable_indexer();
            let auto_tools = tools_confirming(&auto_server, ConfirmDestructive::Auto);
            let mut auto_conn =
                McpConnection::open_legacy(&auto_tools, protocol, capabilities, None).await;
            let ran = complete(auto_conn.call(delete_indexer()).await);
            assert_ne!(ran.is_error, Some(true), "{protocol}: {ran:?}");
            assert_sent(&auto_server, &[("DELETE", "/api/v1/indexer/7")]);
        }
    }
}
