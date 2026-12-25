use super::budget::{ByteCount, enforce_response_budget, serialized_len};
use crate::tools::catalogue::tool_result;
use rmcp::model::{CallToolResult, ContentBlock};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System;

/// The allocator of the whole `prowlarr-mcp` unit-test binary. Its counters
/// are process-wide, which is sound because nextest runs every test in its
/// own process.
#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// Runs `f` and returns its value with the bytes allocated meanwhile.
fn allocated_during<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let region = Region::new(GLOBAL);
    let value = f();
    (value, region.change().bytes_allocated)
}

/// Observes [`enforce_response_budget`] itself: on a result of about 2 MiB it
/// allocates almost nothing, whether the result passes or is replaced, so it
/// never builds a second full serialization to measure the result.
#[test]
fn the_budget_check_allocates_no_second_full_serialization() {
    let large = || tool_result(serde_json::json!({ "blob": "x".repeat(1 << 20) }));
    let size = serde_json::to_vec(&large()).unwrap().len();
    assert!(size > 2 << 20, "the result serializes to {size} bytes");
    let bound = size / 100;

    let result = large();
    let (guarded, allocated) = allocated_during(|| enforce_response_budget(result, size, true));
    assert!(
        guarded.structured_content.is_some(),
        "a result of exactly the budget passes"
    );
    assert!(
        allocated < bound,
        "passing a {size}-byte result allocated {allocated} bytes"
    );

    let oversized = large();
    let (replaced, replacing_allocated) =
        allocated_during(|| enforce_response_budget(oversized, size.saturating_sub(1), true));
    let text = serde_json::to_string(&replaced.content).unwrap();
    assert!(text.contains("response_too_large"), "got: {text}");
    assert!(
        replacing_allocated < bound,
        "replacing a {size}-byte result allocated {replacing_allocated} bytes"
    );
}

#[test]
fn the_budget_is_measured_by_a_byte_counting_writer_without_a_second_serialization() {
    // The counter holds nothing but its count, so measuring cannot buffer a
    // copy of the serialized result.
    assert_eq!(size_of::<ByteCount>(), size_of::<usize>());

    let mut error = CallToolResult::success(vec![ContentBlock::text("x".repeat(512))]);
    error.is_error = Some(true);
    for result in [
        CallToolResult::success(vec![ContentBlock::text("{\"ok\":true}".to_string())]),
        tool_result(serde_json::json!({ "blob": "é\"\n".repeat(4096) })),
        error,
    ] {
        assert_eq!(
            serialized_len(&result).unwrap(),
            serde_json::to_vec(&result).unwrap().len(),
            "the count is the exact serialized size"
        );
    }

    let mut count = ByteCount::default();
    std::io::Write::write_all(&mut count, b"four").unwrap();
    std::io::Write::write_all(&mut count, b"teen bytes").unwrap();
    assert_eq!(count.bytes(), 14);
}

#[test]
fn passes_small_results_through() {
    let original = CallToolResult::success(vec![ContentBlock::text("{\"ok\":true}".to_string())]);
    let guarded = enforce_response_budget(original, 1024, true);
    let text = serde_json::to_string(&guarded.content).unwrap();
    assert!(text.contains("ok"));
}

#[test]
fn replaces_oversized_results() {
    let big = "x".repeat(2048);
    let original = CallToolResult::success(vec![ContentBlock::text(big)]);
    let guarded = enforce_response_budget(original, 256, true);
    assert!(serde_json::to_vec(&guarded).unwrap().len() <= 256);
    let text = serde_json::to_string(&guarded.content).unwrap();
    assert!(text.contains("response_too_large"), "got: {text}");
    assert!(
        text.len() < 512,
        "guard payload must be small: {}",
        text.len()
    );
}

#[test]
fn guards_oversized_structured_results() {
    // Catalogue tools produce `CallToolResult::structured`, which mirrors the
    // JSON into `content` too, so the budget guard still measures and trips
    // on an oversized structured payload.
    let big = serde_json::json!({ "blob": "x".repeat(2048) });
    let original = tool_result(big);
    let guarded = enforce_response_budget(original, 256, true);
    assert!(serde_json::to_vec(&guarded).unwrap().len() <= 256);
    let text = serde_json::to_string(&guarded.content).unwrap();
    assert!(text.contains("response_too_large"), "got: {text}");
    assert_eq!(
        guarded.is_error,
        Some(true),
        "an oversize structured success becomes a tool error"
    );
    assert!(guarded.structured_content.is_none());
}

#[test]
fn budget_counts_content_and_structured_content_together() {
    let payload = serde_json::json!({ "blob": "x".repeat(200) });
    let original = tool_result(payload);
    let guarded = enforce_response_budget(original, 300, true);
    let text = serde_json::to_string(&guarded.content).unwrap();
    assert!(
        text.contains("response_too_large"),
        "the full structured result must remain subject to the configured budget: {text}"
    );
}

#[test]
fn budget_uses_the_exact_serialized_call_tool_result_boundary() {
    let payload = serde_json::json!({ "blob": "x".repeat(200) });
    let original = tool_result(payload);
    let selected_fields_size = serde_json::to_vec(&original.content).unwrap().len()
        + serde_json::to_vec(&original.structured_content)
            .unwrap()
            .len();
    let exact_size = serde_json::to_vec(&original).unwrap().len();

    // rmcp 3 constructors add `,"resultType":"complete"` (24 bytes) to the
    // whole result; the separately serialized selected fields are unchanged.
    assert_eq!((selected_fields_size, exact_size), (453, 526));
    let exact_boundary = enforce_response_budget(original.clone(), exact_size, true);
    assert_eq!(
        serde_json::to_vec(&exact_boundary).unwrap().len(),
        exact_size
    );
    let guarded = enforce_response_budget(original, selected_fields_size, true);
    let text = serde_json::to_string(&guarded.content).unwrap();
    assert!(
        text.contains("response_too_large"),
        "the exact {exact_size}-byte result must not pass a {selected_fields_size}-byte cap"
    );
}

#[test]
fn a_cap_too_small_for_the_diagnostic_gives_a_fixed_tool_error() {
    let original = CallToolResult::success(vec![ContentBlock::text("x".repeat(2048))]);
    let guarded = enforce_response_budget(original, 16, true);

    assert_eq!(guarded.is_error, Some(true));
    assert_eq!(
        guarded.content,
        vec![ContentBlock::text("response_too_large")]
    );
}

#[test]
fn an_oversize_error_stays_an_error() {
    let mut original = CallToolResult::success(vec![ContentBlock::text("x".repeat(2048))]);
    original.is_error = Some(true);
    let guarded = enforce_response_budget(original, 256, true);
    assert_eq!(
        guarded.is_error,
        Some(true),
        "a failed call must stay flagged as an error after guarding"
    );
    let text = serde_json::to_string(&guarded.content).unwrap();
    assert!(text.contains("response_too_large"), "got: {text}");
}

#[test]
fn an_oversize_write_says_that_it_was_carried_out() {
    let big = || CallToolResult::success(vec![ContentBlock::text("x".repeat(2048))]);
    // The second budget cannot hold even the diagnostic.
    for max_bytes in [512, 16] {
        let guarded = enforce_response_budget(big(), max_bytes, false);

        assert_eq!(guarded.is_error, Some(true));
        let text = serde_json::to_string(&guarded.content).unwrap();
        assert!(text.contains("response_too_large"), "got: {text}");
        assert!(
            text.contains("do not repeat it to see its result"),
            "got: {text}"
        );
    }

    let mut failed = big();
    failed.is_error = Some(true);
    let guarded = enforce_response_budget(failed, 512, false);
    let text = serde_json::to_string(&guarded.content).unwrap();
    assert!(!text.contains("carried out"), "a failed write: {text}");
}
