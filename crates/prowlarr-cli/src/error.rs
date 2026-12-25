//! Secret-safe CLI diagnostics and their process exit codes.

use std::io;
use std::process::ExitCode;

use prowlarr_core::Error;
use thiserror::Error as ThisError;

/// A CLI failure that never retains a raw core error.
#[derive(Debug, ThisError)]
pub(crate) enum CliError {
    /// A safe runtime or post-parse input diagnostic.
    #[error("{0}")]
    Runtime(String),
    /// An output write failed; a broken pipe is a silent success.
    #[error("writing output: {0}")]
    Output(#[from] io::Error),
    /// A usage error formatted by clap.
    #[error("{0}")]
    Usage(#[from] clap::Error),
    /// A destructive command refused without a terminal or `--yes`.
    #[error("{0}")]
    NonInteractive(String),
    /// A queued command's status could not be read.
    #[error("{0}")]
    Pending(String),
}

impl CliError {
    /// Returns the documented process status for this failure.
    pub(crate) fn exit_code(&self) -> ExitCode {
        match self {
            Self::Output(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
            Self::Runtime(_) | Self::Output(_) => ExitCode::FAILURE,
            Self::Usage(error) => {
                if error.use_stderr() {
                    ExitCode::from(2)
                } else {
                    ExitCode::SUCCESS
                }
            }
            Self::NonInteractive(_) => ExitCode::from(2),
            Self::Pending(_) => ExitCode::from(4),
        }
    }
}

impl CliError {
    /// The failure of an operation that is `read_only` or not. A read changed
    /// nothing, so whether it reached Prowlarr does not matter.
    pub(crate) fn of(error: &Error, read_only: bool) -> Self {
        let mut message = error.public_message().into_owned();
        if let Some(reason) = error.rejection_reason() {
            message.push_str(": ");
            message.push_str(reason);
        }
        if let Error::CommandQueued { id, .. } = error {
            Self::Pending(format!("{message}; check with prowlarr commands get {id}"))
        } else if !read_only && error.outcome_unknown() {
            Self::Runtime(format!("{message}; the request may have reached Prowlarr"))
        } else {
            Self::Runtime(message)
        }
    }
}

impl From<Error> for CliError {
    fn from(error: Error) -> Self {
        Self::of(&error, false)
    }
}

impl From<prowlarr_catalog::Failure> for CliError {
    fn from(failure: prowlarr_catalog::Failure) -> Self {
        match failure {
            prowlarr_catalog::Failure::Core(error) => error.into(),
            prowlarr_catalog::Failure::Serialize(error) => error.into(),
            prowlarr_catalog::Failure::Input(message) => Self::Runtime(message),
        }
    }
}

// JSON input errors are handled at the read site without echoing body values.
// This conversion is for output serialization failures.
impl From<serde_json::Error> for CliError {
    fn from(error: serde_json::Error) -> Self {
        Self::Runtime(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::CliError;
    use prowlarr_core::Error;
    use prowlarr_core::error::ConfigError;
    use std::process::ExitCode;

    const SENTINEL: &str = "sentinel-provider-secret";

    #[test]
    fn cli_error_is_the_public_message() {
        let source = serde_json::from_str::<String>("{")
            .expect_err("malformed JSON creates a decoder error");
        let http = reqwest::Client::new()
            .get(format!("not a URL {SENTINEL}"))
            .build()
            .expect_err("invalid URL creates a transport error");
        let mut cases = vec![
            (
                Error::Deserialization {
                    endpoint: "https://host/api/token/sentinel-provider-secret",
                    source: source.into(),
                },
                "Prowlarr returned an unexpected response; the request may have reached Prowlarr"
                    .to_string(),
            ),
            (
                Error::Http(http),
                "the request could not be built".to_string(),
            ),
            (
                Error::Io(std::io::Error::other("missing.key")),
                "I/O error: missing.key".to_string(),
            ),
        ];
        cases.extend(
            [
                Error::InvalidInput {
                    field: "id",
                    message: "must be positive".into(),
                },
                Error::Authentication,
                Error::Forbidden,
                Error::NotFound {
                    kind: "indexer",
                    id: "7".into(),
                },
                Error::RateLimited {
                    retry_after: std::time::Duration::from_secs(5),
                },
                Error::Config(ConfigError::ApiKeySourceConflict),
                Error::MissingApiKey,
            ]
            .map(|error| {
                let message = error.to_string();
                (error, message)
            }),
        );
        for (error, expected) in cases {
            let error = CliError::from(error);
            assert_eq!(error.to_string(), expected);
            assert_eq!(error.exit_code(), ExitCode::FAILURE);
            assert!(!format!("{error:?}").contains(SENTINEL));
            assert!(std::error::Error::source(&error).is_none());
        }
    }

    #[test]
    fn an_error_whose_outcome_is_unknown_says_the_request_may_have_landed() {
        let timeout = CliError::from(Error::Timeout {
            kind: prowlarr_core::error::TimeoutKind::Request,
        });
        let connect = CliError::from(Error::Timeout {
            kind: prowlarr_core::error::TimeoutKind::Connect,
        });

        assert_eq!(
            timeout.to_string(),
            format!(
                "{}; the request may have reached Prowlarr",
                Error::Timeout {
                    kind: prowlarr_core::error::TimeoutKind::Request
                }
                .public_message()
            )
        );
        let read = CliError::of(
            &Error::Timeout {
                kind: prowlarr_core::error::TimeoutKind::Request,
            },
            true,
        );
        assert!(!read.to_string().contains("may have reached"), "{read}");
        assert!(
            !connect.to_string().contains("may have reached"),
            "{connect}"
        );
    }

    #[test]
    fn queued_command_is_pending_with_a_safe_follow_up_hint() {
        let error = CliError::from(Error::CommandQueued {
            id: prowlarr_core::models::CommandId::new(42).expect("positive id"),
            source: Box::new(Error::Deserialization {
                endpoint: "/api/v1/command/sentinel-provider-secret",
                source: serde_json::from_str::<String>("{")
                    .expect_err("malformed JSON creates a decoder error")
                    .into(),
            }),
        });
        assert!(matches!(error, CliError::Pending(_)));
        assert_eq!(error.exit_code(), ExitCode::from(4));
        assert_eq!(
            error.to_string(),
            "Prowlarr returned an unexpected response; command 42 is already queued; check with prowlarr commands get 42"
        );
        assert!(!format!("{error:?}").contains(SENTINEL));
        assert!(std::error::Error::source(&error).is_none());
    }
}
