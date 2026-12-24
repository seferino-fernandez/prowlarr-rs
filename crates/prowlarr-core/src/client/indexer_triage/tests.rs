//! Unit tests for the indexer triage core on model literals.

use jiff::Timestamp;

use super::{
    IndexerTriageEntry, IndexerTriageQuery, IndexerVerdict, Window, evaluate, history_target,
};
use crate::Error;
use crate::models::{Health, Indexer, IndexerId, IndexerStatistics, IndexerStatus};

const NOW: &str = "2026-07-17T12:00:00Z";
const DAY_BEFORE: &str = "2026-07-16T12:00:00Z";

fn utc(value: &str) -> Timestamp {
    value.parse().unwrap()
}

fn indexer_id(value: i32) -> IndexerId {
    IndexerId::new(value).unwrap()
}

fn indexer(id: Option<i32>, name: Option<&str>, enable: Option<bool>) -> Indexer {
    Indexer {
        id: id.map(indexer_id),
        name: name.map(str::to_string),
        enable,
        ..Default::default()
    }
}

fn status(id: Option<i32>, disabled_till: Option<&str>, failure: Option<&str>) -> IndexerStatus {
    IndexerStatus {
        indexer_id: id.map(|id| indexer_id(id).into()),
        disabled_till: disabled_till.map(utc),
        most_recent_failure: failure.map(utc),
        ..Default::default()
    }
}

/// Builds a statistics row from `[queries, failed queries, grabs, failed grabs]`.
fn statistics(
    id: i32,
    [queries, failed_queries, grabs, failed_grabs]: [i32; 4],
) -> IndexerStatistics {
    IndexerStatistics {
        indexer_id: Some(indexer_id(id).into()),
        average_response_time: Some(420),
        number_of_queries: Some(queries),
        number_of_failed_queries: Some(failed_queries),
        number_of_grabs: Some(grabs),
        number_of_failed_grabs: Some(failed_grabs),
        ..Default::default()
    }
}

fn default_window() -> Window {
    IndexerTriageQuery::new(utc(NOW)).window().unwrap()
}

fn health(source: Option<&str>) -> Health {
    Health {
        source: source.map(str::to_string),
        message: Some(format!("from {source:?}")),
        ..Default::default()
    }
}

struct VerdictCase {
    name: &'static str,
    enable: Option<bool>,
    /// `(disabled_till, most_recent_failure)` of the indexer's status row.
    status: Option<(Option<&'static str>, Option<&'static str>)>,
    statistics: Option<[i32; 4]>,
    verdict: IndexerVerdict,
    reasons: &'static [&'static str],
}

const VERDICT_CASES: &[VerdictCase] = &[
    VerdictCase {
        name: "an absent enabled flag counts as not enabled",
        enable: None,
        status: None,
        statistics: None,
        verdict: IndexerVerdict::Disabled,
        reasons: &["indexer is not enabled"],
    },
    VerdictCase {
        name: "not enabled wins over backoff and failures",
        enable: Some(false),
        status: Some((Some("2026-07-17T20:00:00Z"), Some("2026-07-17T10:00:00Z"))),
        statistics: Some([9, 3, 1, 1]),
        verdict: IndexerVerdict::Disabled,
        reasons: &["indexer is not enabled"],
    },
    VerdictCase {
        name: "backoff ending after now is failing",
        enable: Some(true),
        status: Some((Some("2026-07-17T18:00:00Z"), Some("2026-07-17T11:30:00Z"))),
        statistics: Some([9, 3, 0, 0]),
        verdict: IndexerVerdict::Failing,
        reasons: &["in backoff until 2026-07-17T18:00:00Z"],
    },
    VerdictCase {
        name: "backoff ending exactly now is not failing",
        enable: Some(true),
        status: Some((Some(NOW), None)),
        statistics: None,
        verdict: IndexerVerdict::Healthy,
        reasons: &["no failures recorded in the window"],
    },
    VerdictCase {
        name: "backoff ended but the last failure is inside the window",
        enable: Some(true),
        status: Some((Some("2026-07-17T10:00:00Z"), Some("2026-07-17T09:55:00Z"))),
        statistics: None,
        verdict: IndexerVerdict::Degraded,
        reasons: &["most recent failure at 2026-07-17T09:55:00Z is inside the window"],
    },
    VerdictCase {
        name: "one failed query is singular",
        enable: Some(true),
        status: None,
        statistics: Some([12, 1, 2, 0]),
        verdict: IndexerVerdict::Degraded,
        reasons: &["1 failed query in the window"],
    },
    VerdictCase {
        name: "two failed grabs are plural",
        enable: Some(true),
        status: None,
        statistics: Some([5, 0, 2, 2]),
        verdict: IndexerVerdict::Degraded,
        reasons: &["2 failed grabs in the window"],
    },
    VerdictCase {
        name: "reasons list queries, then grabs, then the last failure",
        enable: Some(true),
        status: Some((None, Some("2026-07-17T11:00:00Z"))),
        statistics: Some([9, 3, 4, 1]),
        verdict: IndexerVerdict::Degraded,
        reasons: &[
            "3 failed queries in the window",
            "1 failed grab in the window",
            "most recent failure at 2026-07-17T11:00:00Z is inside the window",
        ],
    },
    VerdictCase {
        name: "a failure at the window start is inside it",
        enable: Some(true),
        status: Some((None, Some(DAY_BEFORE))),
        statistics: None,
        verdict: IndexerVerdict::Degraded,
        reasons: &["most recent failure at 2026-07-16T12:00:00Z is inside the window"],
    },
    VerdictCase {
        name: "a failure at the window end is inside it",
        enable: Some(true),
        status: Some((None, Some(NOW))),
        statistics: None,
        verdict: IndexerVerdict::Degraded,
        reasons: &["most recent failure at 2026-07-17T12:00:00Z is inside the window"],
    },
    VerdictCase {
        name: "backoff and last failure before the window are healthy",
        enable: Some(true),
        status: Some((Some("2026-07-16T08:00:00Z"), Some("2026-07-16T07:55:00Z"))),
        statistics: Some([5, 0, 1, 0]),
        verdict: IndexerVerdict::Healthy,
        reasons: &["no failures recorded in the window"],
    },
    VerdictCase {
        name: "zero and negative failure counts are no reason",
        enable: Some(true),
        status: None,
        statistics: Some([0, -1, 0, -1]),
        verdict: IndexerVerdict::Healthy,
        reasons: &["no failures recorded in the window"],
    },
    VerdictCase {
        name: "no status and no statistics row are healthy",
        enable: Some(true),
        status: None,
        statistics: None,
        verdict: IndexerVerdict::Healthy,
        reasons: &["no failures recorded in the window"],
    },
];

#[test]
fn each_verdict_follows_the_first_rule_that_matches() {
    for case in VERDICT_CASES {
        let statuses = case
            .status
            .map(|(till, failure)| status(Some(1), till, failure))
            .into_iter()
            .collect::<Vec<_>>();
        let rows = case
            .statistics
            .map(|counts| statistics(1, counts))
            .into_iter()
            .collect::<Vec<_>>();

        let report = evaluate(
            default_window(),
            &[indexer(Some(1), Some(case.name), case.enable)],
            &statuses,
            &rows,
            Vec::new(),
        );

        let [entry] = report.indexers.as_slice() else {
            panic!("{}: expected one entry", case.name);
        };
        assert_eq!(entry.verdict, case.verdict, "{}", case.name);
        assert_eq!(entry.reasons, case.reasons, "{}", case.name);
        assert_eq!(entry.enabled, case.enable == Some(true), "{}", case.name);
    }
}

#[test]
fn backoff_is_judged_against_now_and_failures_against_the_window() {
    let window = IndexerTriageQuery::new(utc(NOW))
        .end_date(utc("2026-07-17T06:00:00Z"))
        .window()
        .unwrap();

    let report = evaluate(
        window,
        &[indexer(Some(1), Some("Echo"), Some(true))],
        &[status(
            Some(1),
            Some("2026-07-17T10:00:00Z"),
            Some("2026-07-17T09:00:00Z"),
        )],
        &[],
        Vec::new(),
    );

    let [echo] = report.indexers.as_slice() else {
        panic!("expected one entry");
    };
    assert_eq!(echo.verdict, IndexerVerdict::Healthy);
    assert_eq!(echo.reasons, ["no failures recorded in the window"]);
}

#[test]
fn an_entry_carries_its_own_status_and_statistics_as_evidence() {
    let report = evaluate(
        default_window(),
        &[indexer(Some(4), Some("Delta"), Some(true))],
        &[
            status(Some(3), Some("2026-07-17T18:00:00Z"), None),
            status(
                Some(4),
                Some("2026-07-17T08:00:00Z"),
                Some("2026-07-16T07:55:00Z"),
            ),
        ],
        &[statistics(3, [1, 1, 1, 1]), statistics(4, [9, 3, 0, 0])],
        Vec::new(),
    );

    assert_eq!(
        report.indexers,
        [IndexerTriageEntry {
            id: Some(indexer_id(4)),
            name: Some("Delta".to_string()),
            enabled: true,
            verdict: IndexerVerdict::Degraded,
            reasons: vec!["3 failed queries in the window".to_string()],
            disabled_till: Some(utc("2026-07-17T08:00:00Z")),
            most_recent_failure: Some(utc("2026-07-16T07:55:00Z")),
            queries: Some(9),
            failed_queries: Some(3),
            grabs: Some(0),
            failed_grabs: Some(0),
            average_response_time: Some(420),
            recent_history: Vec::new(),
        }]
    );
}

#[test]
fn an_indexer_without_an_id_matches_no_status_or_statistics_row() {
    let unnamed_row = IndexerStatistics {
        number_of_failed_queries: Some(5),
        ..Default::default()
    };

    let report = evaluate(
        default_window(),
        &[indexer(None, Some("Golf"), Some(true))],
        &[status(None, Some("2026-07-17T18:00:00Z"), Some(NOW))],
        &[unnamed_row],
        Vec::new(),
    );

    let [golf] = report.indexers.as_slice() else {
        panic!("expected one entry");
    };
    assert_eq!(golf.verdict, IndexerVerdict::Healthy);
    assert_eq!(golf.disabled_till, None);
    assert_eq!(golf.most_recent_failure, None);
    assert_eq!(golf.failed_queries, None);
}

#[test]
fn entries_are_ordered_by_case_insensitive_name_then_name_then_id() {
    let configured = [
        indexer(Some(5), Some("bravo"), Some(true)),
        indexer(Some(4), Some("Alpha"), Some(true)),
        indexer(Some(3), Some("alpha"), Some(true)),
        indexer(Some(2), Some("alpha"), Some(true)),
        indexer(None, None, Some(true)),
        indexer(Some(7), Some("Charlie"), Some(true)),
        indexer(None, Some("alpha"), Some(true)),
        indexer(Some(6), Some(""), Some(true)),
        indexer(None, Some("alpha"), Some(false)),
    ];

    let report = evaluate(default_window(), &configured, &[], &[], Vec::new());

    let order = report
        .indexers
        .iter()
        .map(|entry| {
            (
                entry.id.map(IndexerId::get),
                entry.name.as_deref(),
                entry.enabled,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        order,
        [
            (None, None, true),
            (Some(6), Some(""), true),
            (Some(4), Some("Alpha"), true),
            (None, Some("alpha"), true),
            (None, Some("alpha"), false),
            (Some(2), Some("alpha"), true),
            (Some(3), Some("alpha"), true),
            (Some(5), Some("bravo"), true),
            (Some(7), Some("Charlie"), true),
        ]
    );
}

#[test]
fn full_ties_keep_the_configured_order() {
    for enabled_first in [true, false] {
        let configured = [
            indexer(None, Some("alpha"), Some(enabled_first)),
            indexer(None, Some("alpha"), Some(!enabled_first)),
        ];

        let report = evaluate(default_window(), &configured, &[], &[], Vec::new());

        let enabled = report
            .indexers
            .iter()
            .map(|entry| entry.enabled)
            .collect::<Vec<_>>();
        assert_eq!(enabled, [enabled_first, !enabled_first]);
    }
}

#[test]
fn the_report_carries_the_window_and_no_history() {
    let report = evaluate(
        default_window(),
        &[
            indexer(Some(1), Some("Alpha"), Some(true)),
            indexer(Some(2), Some("Bravo"), Some(false)),
        ],
        &[],
        &[],
        Vec::new(),
    );

    assert_eq!(report.evaluated_at, utc(NOW));
    assert_eq!(report.window_start, utc(DAY_BEFORE));
    assert_eq!(report.window_end, utc(NOW));
    assert!(
        report
            .indexers
            .iter()
            .all(|entry| entry.recent_history.is_empty())
    );
}

#[test]
fn only_indexer_related_health_checks_are_kept_in_order() {
    let checks = [
        Some("IndexerStatusCheck"),
        Some("UpdateCheck"),
        Some("OutdatedDefinitionCheck"),
        None,
        Some("IndexerLongTermStatusCheck"),
        Some("indexerStatusCheck"),
        Some("OutdatedDefinitionCheckExtra"),
    ]
    .map(health);

    let report = evaluate(default_window(), &[], &[], &[], checks.to_vec());

    let sources = report
        .health_checks
        .iter()
        .map(|check| check.source.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(
        sources,
        [
            Some("IndexerStatusCheck"),
            Some("OutdatedDefinitionCheck"),
            Some("IndexerLongTermStatusCheck"),
        ]
    );
}

#[test]
fn history_is_read_for_every_non_healthy_entry_with_an_id() {
    for (verdict, id, expected) in [
        (IndexerVerdict::Disabled, Some(1), Some(1)),
        (IndexerVerdict::Failing, Some(2), Some(2)),
        (IndexerVerdict::Degraded, Some(3), Some(3)),
        (IndexerVerdict::Healthy, Some(4), None),
        (IndexerVerdict::Disabled, None, None),
        (IndexerVerdict::Degraded, None, None),
    ] {
        let entry = IndexerTriageEntry {
            id: id.map(indexer_id),
            name: None,
            enabled: false,
            verdict,
            reasons: Vec::new(),
            disabled_till: None,
            most_recent_failure: None,
            queries: None,
            failed_queries: None,
            grabs: None,
            failed_grabs: None,
            average_response_time: None,
            recent_history: Vec::new(),
        };

        assert_eq!(
            history_target(&entry).map(IndexerId::get),
            expected,
            "{verdict:?} {id:?}"
        );
    }
}

#[test]
fn the_window_defaults_to_the_24_hours_before_its_end() {
    let now = utc(NOW);
    for (query, start, end) in [
        (IndexerTriageQuery::new(now), DAY_BEFORE, NOW),
        (
            IndexerTriageQuery::new(now).end_date(utc("2026-07-17T06:00:00Z")),
            "2026-07-16T06:00:00Z",
            "2026-07-17T06:00:00Z",
        ),
        (
            IndexerTriageQuery::new(now)
                .start_date(utc("2026-07-10T00:00:00Z"))
                .end_date(utc("2026-07-11T00:00:00Z")),
            "2026-07-10T00:00:00Z",
            "2026-07-11T00:00:00Z",
        ),
        (
            IndexerTriageQuery::new(now).start_date(utc("2026-07-17T09:00:00Z")),
            "2026-07-17T09:00:00Z",
            NOW,
        ),
        (
            IndexerTriageQuery::new(now)
                .start_date(utc("2026-07-17T09:00:00Z"))
                .end_date(utc("2026-07-17T09:00:00Z")),
            "2026-07-17T09:00:00Z",
            "2026-07-17T09:00:00Z",
        ),
    ] {
        assert_eq!(
            query.window().unwrap(),
            Window {
                now,
                start: utc(start),
                end: utc(end),
            },
            "{query:?}"
        );
    }
}

#[test]
fn a_window_that_cannot_be_built_names_its_field() {
    let now = utc(NOW);
    for (query, expected_field) in [
        (
            IndexerTriageQuery::new(now)
                .start_date(utc("2026-07-18T00:00:00Z"))
                .end_date(utc("2026-07-17T00:00:00Z")),
            "start_date",
        ),
        (
            IndexerTriageQuery::new(now).start_date(utc("2026-07-18T00:00:00Z")),
            "start_date",
        ),
        (
            IndexerTriageQuery::new(now).end_date(Timestamp::MIN),
            "end_date",
        ),
    ] {
        let error = query.window().unwrap_err();
        assert!(
            matches!(error, Error::InvalidInput { field, .. } if field == expected_field),
            "{query:?}: {error:?}"
        );
    }
}
