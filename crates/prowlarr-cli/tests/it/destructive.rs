//! The confirmation gate destructive commands pass before any request.

use std::process::ExitCode;

use prowlarr_core::Method;

use crate::common::{Prowlarr, Run};

/// What a run wrote, and the method and path of every request it sent.
struct Sent {
    run: Run,
    sent: Vec<(String, String)>,
}

impl std::ops::Deref for Sent {
    type Target = Run;

    fn deref(&self) -> &Run {
        &self.run
    }
}

impl Sent {
    fn sent(&self) -> Vec<(String, String)> {
        self.sent.clone()
    }
}

/// Runs `argv` against a Prowlarr that accepts deleting indexer 7, with
/// `answer` on stdin, which is a terminal when `is_terminal`.
fn run(argv: &[&str], answer: &str, is_terminal: bool) -> Sent {
    let server = Prowlarr::new();
    server.on(Method::DELETE, "/api/v1/indexer/7").empty(200);
    let mut command = server.bare_command();
    command.args(argv).write_stdin(answer);
    if is_terminal {
        command.terminal();
    }
    let run = command.assert();
    Sent {
        run,
        sent: server.sent(),
    }
}

const PROMPT: &str = "prowlarr: about to delete Prowlarr indexer 7. Proceed? [y/N] ";

#[test]
fn a_destructive_command_without_a_terminal_refuses_and_sends_nothing() {
    let run = run(&["indexers", "delete", "7"], "y\n", false);

    assert_eq!(run.code, ExitCode::from(2));
    assert_eq!(
        run.err,
        "prowlarr: indexers delete is destructive; pass --yes to run it non-interactively\n"
    );
    assert_eq!(run.sent(), []);
}

#[test]
fn yes_runs_a_destructive_command_without_asking() {
    for flag in ["--yes", "-y"] {
        let run = run(&[flag, "indexers", "delete", "7"], "", false);

        assert_eq!(run.code, ExitCode::SUCCESS, "{flag}: {}", run.err);
        assert!(!run.err.contains("Proceed?"), "{flag}: {}", run.err);
        assert_eq!(
            run.sent(),
            [("DELETE".to_owned(), "/api/v1/indexer/7".to_owned())],
            "{flag}"
        );
    }
}

#[test]
fn declining_at_the_terminal_prompt_aborts_and_sends_nothing() {
    for answer in ["n\n", "\n", "nope\n", ""] {
        let run = run(&["indexers", "delete", "7"], answer, true);

        assert_eq!(run.code, ExitCode::FAILURE, "{answer:?}");
        assert_eq!(
            run.err,
            format!("{PROMPT}prowlarr: aborted; nothing was sent\n"),
            "{answer:?}"
        );
        assert_eq!(run.sent(), [], "{answer:?}");
    }
}

#[test]
fn accepting_at_the_terminal_prompt_sends_the_request() {
    for answer in ["y\n", "Y\n", "yes\n", "YES\n"] {
        let run = run(&["indexers", "delete", "7"], answer, true);

        assert_eq!(run.code, ExitCode::SUCCESS, "{answer:?}: {}", run.err);
        assert_eq!(run.err, PROMPT, "{answer:?}");
        assert_eq!(
            run.sent(),
            [("DELETE".to_owned(), "/api/v1/indexer/7".to_owned())],
            "{answer:?}"
        );
    }
}

#[test]
fn a_command_that_is_not_destructive_never_asks() {
    let run = run(&["indexers", "get", "7"], "", true);

    assert!(!run.err.contains("Proceed?"), "{}", run.err);
    assert_eq!(
        run.sent(),
        [("GET".to_owned(), "/api/v1/indexer/7".to_owned())]
    );
}

#[test]
fn a_bulk_delete_prompt_names_the_ids_from_its_body() {
    let mut body = tempfile::NamedTempFile::new().unwrap();
    std::io::Write::write_all(&mut body, br#"{"ids": [8, 6]}"#).unwrap();

    let run = run(
        &["indexers", "bulk-delete", body.path().to_str().unwrap()],
        "n\n",
        true,
    );

    assert_eq!(run.code, ExitCode::FAILURE);
    assert_eq!(
        run.err,
        "prowlarr: about to bulk delete Prowlarr indexers 8, 6. Proceed? [y/N] \
         prowlarr: aborted; nothing was sent\n"
    );
    assert_eq!(run.sent(), []);
}

#[test]
fn every_destructive_prompt_names_its_action_and_target() {
    for (argv, action) in [
        (
            &["app-profiles", "delete", "4"][..],
            "delete Prowlarr app profile 4",
        ),
        (
            &["commands", "run", "check-health"][..],
            "run Prowlarr command CheckHealth",
        ),
        (&["system", "restart"][..], "restart Prowlarr system"),
    ] {
        let run = run(argv, "no\n", true);

        assert_eq!(
            run.err,
            format!(
                "prowlarr: about to {action}. Proceed? [y/N] prowlarr: aborted; nothing was sent\n"
            ),
            "{argv:?}"
        );
        assert_eq!(run.sent(), [], "{argv:?}");
    }
}

#[test]
fn a_bulk_delete_body_on_stdin_without_yes_refuses_and_sends_nothing() {
    let run = run(
        &["indexers", "bulk-delete", "-"],
        r#"{"ids": [8, 6]}"#,
        false,
    );

    assert_eq!(run.code, ExitCode::from(2));
    assert_eq!(
        run.err,
        "prowlarr: indexers bulk-delete is destructive; pass --yes to run it non-interactively\n"
    );
    assert_eq!(run.sent(), []);
}
