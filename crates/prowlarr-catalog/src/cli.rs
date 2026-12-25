//! The CLI face of an operation: its clap arguments, how they become the
//! operation's parameters, and how its output maps to an exit outcome.

use std::io::Read;

use prowlarr_core::models::{CommandOutcome, CommandStatus, Page, PageSize};
use prowlarr_core::redact::redact_text;
use serde_json::Value;

use crate::decode::describe;
use crate::{Failure, Operation};

/// An operation the `prowlarr` CLI exposes.
pub trait CliOperation: Operation<Params: 'static> {
    /// The leaf command's arguments.
    type Args: clap::Args + clap::FromArgMatches + Send + 'static;

    /// Rejects argument combinations clap cannot express, before any
    /// configuration is loaded or request sent.
    ///
    /// # Errors
    ///
    /// Returns the usage message to report as an argument conflict.
    fn check(_args: &Self::Args) -> Result<(), String> {
        Ok(())
    }

    /// Converts parsed arguments into parameters, reading any body from its
    /// file or from `stdin`, without configuration or network I/O.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Input`] when a body cannot be read or parsed.
    fn params(args: &Self::Args, stdin: &mut dyn Read) -> Result<Self::Params, Failure>;

    /// Classifies the output for the exit status.
    fn outcome(_args: &Self::Args, _output: &Value) -> Outcome {
        Outcome::Success
    }

    /// What the operation acts on, such as `7` or `8, 6`, for the
    /// confirmation prompt of a destructive operation; `None` when its title
    /// says it all.
    fn target(_params: &Self::Params) -> Option<String> {
        None
    }
}

/// Joins ids for [`CliOperation::target`].
///
/// # Examples
///
/// ```
/// use prowlarr_catalog::cli::id_list;
///
/// assert_eq!(id_list([7, 8, 6]), "7, 8, 6");
/// ```
#[must_use]
pub fn id_list(ids: impl IntoIterator<Item = impl std::fmt::Display>) -> String {
    ids.into_iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Command status to report after its data has been written.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The operation succeeded.
    Success,
    /// The operation completed and reported failure.
    Failed(String),
    /// The operation is queued, or has no known final outcome.
    Pending(String),
}

/// Most records one page of a paged read asks for.
pub const MAX_PAGE_SIZE: i32 = 1000;

/// `--page` and `--page-size`, shared by every paged read.
#[derive(Debug, clap::Args)]
pub struct PageArgs {
    /// One-based page number.
    #[arg(long)]
    pub page: Option<Page>,
    /// Number of records per page, from 1 through 1000.
    #[arg(long, default_value_t = PageSize::new_const::<50>())]
    pub page_size: PageSize<MAX_PAGE_SIZE>,
}

/// Arguments of a leaf command that takes none.
#[derive(Debug, clap::Args)]
pub struct NoArgs {}

/// A leaf command whose only argument is a complete JSON body.
#[derive(Debug, clap::Args)]
pub struct SourceArgs {
    /// JSON source path, or `-` for stdin.
    pub source: String,
}

/// Reads one complete JSON document from the file `source`, or from `stdin`
/// when `source` is `-`, then deserializes it into `T`.
///
/// # Errors
///
/// Returns [`Failure::Input`] naming the source and what is wrong where, but
/// never a value from the body, when it cannot be read or parsed.
pub fn read_json<T: serde::de::DeserializeOwned>(
    source: &str,
    stdin: &mut dyn Read,
) -> Result<T, Failure> {
    let (raw, named) = if source == "-" {
        let mut buffer = String::new();
        stdin
            .read_to_string(&mut buffer)
            .map_err(|error| Failure::Input(format!("reading JSON from stdin: {error}")))?;
        (buffer, "stdin".to_owned())
    } else {
        let raw = std::fs::read_to_string(source)
            .map_err(|error| Failure::Input(format!("reading JSON file '{source}': {error}")))?;
        (raw, format!("'{source}'"))
    };
    let invalid = |reason: &str| Failure::Input(format!("parsing JSON from {named}: {reason}"));
    let mut json = serde_json::Deserializer::from_str(&raw);
    let decoded = serde_path_to_error::deserialize(&mut json)
        .map_err(|error| invalid(&describe(&error, |_custom| "invalid value".to_string())))?;
    json.end().map_err(|error| invalid(&error.to_string()))?;
    Ok(decoded)
}

/// Classifies a command with [`CommandStatus::outcome`], reading the status
/// from its JSON output.
///
/// `label` names the work in the message; `timeout` is the wait in seconds, or
/// `None` when nothing waited for the command. A failed command's own message
/// is a diagnostic, so credentials in it are masked; the command's output keeps
/// it as sent.
#[must_use]
pub fn command_outcome(command: &Value, label: &str, timeout: Option<u64>) -> Outcome {
    let follow_up = command
        .get("id")
        .and_then(Value::as_i64)
        .map_or_else(String::new, |id| {
            format!("; check with prowlarr commands get {id}")
        });
    let timeout_label = if label == "command" {
        String::new()
    } else {
        format!("{label} ")
    };
    if let Some(status) = command.get("status").and_then(Value::as_str) {
        let Ok(parsed) = status.parse::<CommandStatus>();
        match parsed.outcome() {
            CommandOutcome::Succeeded => Outcome::Success,
            CommandOutcome::Failed => {
                let message = match command.get("message").and_then(Value::as_str) {
                    Some(message) if !message.is_empty() => {
                        format!("{label} {status}: {}", redact_text(message))
                    }
                    _ => format!("{label} {status}"),
                };
                Outcome::Failed(message)
            }
            CommandOutcome::Pending => Outcome::Pending(timeout.map_or_else(
                || format!("{timeout_label}{status}{follow_up}"),
                |timeout| format!("{timeout_label}still {status} after {timeout}s{follow_up}"),
            )),
        }
    } else {
        let has = if label == "command" { "" } else { "has " };
        let waited = timeout.map_or_else(String::new, |timeout| format!(" after {timeout}s"));
        Outcome::Pending(format!("{timeout_label}{has}no status{waited}{follow_up}"))
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, command_outcome, read_json};
    use prowlarr_core::models::{DownloadProtocol, Indexer, PrivacyLevel, ProviderField, Release};
    use std::io::{Cursor, Write as _};

    const SENTINEL: &str = "sentinel-provider-secret";

    fn message(failure: crate::Failure) -> String {
        match failure {
            crate::Failure::Input(message) => message,
            other @ (crate::Failure::Core(_) | crate::Failure::Serialize(_)) => {
                panic!("expected an input failure, got {other:?}")
            }
        }
    }

    #[test]
    fn a_failed_command_reports_its_message_with_credentials_masked() {
        for (command, expected) in [
            (
                serde_json::json!({"status": "failed", "message": "GET /?apikey=secret refused"}),
                "command failed: GET /?apikey=******** refused",
            ),
            (
                serde_json::json!({"status": "failed", "message": ""}),
                "command failed",
            ),
            (serde_json::json!({"status": "failed"}), "command failed"),
        ] {
            match command_outcome(&command, "command", Some(30)) {
                Outcome::Failed(message) => assert_eq!(message, expected),
                other @ (Outcome::Success | Outcome::Pending(_)) => {
                    panic!("expected a failure, got {other:?}")
                }
            }
        }
    }

    #[test]
    fn a_pending_command_says_what_to_check() {
        let queued = serde_json::json!({"id": 42, "status": "queued"});
        let no_status = serde_json::json!({"id": 42});
        for (command, label, timeout, expected) in [
            (&queued, "command", None, "queued"),
            (&queued, "command", Some(30), "still queued after 30s"),
            (&queued, "sync", Some(30), "sync still queued after 30s"),
            (&no_status, "command", None, "no status"),
            (&no_status, "command", Some(30), "no status after 30s"),
            (&no_status, "sync", Some(30), "sync has no status after 30s"),
        ] {
            assert_eq!(
                command_outcome(command, label, timeout),
                Outcome::Pending(format!("{expected}; check with prowlarr commands get 42")),
            );
        }
    }

    #[test]
    fn reads_complete_json_from_a_file() {
        let expected = Indexer {
            id: Some(prowlarr_core::models::IndexerId::new(7).unwrap()),
            name: Some("Synthetic indexer".to_string()),
            fields: Some(vec![ProviderField {
                name: Some("apiKey".to_string()),
                value: Some(serde_json::json!("test-key")),
                privacy: Some(PrivacyLevel::ApiKey),
                ..ProviderField::default()
            }]),
            implementation_name: Some("Synthetic".to_string()),
            implementation: Some("Synthetic".to_string()),
            config_contract: Some("SyntheticSettings".to_string()),
            enable: Some(true),
            supports_search: Some(true),
            app_profile_id: Some(prowlarr_core::models::AppProfileId::new(1).unwrap().into()),
            protocol: Some(DownloadProtocol::Usenet),
            added: Some(
                "2026-07-17T12:34:56Z"
                    .parse()
                    .expect("synthetic timestamp is valid"),
            ),
            ..Indexer::default()
        };
        let mut file = tempfile::NamedTempFile::new().expect("create temporary input file");
        serde_json::to_writer(&mut file, &expected).expect("serialize synthetic indexer");
        file.flush().expect("flush synthetic indexer");

        let actual: Indexer = read_json(
            file.path().to_str().expect("temporary path is UTF-8"),
            &mut std::io::empty(),
        )
        .expect("load typed indexer");

        assert_eq!(actual, expected);
    }

    #[test]
    fn read_json_reads_complete_json_from_stdin() {
        let document = serde_json::json!({
            "guid": "single-input",
            "title": "Ubuntu 26.04 amd64",
            "indexerId": 7,
            "size": 1024,
            "protocol": "usenet",
            "downloadUrl": "https://indexer.invalid/download?apikey=sentinel-release-api-key&release=ubuntu"
        });
        let mut stdin = Cursor::new(document.to_string());

        let actual: Release = read_json("-", &mut stdin).expect("load typed release from stdin");

        assert_eq!(
            serde_json::to_value(&actual).expect("serialize typed release"),
            document
        );
    }

    #[test]
    fn read_json_malformed_stdin_names_the_source_but_never_echoes_the_body() {
        let mut stdin = Cursor::new(format!("{{\"apiKey\":\"{SENTINEL}\""));

        let message =
            message(read_json::<Release>("-", &mut stdin).expect_err("malformed JSON must fail"));

        assert_eq!(
            message,
            "parsing JSON from stdin: EOF while parsing an object at line 1 column 36"
        );
        assert!(!message.contains(SENTINEL), "input body leaked: {message}");
    }

    #[test]
    fn a_wrong_body_names_the_field_and_position_but_no_value() {
        for (body, reason) in [
            (
                r#"{"fields": [{"order": "SENTINEL"}]}"#,
                "fields[0].order: invalid type; expected i32 at line 1 column 32",
            ),
            (
                "{\n  \"added\": \"SENTINEL\"\n}",
                "added: invalid value at line 2 column 21",
            ),
            ("{} SENTINEL", "trailing characters at line 1 column 4"),
        ] {
            let error = read_json::<Indexer>("-", &mut Cursor::new(body)).expect_err(body);
            assert_eq!(message(error), format!("parsing JSON from stdin: {reason}"));
        }
    }

    #[test]
    fn malformed_json_names_the_source_but_never_echoes_the_body() {
        let mut file = tempfile::NamedTempFile::new().expect("create temporary input file");
        write!(file, "{{\"apiKey\":\"{SENTINEL}\"").expect("write malformed synthetic JSON");
        file.flush().expect("flush malformed synthetic JSON");
        let source = file.path().to_str().expect("temporary path is UTF-8");

        let message = message(
            read_json::<Indexer>(source, &mut std::io::empty())
                .expect_err("malformed JSON must fail"),
        );

        assert!(message.contains(source), "source path missing: {message}");
        assert!(
            message.contains("parsing JSON"),
            "parse context missing: {message}"
        );
        assert!(!message.contains(SENTINEL), "input body leaked: {message}");
    }

    #[test]
    fn semantically_invalid_json_never_echoes_the_submitted_scalar() {
        let mut file = tempfile::NamedTempFile::new().expect("create temporary input file");
        write!(file, "{{\"id\":\"{SENTINEL}\"}}")
            .expect("write semantically invalid synthetic JSON");
        file.flush()
            .expect("flush semantically invalid synthetic JSON");
        let source = file.path().to_str().expect("temporary path is UTF-8");

        let message = message(
            read_json::<Indexer>(source, &mut std::io::empty())
                .expect_err("invalid typed JSON must fail"),
        );

        assert!(message.contains(source), "source path missing: {message}");
        assert!(
            message.contains("parsing JSON"),
            "parse context missing: {message}"
        );
        assert!(
            !message.contains(SENTINEL),
            "input scalar leaked: {message}"
        );
    }
}
