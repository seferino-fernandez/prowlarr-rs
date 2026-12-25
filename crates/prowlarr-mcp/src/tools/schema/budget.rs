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

/// What the agent should do next when the result of a read is too large.
const NARROW: &str = "narrow: use page_size, a filter, or a get tool";

/// What the agent should do next when the result of a write is too large:
/// the write happened, so repeating it could apply it twice.
const CARRIED_OUT: &str = "the call was carried out, so do not repeat it to see its result; read the current state \
     with a get, list or history tool";

/// The exact compact JSON size of `value`, measured by streaming it into a
/// [`ByteCount`]; `None` when it does not serialize.
pub(super) fn serialized_len(value: &impl serde::Serialize) -> Option<usize> {
    let mut count = ByteCount::default();
    serde_json::to_writer(&mut count, value).ok()?;
    Some(count.bytes())
}

/// Replaces a tool result larger than `max_bytes` with a tool error telling
/// the agent how to narrow the call, or, for a successful call of a tool that
/// is not `read_only`, that the call was carried out all the same.
///
/// Measures the exact serialized [`CallToolResult`] by counting its bytes as
/// they stream, without building the serialization. When even the
/// diagnostic exceeds `max_bytes`, the error is a fixed short text instead.
pub(crate) fn enforce_response_budget(
    result: CallToolResult,
    max_bytes: usize,
    read_only: bool,
) -> CallToolResult {
    let Some(size) = serialized_len(&result) else {
        return CallToolResult::error(vec![ContentBlock::text("failed to measure tool response")]);
    };
    if size <= max_bytes {
        return result;
    }
    let carried_out = !read_only && result.is_error != Some(true);
    let body = serde_json::json!({
        "error": "response_too_large",
        "bytes": size,
        "limit": max_bytes,
        "hint": if carried_out { CARRIED_OUT } else { NARROW },
    });
    let replacement = CallToolResult::error(vec![ContentBlock::text(body.to_string())]);
    if serialized_len(&replacement).is_some_and(|replacement_size| replacement_size <= max_bytes) {
        replacement
    } else {
        CallToolResult::error(vec![ContentBlock::text(if carried_out {
            format!("response_too_large: {CARRIED_OUT}")
        } else {
            "response_too_large".to_string()
        })])
    }
}
