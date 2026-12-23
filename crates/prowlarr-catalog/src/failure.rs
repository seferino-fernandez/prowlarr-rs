//! Why an operation produced no output.

/// Why an operation produced no output.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// The client call failed.
    #[error(transparent)]
    Core(#[from] prowlarr_core::Error),
    /// The result could not be serialized for redaction.
    #[error("result could not be serialized")]
    Serialize(#[from] serde_json::Error),
    /// The adapter's input was invalid; the message is safe to show and never
    /// echoes a submitted body.
    #[error("{0}")]
    Input(String),
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::Failure;

    /// The failure and every cause, joined the way a report prints a chain.
    fn report(failure: &Failure) -> String {
        let mut report = format!("{failure:#}");
        let mut cause = failure.source();
        while let Some(error) = cause {
            report = format!("{report}: {error:#}");
            cause = error.source();
        }
        report
    }

    fn decoder_error() -> serde_json::Error {
        serde_json::from_str::<String>("{").expect_err("malformed JSON fails to decode")
    }

    #[test]
    fn a_core_failure_reports_each_cause_once() {
        let decoder = decoder_error().to_string();
        let failure = Failure::from(prowlarr_core::Error::Deserialization {
            endpoint: "/api/v1/tag",
            source: decoder_error().into(),
        });

        assert_eq!(
            report(&failure),
            format!("failed to deserialize response from /api/v1/tag: {decoder}")
        );
    }

    #[test]
    fn a_serialize_failure_names_the_result_then_the_serde_cause() {
        let decoder = decoder_error().to_string();
        let failure = Failure::from(decoder_error());

        assert_eq!(
            report(&failure),
            format!("result could not be serialized: {decoder}")
        );
    }

    #[test]
    fn an_input_failure_is_its_message() {
        let failure = Failure::Input("invalid body: expected Indexer".to_string());

        assert_eq!(report(&failure), "invalid body: expected Indexer");
    }
}
