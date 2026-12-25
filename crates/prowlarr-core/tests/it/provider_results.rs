//! Exercises provider validation and action result decoding.

#![expect(
    clippy::unwrap_used,
    reason = "a value that fails to serialize or parse must fail the test"
)]

use prowlarr_core::client::{
    ProviderActionResult as ClientProviderActionResult,
    ProviderTestAllResult as ClientProviderTestAllResult,
    ProviderTestResult as ClientProviderTestResult,
    ProviderValidationFailure as ClientProviderValidationFailure,
};
use prowlarr_core::models::{IndexerId, UnknownFields};
use prowlarr_core::{
    ProviderActionResult, ProviderTestAllResult, ProviderTestResult, ProviderValidationFailure,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn deserialize<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn assert_response_contract<T>()
where
    T: Clone + std::fmt::Debug + PartialEq + Serialize + DeserializeOwned,
{
}

#[test]
fn validation_failure_keeps_every_property_and_hides_the_values_from_debug() {
    let sent = json!({
        "propertyName": "sentinel-provider-secret",
        "errorMessage": "rejected sentinel-provider-secret",
        "attemptedValue": "sentinel-provider-secret",
        "severity": "error",
        "isWarning": false
    });
    let failure: ProviderValidationFailure = deserialize(sent.clone());

    assert_eq!(failure.property_name, "sentinel-provider-secret");
    assert_eq!(failure.error_message, "rejected sentinel-provider-secret");
    assert_eq!(serde_json::to_value(&failure).unwrap(), sent);
    assert_eq!(
        format!("{failure:?}"),
        "ProviderValidationFailure { property_name: \"********\", \
         error_message: \"********\", extra: {\"attemptedValue\": \"********\", \
         \"isWarning\": \"********\", \"severity\": \"********\"} }"
    );
}

#[test]
fn test_all_result_decodes_typed_positive_id_and_failures() {
    let result: ProviderTestAllResult<IndexerId> = deserialize(json!({
        "id": 7,
        "isValid": false,
        "validationFailures": [{
            "propertyName": "BaseUrl",
            "errorMessage": "is unreachable"
        }]
    }));

    assert_eq!(result.id, IndexerId::new(7).unwrap());
    assert!(!result.is_valid);
    assert_eq!(result.failures[0].property_name, "BaseUrl");
}

#[test]
fn provider_action_result_preserves_value_but_redacts_debug() {
    let result: ProviderActionResult = deserialize(json!({
        "apiKey": "sentinel-provider-secret",
        "count": 2
    }));

    assert_eq!(result.as_value()["count"], 2);
    assert_eq!(
        result.clone().into_value()["apiKey"],
        "sentinel-provider-secret"
    );
    assert!(!format!("{result:?}").contains("sentinel-provider-secret"));
}

#[test]
fn individual_test_result_serializes_as_typed_outcome() {
    assert_response_contract::<ClientProviderActionResult>();
    assert_response_contract::<ClientProviderValidationFailure>();
    assert_response_contract::<ClientProviderTestResult>();
    assert_response_contract::<ClientProviderTestAllResult<IndexerId>>();
    assert_response_contract::<ProviderActionResult>();
    assert_response_contract::<ProviderValidationFailure>();
    assert_response_contract::<ProviderTestResult>();
    assert_response_contract::<ProviderTestAllResult<IndexerId>>();

    let result = ProviderTestResult {
        is_valid: false,
        failures: vec![ProviderValidationFailure {
            property_name: "Name".to_string(),
            error_message: "is required".to_string(),
            extra: UnknownFields::default(),
        }],
    };

    assert_eq!(
        serde_json::to_value(result).unwrap(),
        json!({
            "isValid": false,
            "validationFailures": [{
                "propertyName": "Name",
                "errorMessage": "is required"
            }]
        })
    );
}

#[test]
fn selected_provider_debug_redacts_secret_fields_without_mutating_exact_values() {
    use prowlarr_core::models::{
        Application, DownloadClient, Indexer, IndexerProxy, Notification, PrivacyLevel,
        ProviderField,
    };

    let secret_field = ProviderField {
        privacy: Some(PrivacyLevel::ApiKey),
        value: Some(json!("sentinel-provider-secret")),
        ..ProviderField::default()
    };
    let indexer = Indexer {
        fields: Some(vec![secret_field.clone()]),
        ..Indexer::default()
    };
    let proxy = IndexerProxy {
        fields: Some(vec![secret_field.clone()]),
        ..IndexerProxy::default()
    };
    let download_client = DownloadClient {
        fields: Some(vec![secret_field.clone()]),
        ..DownloadClient::default()
    };
    let notification = Notification {
        fields: Some(vec![secret_field.clone()]),
        ..Notification::default()
    };
    let application = Application {
        fields: Some(vec![secret_field.clone()]),
        ..Application::default()
    };

    for debug in [
        format!("{indexer:?}"),
        format!("{proxy:?}"),
        format!("{download_client:?}"),
        format!("{notification:?}"),
        format!("{application:?}"),
        format!("{secret_field:?}"),
    ] {
        assert!(!debug.contains("sentinel-provider-secret"));
        assert!(debug.contains("********"));
    }

    let plain_field = ProviderField {
        privacy: Some(PrivacyLevel::Normal),
        value: Some(json!("visible-provider-value")),
        ..ProviderField::default()
    };
    let plain_debug = format!("{plain_field:?}");
    assert!(
        !plain_debug.contains("visible-provider-value"),
        "{plain_debug}"
    );

    for value in [
        &indexer.fields,
        &download_client.fields,
        &notification.fields,
    ] {
        assert_eq!(
            value.as_ref().unwrap()[0].value.as_ref().unwrap(),
            &json!("sentinel-provider-secret")
        );
    }
}
