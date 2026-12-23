mod tests {
    use prowlarr_catalog::mcp::{BodyParams, IdBodyParams, IdParams, McpOperation};
    use prowlarr_catalog::ops::providers::{
        CreateProvider, GetProviderSchema, ListProviders, RunProviderAction, TestProvider,
        UpdateProvider,
    };
    use prowlarr_core::models::{
        AppProfileId, ApplicationId, CommandId, DownloadClientId, IndexerId, IndexerProxyId,
        NotificationId, TagId, TaskId,
    };
    use schemars::JsonSchema;
    use serde::de::DeserializeOwned;
    use serde_json::json;

    type ProviderCreateParams = <CreateProvider as McpOperation>::Args;
    type ProviderUpdateParams = <UpdateProvider as McpOperation>::Args;
    type ProviderTestParams = <TestProvider as McpOperation>::Args;
    type ProviderActionParams = <RunProviderAction as McpOperation>::Args;
    type ListParams = <ListProviders as McpOperation>::Args;
    type SchemaParams = <GetProviderSchema as McpOperation>::Args;

    fn assert_parameter_traits<T: DeserializeOwned + JsonSchema>() {}

    fn assert_rejected<T, E>(result: &Result<T, E>) {
        let Err(_) = result else {
            panic!("expected invalid value to be rejected");
        };
    }

    #[test]
    fn parameter_structs_are_deserializable_and_schema_bearing() {
        assert_parameter_traits::<IdParams<IndexerId>>();
        assert_parameter_traits::<BodyParams>();
        assert_parameter_traits::<IdBodyParams<IndexerId>>();
        assert_parameter_traits::<ProviderCreateParams>();
        assert_parameter_traits::<ProviderUpdateParams>();
        assert_parameter_traits::<ProviderTestParams>();
        assert_parameter_traits::<ProviderActionParams>();
        assert_parameter_traits::<ListParams>();
        assert_parameter_traits::<SchemaParams>();

        let schema = serde_json::to_value(schemars::schema_for!(ProviderUpdateParams))
            .expect("parameter schema serializes");
        assert!(
            schema["properties"]["id"]["description"]
                .as_str()
                .is_some_and(|description| !description.is_empty()),
            "id field must be documented: {schema}"
        );
        assert!(
            schema["properties"]["body"]["description"]
                .as_str()
                .is_some_and(|description| !description.is_empty()),
            "body field must be documented: {schema}"
        );
        assert!(
            schema["properties"]["force_save"]["description"]
                .as_str()
                .is_some_and(|description| !description.is_empty()),
            "force_save field must be documented: {schema}"
        );
    }

    #[test]
    fn id_and_body_parameters_decode() {
        let id: IdParams<IndexerId> =
            serde_json::from_value(json!({ "id": 1 })).expect("id params deserialize");
        let body: BodyParams = serde_json::from_value(json!({ "body": { "name": "synthetic" } }))
            .expect("body params deserialize");
        let id_body: IdBodyParams<IndexerId> = serde_json::from_value(json!({
            "id": 2,
            "body": { "name": "synthetic" }
        }))
        .expect("id/body params deserialize");

        assert_eq!(id.id.get(), 1);
        assert_eq!(body.body["name"], "synthetic");
        assert_eq!(id_body.id.get(), 2);
        assert_eq!(id_body.body["name"], "synthetic");
    }

    #[test]
    fn optional_booleans_default_to_false() {
        let create: ProviderCreateParams =
            serde_json::from_value(json!({ "kind": "indexer", "body": {} }))
                .expect("create params deserialize");
        let update: ProviderUpdateParams = serde_json::from_value(json!({
            "kind": "indexer",
            "id": 1,
            "body": {}
        }))
        .expect("update params deserialize");
        let test: ProviderTestParams =
            serde_json::from_value(json!({ "kind": "indexer", "body": {} }))
                .expect("test params deserialize");
        let list: ListParams =
            serde_json::from_value(json!({ "kind": "indexer" })).expect("list params deserialize");
        let schema: SchemaParams = serde_json::from_value(json!({ "kind": "indexer" }))
            .expect("schema params deserialize");
        let action: ProviderActionParams = serde_json::from_value(json!({
            "kind": "indexer",
            "name": "syntheticAction",
            "body": {}
        }))
        .expect("action params deserialize");

        assert_eq!(create.body, json!({}));
        assert!(!create.force_save);
        assert_eq!(update.id.get(), 1);
        assert_eq!(update.body, json!({}));
        assert!(!update.force_save);
        assert_eq!(test.body, json!({}));
        assert!(!test.force_test);
        assert_eq!(action.name, "syntheticAction");
        assert_eq!(action.body, json!({}));
        assert!(!list.verbose);
        assert!(!schema.verbose);
        assert!(schema.implementation.is_none());
    }

    #[test]
    fn typed_id_parameters_reject_zero_and_negative_values() {
        fn check<Id: DeserializeOwned>() {
            for invalid in [0, -1] {
                assert_rejected(&serde_json::from_value::<IdParams<Id>>(
                    json!({"id": invalid}),
                ));
                assert_rejected(&serde_json::from_value::<IdBodyParams<Id>>(
                    json!({"id": invalid, "body": {}}),
                ));
            }
            serde_json::from_value::<IdParams<Id>>(json!({"id": 1})).expect("positive id decodes");
        }
        check::<IndexerId>();
        check::<ApplicationId>();
        check::<AppProfileId>();
        check::<IndexerProxyId>();
        check::<DownloadClientId>();
        check::<NotificationId>();
        check::<TagId>();
        check::<CommandId>();
        check::<TaskId>();

        for kind in [
            "indexer",
            "indexer_proxy",
            "application",
            "download_client",
            "notification",
        ] {
            for invalid in [0, -1] {
                assert_rejected(&serde_json::from_value::<ProviderUpdateParams>(
                    json!({"kind": kind, "id": invalid, "body": {}}),
                ));
            }
        }
    }

    #[tokio::test]
    async fn non_positive_id_fails_parameter_decoding_before_any_request() {
        use crate::tools::test_support::{Upstream, assert_sent, call_tool, tools_for};

        use rmcp::model::ContentBlock;

        let server = Upstream::new();
        let tools = tools_for(&server);
        for (name, arguments, field) in [
            (
                "prowlarr_get_provider",
                json!({"kind": "notification", "id": 0}),
                "provider_id",
            ),
            (
                "prowlarr_update_provider",
                json!({"kind": "indexer", "id": -1, "body": {}}),
                "provider_id",
            ),
            ("prowlarr_get_tag", json!({"id": 0}), "tag_id"),
        ] {
            let result = call_tool(&tools, name, arguments).await;
            assert_eq!(result.is_error, Some(true), "{name}");
            assert_eq!(
                result.content,
                vec![ContentBlock::text(format!(
                    "invalid_arguments: id: invalid input for {field}: must be positive for an existing resource"
                ))],
                "{name}"
            );
            assert!(result.structured_content.is_none(), "{name}");
        }
        assert_sent(&server, &[]);
    }

    #[tokio::test]
    async fn id_lists_reject_non_positive_items() {
        use crate::tools::test_support::{Upstream, assert_sent, call_tool, tools_for};

        use rmcp::model::ContentBlock;

        let server = Upstream::new();
        let tools = tools_for(&server);
        for invalid in [0, -1] {
            for (name, arguments, field) in [
                (
                    "prowlarr_search_releases",
                    json!({"indexer_ids": [invalid]}),
                    "indexer_id",
                ),
                (
                    "prowlarr_get_indexer_stats",
                    json!({"tags": [invalid]}),
                    "tag_id",
                ),
                (
                    "prowlarr_get_indexer_stats",
                    json!({"indexers": [invalid]}),
                    "indexer_id",
                ),
                (
                    "prowlarr_list_history",
                    json!({"indexer_ids": [invalid]}),
                    "indexer_id",
                ),
            ] {
                let key = arguments
                    .as_object()
                    .and_then(|object| object.keys().next())
                    .expect("one argument")
                    .clone();
                let result = call_tool(&tools, name, arguments).await;
                assert_eq!(result.is_error, Some(true), "{name}");
                assert_eq!(
                    result.content,
                    vec![ContentBlock::text(format!(
                        "invalid_arguments: {key}[0]: invalid input for {field}: must be positive for an existing resource"
                    ))],
                    "{name}"
                );
            }
        }
        assert_sent(&server, &[]);
    }
}
