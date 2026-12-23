//! Every advertised tool has a body test: a test that calls it through
//! `tools/call` and checks what it sent and returned.
//!
//! Each group lists its tests in a `COVERAGE` table of `(tool name, test
//! fn)`. The fn reference makes each entry name a test that exists, and
//! [`every_listed_tool_has_a_body_test`] checks the tables against
//! `tools/list` in both directions.

use std::collections::BTreeSet;

use prowlarr_core::testing::InMemory;

use super::{applications, commands, history, indexers, logs, providers, releases, system, tags};
use crate::tools::test_support::{Client, list_tools, tools_for};

/// `(tool name, test fn)` pairs: the test calls that tool through the
/// harness and checks its request and result.
pub(super) type Coverage = &'static [(&'static str, fn())];

/// Every group's table.
const COVERAGE: &[Coverage] = &[
    applications::COVERAGE,
    commands::COVERAGE,
    history::COVERAGE,
    indexers::COVERAGE,
    logs::COVERAGE,
    providers::COVERAGE,
    releases::COVERAGE,
    system::COVERAGE,
    tags::COVERAGE,
];

#[tokio::test]
async fn every_listed_tool_has_a_body_test() {
    let listed: BTreeSet<String> = list_tools(&tools_for(&InMemory::new()), Client::Legacy)
        .await
        .into_iter()
        .map(|tool| tool.name.to_string())
        .collect();
    let covered: BTreeSet<&str> = COVERAGE
        .iter()
        .flat_map(|table| table.iter())
        .map(|(tool, _test)| *tool)
        .collect();

    let missing: Vec<&String> = listed
        .iter()
        .filter(|tool| !covered.contains(tool.as_str()))
        .collect();
    let unlisted: Vec<&&str> = covered
        .iter()
        .filter(|tool| !listed.contains(**tool))
        .collect();
    assert!(
        missing.is_empty(),
        "listed tools with no body test: {missing:?}"
    );
    assert!(
        unlisted.is_empty(),
        "body tests named for tools tools/list does not advertise: {unlisted:?}"
    );
}
