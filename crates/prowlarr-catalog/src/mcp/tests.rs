use super::*;
use crate::Failure;
use prowlarr_core::models::{
    AppProfileId, ApplicationId, CommandId, DownloadClientId, Indexer, IndexerId, IndexerProxyId,
    NotificationId, TagId, TaskId,
};
use prowlarr_core::redact::Redacted;
use serde::de::DeserializeOwned;
use serde_json::json;

const SENTINEL: &str = "sentinel-provider-secret";

fn assert_rejected<T, E>(result: &Result<T, E>) {
    let Err(_) = result else {
        panic!("expected invalid value to be rejected");
    };
}

#[test]
fn arrays_become_typed_item_count_objects() {
    let list = Redacted::new(&Items::from(vec![json!({ "id": 1 }), json!({ "id": 2 })]))
        .expect("list redaction succeeds");
    assert_eq!(
        list.as_value(),
        &json!({ "items": [{ "id": 1 }, { "id": 2 }], "count": 2 })
    );
}

#[test]
fn result_types_generate_root_object_schemas() {
    for schema in [
        serde_json::to_value(schemars::schema_for!(Items<serde_json::Value>))
            .expect("list schema serializes"),
        serde_json::to_value(schemars::schema_for!(crate::Receipt))
            .expect("receipt schema serializes"),
        serde_json::to_value(schemars::schema_for!(crate::ops::commands::CommandRun))
            .expect("command-run schema serializes"),
        serde_json::to_value(schemars::schema_for!(OpaqueResult))
            .expect("opaque-result schema serializes"),
    ] {
        assert_eq!(
            schema["type"], "object",
            "root schema must be an object: {schema}"
        );
    }
}

#[test]
fn malformed_values_name_parameter_and_model_without_echoing_body() {
    let body = json!({ "id": SENTINEL, "apiKey": SENTINEL });

    let Err(Failure::Input(error)) = decode_body::<Indexer>(body, "body", "Indexer") else {
        panic!("malformed Indexer must fail as input");
    };

    assert_eq!(error, "invalid body: expected Indexer");
    assert!(!error.contains(SENTINEL), "submitted body leaked: {error}");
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
}

#[test]
fn no_args_accepts_only_the_empty_object() {
    serde_json::from_value::<NoArgs>(json!({})).expect("empty arguments decode");
    assert_rejected(&serde_json::from_value::<NoArgs>(
        json!({"unexpected": true}),
    ));
}

/// The `kind` names a kind-keyed tool accepts: what serde parses, what the
/// schema advertises and what the descriptions list are one set.
#[test]
fn kind_names_agree_between_serde_the_schema_and_the_descriptions() {
    use crate::ops::providers::{BulkProviderKind, ListProviders, ProviderKind};

    let names = ProviderKind::ALL.map(ProviderKind::as_str);
    assert_eq!(
        names,
        [
            "indexer",
            "indexer_proxy",
            "application",
            "download_client",
            "notification"
        ]
    );
    for kind in ProviderKind::ALL {
        let parsed: ProviderKind =
            serde_json::from_value(json!(kind.as_str())).expect("the kind name parses");
        assert_eq!(parsed, kind);
    }
    let schema = serde_json::to_value(schemars::schema_for!(ProviderKind)).expect("schema");
    assert_eq!(schema["enum"], json!(names));

    let bulk = BulkProviderKind::ALL.map(BulkProviderKind::as_str);
    assert_eq!(bulk, ["indexer", "application", "download_client"]);
    for kind in BulkProviderKind::ALL {
        let parsed: BulkProviderKind =
            serde_json::from_value(json!(kind.as_str())).expect("the bulk kind name parses");
        assert_eq!(parsed, kind);
    }
    let bulk_schema =
        serde_json::to_value(schemars::schema_for!(BulkProviderKind)).expect("schema");
    assert_eq!(bulk_schema["enum"], json!(bulk));

    let description = <ListProviders as crate::Operation>::SPEC
        .mcp
        .face()
        .expect("the list tool is exposed")
        .description
        .get();
    assert!(
        description.contains(
            "`kind` is one of `indexer`, `indexer_proxy`, `application`, `download_client` or `notification`."
        ),
        "{description}"
    );
}
