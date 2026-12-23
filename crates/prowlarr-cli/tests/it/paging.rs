//! `--page` and `--page-size` on paged reads.

use std::process::ExitCode;

use prowlarr_core::Method;
use serde_json::json;

use crate::common::{Prowlarr, Run};

/// What a run wrote, and the query pairs of every request it sent.
struct Paged {
    run: Run,
    queries: Vec<Vec<(String, String)>>,
}

fn run(argv: &[&str]) -> Paged {
    let server = Prowlarr::new();
    let page = json!({"page": 1, "pageSize": 50, "totalRecords": 0, "records": []});
    for route in ["/api/v1/history", "/api/v1/log"] {
        server.on(Method::GET, route).json(200, &page);
    }
    let run = server.bare_command().args(argv).assert();
    let queries = server
        .requests()
        .into_iter()
        .map(|request| request.query)
        .collect();
    Paged { run, queries }
}

fn pairs(pairs: &[(&str, &str)]) -> Vec<Vec<(String, String)>> {
    vec![
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
    ]
}

#[test]
fn a_paged_read_asks_for_50_records_by_default() {
    for group in ["history", "logs"] {
        let run = run(&["-o", "json", group, "list"]);

        assert_eq!(run.run.code, ExitCode::SUCCESS, "{group}: {}", run.run.err);
        assert_eq!(run.queries, pairs(&[("pageSize", "50")]), "{group}");
    }
}

#[test]
fn page_and_page_size_are_sent_as_given() {
    let run = run(&["history", "list", "--page", "3", "--page-size", "1000"]);

    assert_eq!(run.run.code, ExitCode::SUCCESS, "{}", run.run.err);
    assert_eq!(run.queries, pairs(&[("page", "3"), ("pageSize", "1000")]));
}

#[test]
fn an_out_of_range_page_or_page_size_is_a_usage_error_with_no_request() {
    for flags in [
        ["--page-size", "1001"],
        ["--page-size", "0"],
        ["--page", "0"],
    ] {
        for group in ["history", "logs"] {
            let mut argv = vec![group, "list"];
            argv.extend(flags);
            let run = run(&argv);

            assert_eq!(run.run.code, ExitCode::from(2), "{argv:?}");
            assert!(
                run.run.err.starts_with("error: "),
                "{argv:?}: {}",
                run.run.err
            );
            assert_eq!(run.run.out, "", "{argv:?}");
            assert_eq!(run.queries, Vec::<Vec<(String, String)>>::new(), "{argv:?}");
        }
    }
}
