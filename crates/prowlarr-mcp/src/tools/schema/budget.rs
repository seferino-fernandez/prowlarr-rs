//! Bounds the serialized size of a tool result.

use rmcp::model::{CallToolResult, ContentBlock};

/// A writer that only counts the bytes written to it.
///
/// It holds a count and nothing else, so measuring a value with it never
/// allocates a second serialization.
#[derive(Debug, Default)]
pub(super) struct ByteCount(usize);

impl ByteCount {
    /// The bytes counted so far.
    #[must_use]
    pub(super) const fn bytes(&self) -> usize {
        self.0
    }
}

impl std::io::Write for ByteCount {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The text of a too-large result when the limit cannot hold even the
/// `response_too_large` diagnostic.
const TOO_LARGE: &str = "response_too_large";

/// The exact compact JSON size of `value`, measured by streaming it into a
/// [`ByteCount`]; `None` when it does not serialize.
pub(super) fn serialized_len(value: &impl serde::Serialize) -> Option<usize> {
    let mut count = ByteCount::default();
    serde_json::to_writer(&mut count, value).ok()?;
    Some(count.bytes())
}

/// Replaces a tool result larger than `max_bytes` with a tool error telling
/// the agent how to narrow the call.
///
/// Measures the exact serialized [`CallToolResult`] by counting its bytes as
/// they stream, without building the serialization. When even the
/// diagnostic exceeds `max_bytes`, the error is a fixed short text instead.
pub(crate) fn enforce_response_budget(result: CallToolResult, max_bytes: usize) -> CallToolResult {
    let Some(size) = serialized_len(&result) else {
        return CallToolResult::error(vec![ContentBlock::text("failed to measure tool response")]);
    };
    if size <= max_bytes {
        return result;
    }
    let body = serde_json::json!({
        "error": "response_too_large",
        "bytes": size,
        "limit": max_bytes,
        "hint": "narrow: use page_size, a filter, or a get tool"
    });
    let replacement = CallToolResult::error(vec![ContentBlock::text(body.to_string())]);
    if serialized_len(&replacement).is_some_and(|replacement_size| replacement_size <= max_bytes) {
        replacement
    } else {
        CallToolResult::error(vec![ContentBlock::text(TOO_LARGE)])
    }
}
