//! The body-safe error of an MCP tool.

use prowlarr_catalog::Failure;
use prowlarr_core::Error;
use rmcp::model::{CallToolResult, ContentBlock};

/// A public, body-safe failure returned as one MCP tool-error text block.
#[derive(Debug)]
pub(crate) struct ToolError(String);

impl ToolError {
    /// Constructs a local validation failure from a safe message.
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// The most bytes of an upstream validation message a tool error carries.
const UPSTREAM_MESSAGE_LIMIT: usize = 512;

impl ToolError {
    /// Builds the tool's failure as one text-only error result.
    pub(crate) fn into_result(self) -> CallToolResult {
        CallToolResult::error(vec![ContentBlock::text(self.0)])
    }
}

impl ToolError {
    /// The failure of a tool that is `read_only` or not.
    pub(crate) fn of(failure: impl Into<Failure>, read_only: bool) -> Self {
        match failure.into() {
            Failure::Core(error) => Self::upstream(&error, read_only),
            Failure::Serialize(_) => Self::new("failed to serialize tool result"),
            Failure::Input(message) => Self(message),
        }
    }

    /// The public message, the upstream validation message of a rejected
    /// request, and a hint at the agent's next step.
    fn upstream(error: &Error, read_only: bool) -> Self {
        let mut message = error.public_message().into_owned();
        if let Some(reason) = error.rejection_reason() {
            message.push_str(": ");
            message.push_str(truncate(reason, UPSTREAM_MESSAGE_LIMIT));
        }
        if let Some(hint) = hint(error, read_only) {
            message.push_str("; ");
            message.push_str(hint);
        }
        Self(message)
    }
}

/// What the agent should do next after `error`, when there is a clear answer.
/// A read changed nothing, so repeating it needs no care.
fn hint(error: &Error, read_only: bool) -> Option<&'static str> {
    if error.is_not_found() {
        Some("use the matching list tool to find valid ids")
    } else if matches!(error, Error::CommandQueued { .. }) {
        Some("check with prowlarr_get_command")
    } else if !read_only && error.outcome_unknown() {
        Some("the request may have reached Prowlarr; read the resource before retrying")
    } else {
        None
    }
}

/// The longest prefix of `text` that fits `limit` bytes and ends on a
/// character boundary.
fn truncate(text: &str, limit: usize) -> &str {
    let mut end = text.len().min(limit);
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    text.get(..end).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::ToolError;
    use crate::tools::test_support::{assert_sent, call_tool, tools_for};
    use prowlarr_core::testing::InMemory;
    use prowlarr_core::{Error, Method};
    use serde_json::json;

    const SENTINEL: &str = "SENTINEL";

    #[test]
    fn tool_error_uses_the_public_message() {
        let queued = Error::CommandQueued {
            id: prowlarr_core::models::CommandId::new(42).expect("positive id"),
            source: Box::new(Error::Deserialization {
                endpoint: "/api/v1/command/SENTINEL",
                source: serde_json::from_str::<String>("{")
                    .expect_err("malformed JSON creates a decoder error")
                    .into(),
            }),
        };
        let queued_message = ToolError::of(queued, false).to_string();
        assert_eq!(
            queued_message,
            "Prowlarr returned an unexpected response; command 42 is already queued; check with prowlarr_get_command"
        );
        assert!(!queued_message.contains(SENTINEL));

        let not_found = ToolError::of(
            Error::NotFound {
                kind: "indexer",
                id: "7".to_string(),
            },
            true,
        )
        .to_string();
        assert_eq!(
            not_found,
            "indexer 7 was not found; use the matching list tool to find valid ids"
        );

        let timeout = |read_only| {
            let kind = prowlarr_core::error::TimeoutKind::Request;
            ToolError::of(Error::Timeout { kind }, read_only).to_string()
        };
        let write = timeout(false);
        assert!(
            write.ends_with(
                "; the request may have reached Prowlarr; read the resource before retrying"
            ),
            "{write}"
        );
        let read = timeout(true);
        assert!(!read.contains("before retrying"), "{read}");

        let source = serde_json::from_str::<String>("{")
            .expect_err("malformed JSON creates a decoder error");
        for (error, expected) in [
            (
                Error::Deserialization {
                    endpoint: "https://example.invalid/token/SENTINEL",
                    source: source.into(),
                },
                "Prowlarr returned an unexpected response; the request may have reached Prowlarr; \
                 read the resource before retrying",
            ),
            (
                Error::Forbidden,
                "Prowlarr refused the request (HTTP 403); check the API key's permissions and \
                 any reverse-proxy rules",
            ),
        ] {
            let message = ToolError::of(error, false).to_string();
            assert_eq!(message, expected);
            assert!(!message.contains(SENTINEL), "leaked: {message}");
        }
    }

    #[test]
    fn serialization_errors_become_one_body_safe_text_block() {
        use rmcp::model::ContentBlock;
        use serde::{Serialize, Serializer};

        #[derive(Debug)]
        struct FailingResult;
        impl Serialize for FailingResult {
            fn serialize<S: Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom(SENTINEL))
            }
        }

        let error = serde_json::to_value(FailingResult).expect_err("serialization fails");
        let contents = ToolError::of(error, true).into_result().content;
        assert_eq!(
            contents,
            vec![ContentBlock::text("failed to serialize tool result")]
        );
        assert!(
            !serde_json::to_string(&contents)
                .expect("contents serialize")
                .contains(SENTINEL)
        );
    }

    /// The tool-error text of `prowlarr_get_tag` when Prowlarr answers with
    /// `status` and `body`.
    async fn upstream_error(status: u16, body: serde_json::Value) -> String {
        let server = InMemory::new();
        server.respond_json(Method::GET, "/api/v1/tag/{id}", status, &body);
        let result = call_tool(&tools_for(&server), "prowlarr_get_tag", json!({"id": 2})).await;
        assert_eq!(result.is_error, Some(true), "{result:?}");
        assert_sent(&server, &[("GET", "/api/v1/tag/2")]);
        result.content[0]
            .as_text()
            .expect("a tool error is text")
            .text
            .clone()
    }

    #[tokio::test]
    async fn a_validation_failure_carries_the_upstream_message() {
        for status in [400, 409, 422] {
            let text = upstream_error(status, json!({"message": "name is required"})).await;
            assert_eq!(
                text,
                format!("Prowlarr API request failed with status {status}: name is required")
            );
        }
    }

    #[tokio::test]
    async fn an_upstream_message_echoing_the_api_key_is_masked() {
        let text = upstream_error(400, json!({"message": "bad key test-key"})).await;
        assert!(text.contains("bad key"), "{text}");
        assert!(!text.contains("test-key"), "{text}");
    }

    #[tokio::test]
    async fn a_server_failure_keeps_its_upstream_message_out() {
        let text = upstream_error(500, json!({"message": "stack trace SENTINEL"})).await;
        assert_eq!(text, "Prowlarr API request failed with status 500");
    }

    #[tokio::test]
    async fn a_long_upstream_message_is_cut_to_512_bytes() {
        let text = upstream_error(400, json!({"message": "é".repeat(400)})).await;
        let message = text
            .strip_prefix("Prowlarr API request failed with status 400: ")
            .expect("public prefix");
        assert_eq!(message, "é".repeat(256));
    }
}
