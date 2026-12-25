//! Unit tests for the sync-check core on model literals.

use serde_json::json;

use super::{ApplicationSyncCheck, ApplicationSyncEntry, IndexerSummary, TagSummary, build};
use crate::Error;
use crate::models::{
    Application, ApplicationId, ApplicationSyncLevel, Indexer, IndexerId, ProviderTestAllResult,
    ProviderTestResult, ProviderValidationFailure, TagDetails, TagId, UnknownFields,
};

const SECRET: &str = "sentinel-application-secret";

fn application_id(value: i32) -> ApplicationId {
    ApplicationId::new(value).unwrap()
}

#[test]
fn a_test_failure_message_is_reported_as_prowlarr_sent_it() {
    let applications = vec![Application {
        id: Some(application_id(2)),
        name: Some("Radarr".to_string()),
        ..Default::default()
    }];
    let results = vec![ProviderTestAllResult {
        id: application_id(2),
        is_valid: false,
        failures: vec![
            ProviderValidationFailure {
                property_name: "Host".to_string(),
                error_message: format!(
                    "request to https://radarr.invalid/api?apikey={SECRET} failed"
                ),
                extra: UnknownFields::default(),
            },
            ProviderValidationFailure {
                property_name: "BaseUrl".to_string(),
                error_message: format!("cannot reach https://operator:{SECRET}@radarr.invalid/"),
                extra: UnknownFields::default(),
            },
        ],
        extra: UnknownFields::default(),
    }];

    let report = build(applications, Vec::new(), Vec::new(), results).unwrap();
    let value = serde_json::to_value(&report).unwrap();

    let failures = &value["applications"][0]["test"]["validationFailures"];
    assert_eq!(
        failures[0]["errorMessage"],
        format!("request to https://radarr.invalid/api?apikey={SECRET} failed")
    );
    assert_eq!(
        failures[1]["errorMessage"],
        format!("cannot reach https://operator:{SECRET}@radarr.invalid/")
    );
}

fn indexer_id(value: i32) -> IndexerId {
    IndexerId::new(value).unwrap()
}

fn tag_id(value: i32) -> TagId {
    TagId::new(value).unwrap()
}

fn application(
    id: i32,
    name: &str,
    sync_level: Option<ApplicationSyncLevel>,
    tags: &[i32],
) -> Application {
    Application {
        id: Some(application_id(id)),
        name: Some(name.to_string()),
        implementation: Some("Sonarr".to_string()),
        tags: Some(tags.iter().copied().map(tag_id).collect()),
        sync_level,
        ..Default::default()
    }
}

fn indexer(id: i32, enable: Option<bool>, tags: Option<&[i32]>) -> Indexer {
    Indexer {
        id: Some(indexer_id(id)),
        name: Some(format!("Indexer {id}")),
        enable,
        tags: tags.map(|tags| tags.iter().copied().map(tag_id).collect()),
        ..Default::default()
    }
}

fn summary(id: i32) -> IndexerSummary {
    IndexerSummary {
        id: indexer_id(id),
        name: Some(format!("Indexer {id}")),
    }
}

fn valid(id: i32) -> ProviderTestAllResult<ApplicationId> {
    ProviderTestAllResult {
        id: application_id(id),
        is_valid: true,
        failures: Vec::new(),
        extra: UnknownFields::default(),
    }
}

/// Indexers 10, 11, 14 and 15 are enabled; 12 and 13 are not.
fn configured_indexers() -> Vec<Indexer> {
    vec![
        indexer(10, Some(true), Some(&[7])),
        indexer(11, Some(true), Some(&[])),
        indexer(12, Some(false), Some(&[7])),
        indexer(13, None, Some(&[7])),
        indexer(14, Some(true), None),
        indexer(15, Some(true), Some(&[7, 8])),
    ]
}

#[test]
fn eligibility_follows_sync_level_and_shared_tags_over_enabled_indexers() {
    for (sync_level, tags, expected) in [
        (
            Some(ApplicationSyncLevel::FullSync),
            &[][..],
            &[10, 11, 14, 15][..],
        ),
        (Some(ApplicationSyncLevel::AddOnly), &[], &[10, 11, 14, 15]),
        (Some(ApplicationSyncLevel::FullSync), &[7], &[10, 15]),
        (Some(ApplicationSyncLevel::AddOnly), &[8, 9], &[15]),
        (Some(ApplicationSyncLevel::FullSync), &[9], &[]),
        (Some(ApplicationSyncLevel::Disabled), &[], &[]),
        (Some(ApplicationSyncLevel::Disabled), &[7], &[]),
        (None, &[], &[]),
        (
            Some(ApplicationSyncLevel::Other("mirror".to_string())),
            &[],
            &[],
        ),
    ] {
        let label = format!("{sync_level:?} {tags:?}");
        let report = build(
            vec![application(1, "Sonarr", sync_level, tags)],
            configured_indexers(),
            Vec::new(),
            Vec::new(),
        )
        .unwrap();

        let [entry] = report.applications.as_slice() else {
            panic!("{label}: expected one entry");
        };
        assert_eq!(
            entry.eligible_indexers,
            expected.iter().copied().map(summary).collect::<Vec<_>>(),
            "{label}"
        );
    }
}

#[test]
fn enabled_indexers_no_application_is_eligible_for_are_unsynced() {
    for (applications, expected) in [
        (Vec::new(), &[10, 11, 14, 15][..]),
        (
            vec![
                application(2, "Radarr", Some(ApplicationSyncLevel::AddOnly), &[7]),
                application(3, "Lidarr", Some(ApplicationSyncLevel::Disabled), &[]),
            ],
            &[11, 14],
        ),
        (
            vec![
                application(2, "Radarr", Some(ApplicationSyncLevel::AddOnly), &[7]),
                application(4, "Readarr", Some(ApplicationSyncLevel::FullSync), &[]),
            ],
            &[],
        ),
        (
            vec![application(
                3,
                "Lidarr",
                Some(ApplicationSyncLevel::Disabled),
                &[],
            )],
            &[10, 11, 14, 15],
        ),
    ] {
        let label = applications
            .iter()
            .map(|application| application.name.clone())
            .collect::<Vec<_>>();
        let report = build(applications, configured_indexers(), Vec::new(), Vec::new()).unwrap();

        assert_eq!(
            report.unsynced_indexers,
            expected.iter().copied().map(summary).collect::<Vec<_>>(),
            "{label:?}"
        );
    }
}

/// Tag 7 labelled, tag 8 unlabelled, and a labelled tag without an id.
fn labelled_tags() -> Vec<TagDetails> {
    vec![
        TagDetails {
            id: Some(tag_id(7)),
            label: Some("movies".to_string()),
            ..Default::default()
        },
        TagDetails {
            id: Some(tag_id(8)),
            label: None,
            ..Default::default()
        },
        TagDetails {
            id: None,
            label: Some("orphan".to_string()),
            ..Default::default()
        },
    ]
}

fn tag_summary(id: i32, label: Option<&str>) -> TagSummary {
    TagSummary {
        id: tag_id(id),
        label: label.map(str::to_string),
    }
}

fn connection_failure() -> ProviderValidationFailure {
    ProviderValidationFailure {
        property_name: "BaseUrl".to_string(),
        error_message: "Unable to connect to Radarr".to_string(),
        extra: UnknownFields::default(),
    }
}

#[test]
fn each_application_keeps_prowlarr_order_with_its_tag_labels_and_test() {
    let tags = labelled_tags();
    let failing = ProviderTestAllResult {
        id: application_id(2),
        is_valid: false,
        failures: vec![connection_failure()],
        extra: UnknownFields::default(),
    };

    let report = build(
        vec![
            application(2, "Radarr", Some(ApplicationSyncLevel::AddOnly), &[9, 7, 8]),
            application(1, "Sonarr", Some(ApplicationSyncLevel::FullSync), &[]),
            application(3, "Lidarr", Some(ApplicationSyncLevel::Disabled), &[]),
        ],
        vec![indexer(10, Some(true), Some(&[7]))],
        tags,
        vec![valid(1), failing, valid(4)],
    )
    .unwrap();

    assert_eq!(
        report,
        ApplicationSyncCheck {
            applications: vec![
                ApplicationSyncEntry {
                    id: application_id(2),
                    name: Some("Radarr".to_string()),
                    implementation: Some("Sonarr".to_string()),
                    sync_level: Some(ApplicationSyncLevel::AddOnly),
                    tags: vec![
                        tag_summary(9, None),
                        tag_summary(7, Some("movies")),
                        tag_summary(8, None),
                    ],
                    test: Some(ProviderTestResult {
                        is_valid: false,
                        failures: vec![connection_failure()],
                    }),
                    eligible_indexers: vec![summary(10)],
                },
                ApplicationSyncEntry {
                    id: application_id(1),
                    name: Some("Sonarr".to_string()),
                    implementation: Some("Sonarr".to_string()),
                    sync_level: Some(ApplicationSyncLevel::FullSync),
                    tags: Vec::new(),
                    test: Some(ProviderTestResult {
                        is_valid: true,
                        failures: Vec::new(),
                    }),
                    eligible_indexers: vec![summary(10)],
                },
                ApplicationSyncEntry {
                    id: application_id(3),
                    name: Some("Lidarr".to_string()),
                    implementation: Some("Sonarr".to_string()),
                    sync_level: Some(ApplicationSyncLevel::Disabled),
                    tags: Vec::new(),
                    test: None,
                    eligible_indexers: Vec::new(),
                },
            ],
            unsynced_indexers: Vec::new(),
        }
    );
}

#[test]
fn an_application_or_enabled_indexer_with_a_zero_or_absent_id_is_rejected() {
    for (applications, indexers, expected) in [
        (
            json!([{"id": 0, "name": "Sonarr"}]),
            json!([]),
            Some("Prowlarr listed an application without an id"),
        ),
        (
            json!([{"name": "Sonarr"}]),
            json!([]),
            Some("Prowlarr listed an application without an id"),
        ),
        (
            json!([]),
            json!([{"id": 0, "enable": true}]),
            Some("Prowlarr listed an indexer without an id"),
        ),
        (
            json!([]),
            json!([{"enable": true}]),
            Some("Prowlarr listed an indexer without an id"),
        ),
        (json!([]), json!([{"id": 0, "enable": false}]), None),
        (json!([]), json!([{"id": 0}]), None),
    ] {
        let label = format!("{applications} {indexers}");
        let applications: Vec<Application> = serde_json::from_value(applications).unwrap();
        let indexers: Vec<Indexer> = serde_json::from_value(indexers).unwrap();

        let result = build(applications, indexers, Vec::new(), Vec::new());

        match expected {
            Some(expected) => assert!(
                matches!(
                    &result,
                    Err(Error::Api(api)) if api.message() == expected
                ),
                "{label}: {result:?}"
            ),
            None => assert!(
                result.is_ok_and(|report| report.unsynced_indexers.is_empty()),
                "{label}"
            ),
        }
    }
}
