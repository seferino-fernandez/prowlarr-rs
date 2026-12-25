//! Masks the secrets a request carried in the error text it produces.

use std::borrow::Cow;
use std::ops::Range;

use aho_corasick::Anchored;
use aho_corasick::automaton::{Automaton, StateID};
use aho_corasick::nfa::noncontiguous::NFA;

use super::free_text::{apply_masks, collect_free_text_masks};
use super::json::is_secret_field;
use super::{MASKED_VALUE, is_sensitive_key};
use crate::{ExposeSecret, SecretString};

/// Collects the secrets a submitted body carries, from the serialized value
/// that is sent.
///
/// Only strings under sensitive-named keys and the `value` of a provider
/// field that [holds a credential](is_secret_field) count as secrets. Other
/// provider values are deliberately excluded so actionable result text
/// remains intact.
pub(crate) fn source_secrets(source: &serde_json::Value) -> Vec<SecretString> {
    let mut values = Vec::new();
    collect_source_secret_values(source, &mut values);
    values.into_iter().map(SecretString::from).collect()
}

fn collect_source_secret_values(value: &serde_json::Value, secrets: &mut Vec<String>) {
    match value {
        serde_json::Value::Array(values) => {
            for item in values {
                collect_source_secret_values(item, secrets);
            }
        }
        serde_json::Value::Object(object) => {
            if is_secret_field(object)
                && let Some(field_value) = object.get("value")
            {
                collect_secret_strings(field_value, secrets);
            }
            for (key, member) in object {
                if is_sensitive_key(key) {
                    collect_secret_strings(member, secrets);
                }
                collect_source_secret_values(member, secrets);
            }
        }
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => {}
    }
}

fn collect_secret_strings(value: &serde_json::Value, secrets: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => {
            if !text.is_empty() && !secrets.iter().any(|secret| secret == text) {
                secrets.push(text.clone());
            }
        }
        serde_json::Value::Array(values) => {
            for item in values {
                collect_secret_strings(item, secrets);
            }
        }
        serde_json::Value::Object(object) => {
            for member in object.values() {
                collect_secret_strings(member, secrets);
            }
        }
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {}
    }
}

/// Request-secret matchers, built when a failed request needs its error text
/// masked.
/// Raw patterns also match the decoded byte view; the original view includes
/// their JSON-escaped forms.
pub(crate) struct PreparedSecrets {
    original: LongestEnds,
    decoded: LongestEnds,
}

impl PreparedSecrets {
    pub(crate) fn new(secrets: &[impl std::borrow::Borrow<SecretString>]) -> Self {
        let mut raw = secrets
            .iter()
            .map(std::borrow::Borrow::borrow)
            .map(ExposeSecret::expose_secret)
            // Prowlarr sends its own placeholder for a stored secret, and a
            // resource saved back carries it. It hides nothing, and it would
            // count as a secret that survived every mask.
            .filter(|raw| !MASKED_VALUE.contains(raw))
            .collect::<Vec<_>>();
        raw.sort_unstable();
        raw.dedup();
        let mut original = raw.iter().map(|raw| (*raw).to_string()).collect::<Vec<_>>();
        original.extend(raw.iter().filter_map(|raw| json_escaped(raw)));
        original.sort_unstable();
        original.dedup();
        // One automaton per view serves both the mask ranges and the
        // survivor check.
        Self {
            original: LongestEnds::new(&original),
            decoded: LongestEnds::new(&raw),
        }
    }

    /// Masks all original-text ranges once, then checks for a surviving secret.
    pub(crate) fn mask<'text>(&self, text: &'text str, free_text: bool) -> Cow<'text, str> {
        let mut masks = if free_text {
            collect_free_text_masks(text)
        } else {
            Vec::new()
        };
        // Matches ending at one position nest inside the longest of them, so
        // the longest per end position gives the same union in linear work.
        masks.extend(self.original.ranges(text.as_bytes()));
        if self.decoded.patterns_len() > 0 && text.contains(['%', '+']) {
            let (decoded, spans) = form_view(text);
            for hit in self.decoded.ranges(&decoded) {
                if let (Some(first), Some(last)) =
                    (spans.get(hit.start), spans.get(hit.end.saturating_sub(1)))
                {
                    masks.push(first.start..last.end);
                }
            }
        }
        if masks.is_empty() {
            return Cow::Borrowed(text);
        }
        let masked = apply_masks(text, masks);
        // A replacement can join surrounding text into a new secret.
        let survives = self.original.is_match(masked.as_bytes())
            || (self.decoded.patterns_len() > 0
                && masked.contains(['%', '+'])
                && self.decoded.is_match(&form_view(&masked).0));
        if survives {
            Cow::Owned(MASKED_VALUE.to_string())
        } else if masked == text {
            Cow::Borrowed(text)
        } else {
            Cow::Owned(masked)
        }
    }

    /// Applies structural rules and the combined mask to decoded string values.
    pub(crate) fn redact_json(&self, value: &mut serde_json::Value) {
        super::json::redact_json_with(value, &|text| self.mask(text, true));
    }
}

/// A sparse NFA over one view's patterns with the length of the longest
/// pattern each state ends, so a scan yields one range per end position
/// instead of every nested overlapping match.
///
/// Its sparse NFA avoids DFA construction's repeated failure-link walks for
/// long, self-overlapping request secrets.
struct LongestEnds {
    nfa: NFA,
    start: StateID,
    /// Indexed by `StateID::as_usize()`, filled for every trie state.
    longest: Box<[Option<usize>]>,
}

impl LongestEnds {
    #[expect(
        clippy::expect_used,
        reason = "patterns are finite in-memory request values; building can only fail on automaton resource limits, and a standard unanchored NFA always has an unanchored start state"
    )]
    fn new(patterns: &[impl AsRef<[u8]>]) -> Self {
        let nfa = NFA::builder()
            .prefilter(false)
            .build(patterns)
            .expect("request-secret longest-match automaton");
        let start = nfa
            .start_state(Anchored::No)
            .expect("unanchored start state");
        // Every non-start state lies on some pattern's trie path.
        let mut longest = Vec::new();
        for pattern in patterns {
            let mut sid = start;
            for &byte in pattern.as_ref() {
                sid = nfa.next_state(Anchored::No, sid, byte);
                let index = sid.as_usize();
                if longest.len() <= index {
                    longest.resize(index.saturating_add(1), None);
                }
                if let Some(slot @ None) = longest.get_mut(index) {
                    *slot = Some(longest_match(&nfa, sid));
                }
            }
        }
        Self {
            nfa,
            start,
            longest: longest.into(),
        }
    }

    /// The number of patterns this automaton matches.
    fn patterns_len(&self) -> usize {
        self.nfa.patterns_len()
    }

    /// Whether any pattern occurs in `haystack`, stopping at the first match
    /// state. The NFA uses standard (non-leftmost) match semantics, so every
    /// occurrence of every pattern ends in a match state; reaching one is
    /// therefore exactly `AhoCorasick::is_match` over the same patterns.
    fn is_match(&self, haystack: &[u8]) -> bool {
        let mut sid = self.start;
        haystack.iter().any(|&byte| {
            sid = self.nfa.next_state(Anchored::No, sid, byte);
            self.nfa.is_match(sid)
        })
    }

    /// The longest match ending at each position of `haystack`, in one pass.
    fn ranges<'a>(&'a self, haystack: &'a [u8]) -> impl Iterator<Item = Range<usize>> + 'a {
        let mut sid = self.start;
        haystack.iter().enumerate().filter_map(move |(at, &byte)| {
            sid = self.nfa.next_state(Anchored::No, sid, byte);
            if !self.nfa.is_match(sid) {
                return None;
            }
            let len = self
                .longest
                .get(sid.as_usize())
                .copied()
                .flatten()
                .unwrap_or_else(|| longest_match(&self.nfa, sid));
            let end = at.saturating_add(1);
            Some(end.saturating_sub(len)..end)
        })
    }
}

/// The length of the longest pattern among a state's matches.
fn longest_match(nfa: &NFA, sid: StateID) -> usize {
    (0..nfa.match_len(sid))
        .map(|index| nfa.pattern_len(nfa.match_pattern(sid, index)))
        .max()
        .unwrap_or(0)
}

/// Decodes the whole text as form bytes, retaining the original span of each
/// byte. Delimiters are ordinary data and invalid decoded UTF-8 is accepted.
fn form_view(text: &str) -> (Vec<u8>, Vec<Range<usize>>) {
    let mut decoded = Vec::with_capacity(text.len());
    let mut spans = Vec::with_capacity(text.len());
    let mut bytes = text.bytes().enumerate();
    while let Some((start, byte)) = bytes.next() {
        let mut end = start.saturating_add(1);
        let mut value = if byte == b'+' { b' ' } else { byte };
        if byte == b'%' {
            let mut lookahead = bytes.clone();
            if let (Some((_, high)), Some((last, low))) = (lookahead.next(), lookahead.next())
                && let (Some(high), Some(low)) =
                    ((high as char).to_digit(16), (low as char).to_digit(16))
                && let Ok(decoded_byte) = u8::try_from((high << 4) | low)
            {
                value = decoded_byte;
                end = last.saturating_add(1);
                bytes = lookahead;
            }
        }
        decoded.push(value);
        spans.push(start..end);
    }
    (decoded, spans)
}

/// Escapes `raw` as the content of a JSON string.
fn json_escaped(raw: &str) -> Option<String> {
    let serialized = serde_json::to_string(raw).ok()?;
    serialized
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::PreparedSecrets;
    use crate::SecretString;

    fn assert_scrubbed_in_both_orders(text: &str, secrets: &[&str], expected: &str) {
        let mut secrets = secrets
            .iter()
            .copied()
            .map(SecretString::from)
            .collect::<Vec<_>>();
        let forward = PreparedSecrets::new(&secrets)
            .mask(text, false)
            .into_owned();
        secrets.reverse();
        let backward = PreparedSecrets::new(&secrets)
            .mask(text, false)
            .into_owned();
        assert_eq!((forward.as_str(), backward.as_str()), (expected, expected));
    }

    #[test]
    fn a_submitted_placeholder_leaves_the_message_readable() {
        assert_scrubbed_in_both_orders(
            "API key hunter2 was refused by Radarr",
            &["********", "hunter2"],
            "API key ******** was refused by Radarr",
        );
        assert_scrubbed_in_both_orders("5 * 3", &["*", ""], "5 * 3");
    }

    #[test]
    fn form_overlap_is_order_independent_on_all_mask_paths() {
        let mut failures = Vec::new();
        for (raw_secrets, expected) in [(["ab", "bb"], "********"), (["bb", "ab"], "********")] {
            let secrets = raw_secrets.map(SecretString::from);
            let plain = PreparedSecrets::new(&secrets)
                .mask("abb%62", false)
                .into_owned();
            let mut json = serde_json::json!({"message": "abb%62"});
            PreparedSecrets::new(&secrets).redact_json(&mut json);
            for (path, actual) in [
                ("plain", plain.as_str()),
                ("json", json["message"].as_str().unwrap()),
            ] {
                if actual != expected {
                    failures.push(format!(
                        "{raw_secrets:?} {path}: expected {expected:?}, actual {actual:?}"
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn assembled_message_masks_only_original_secret_ranges() {
        let secrets = ["abcd", "cdef", "x: ********ef"].map(SecretString::from);
        let crate::Error::Api(api) = crate::Error::api_with_secrets(
            500,
            r#"{"x":"abcdef"}"#,
            &PreparedSecrets::new(&secrets),
        ) else {
            panic!("expected API error");
        };
        assert_eq!(api.message(), "x: ********");
    }

    #[test]
    fn per_string_mask_unions_free_text_and_encoded_ranges() {
        let secrets = ["password=********&ab", "bb"].map(SecretString::from);
        let mut json = serde_json::json!({"other": {"nested": "password=X&abb%62"}});
        PreparedSecrets::new(&secrets).redact_json(&mut json);
        assert_eq!(json["other"]["nested"], "password=********&a********");

        let crate::Error::Api(api) = crate::Error::api_with_secrets(
            500,
            r#"{"other":{"nested":"password=X&abb%62"}}"#,
            &PreparedSecrets::new(&secrets),
        ) else {
            panic!("expected API error");
        };
        assert_eq!(
            api.message(),
            r#"{"other":{"nested":"password=********&a********"}}"#
        );
    }

    #[test]
    fn form_overlap_is_order_independent_in_api_errors() {
        for body in ["abb%62", r#"{"message":"abb%62"}"#] {
            for (raw_secrets, expected) in [(["ab", "bb"], "********"), (["bb", "ab"], "********")]
            {
                let secrets = raw_secrets.map(SecretString::from);
                let crate::Error::Api(api) =
                    crate::Error::api_with_secrets(500, body, &PreparedSecrets::new(&secrets))
                else {
                    panic!("expected API error");
                };
                assert_eq!(api.message(), expected, "{body}, {raw_secrets:?}");
            }
        }
    }

    #[test]
    fn request_secret_union_masks_prefix_in_both_orders() {
        assert_scrubbed_in_both_orders(
            "rejected password=hunter2&tail",
            &["hunter2", "hunter2&tail"],
            "rejected password=********",
        );
    }

    #[test]
    fn request_secret_union_masks_containment() {
        assert_scrubbed_in_both_orders(
            "upstream said Xhunter2Y was refused",
            &["hunter2", "Xhunter2Y"],
            "upstream said ******** was refused",
        );
    }

    #[test]
    fn request_secret_union_masks_overlap() {
        assert_scrubbed_in_both_orders("abcdef", &["abcd", "cdef"], "********");
        // Include self-overlap, UTF-8 boundaries, and defensive empty values.
        assert_scrubbed_in_both_orders("ééé", &["", "éé"], "********");
    }

    #[test]
    fn request_secret_union_masks_touching_once() {
        assert_scrubbed_in_both_orders("abcdef", &["abc", "def"], "********");
    }

    #[test]
    fn request_secret_union_masks_raw_overlapping_json_escaped() {
        // The raw `a\` overlaps the escaped form of newline-plus-b. Neither
        // raw secret covers the trailing `nb`, so escaped matching is required.
        let text = r"a\nb";
        assert_scrubbed_in_both_orders(text, &[r"a\", "\nb"], "********");
        for secrets in [[r"a\", "\nb"], ["\nb", r"a\"]] {
            let mut value = serde_json::json!({"message": text});
            PreparedSecrets::new(&secrets.map(SecretString::from)).redact_json(&mut value);
            assert_eq!(value, serde_json::json!({"message": "********"}));
        }
    }

    #[test]
    fn request_secret_matching_is_linear_on_hostile_inputs() {
        use std::time::{Duration, Instant};

        for size in [4_096_usize, 8_192, 16_384] {
            let secrets = [SecretString::from(format!("{}b", "a".repeat(size)))];
            let message = "a".repeat(size.saturating_mul(2));
            // The best of five runs, so a busy machine does not fail the test.
            let mut best = Duration::MAX;
            for _ in 0..5 {
                let start = Instant::now();
                let masked = PreparedSecrets::new(&secrets)
                    .mask(&message, false)
                    .into_owned();
                best = best.min(start.elapsed());
                assert_eq!(masked, message);
            }
            assert!(
                best < Duration::from_millis(500),
                "{} bytes took {best:?}",
                message.len()
            );
        }
    }

    /// A prefix chain of request secrets must not cost text length * chain
    /// length. The host is shared and heavily loaded, so a fixed wall-clock
    /// cap would flake; instead this compares the best of seven runs at two
    /// sizes and bounds their ratio at 3x the 16x text growth.
    #[test]
    fn request_secret_prefix_chain_masking_is_linear() {
        use std::time::{Duration, Instant};

        let best_time = |n: usize| -> Duration {
            let secrets = (1..=n)
                .map(|len| SecretString::from("a".repeat(len)))
                .collect::<Vec<_>>();
            let prepared = PreparedSecrets::new(&secrets);
            let text = "a".repeat(n.saturating_mul(n));
            let mut best = Duration::MAX;
            for _ in 0..7 {
                let start = Instant::now();
                let masked = prepared.mask(&text, false).into_owned();
                best = best.min(start.elapsed());
                assert_eq!(masked, "********", "n={n}");
            }
            best
        };
        let small = best_time(16);
        let large = best_time(64);
        let ratio = large.as_secs_f64() / small.as_secs_f64().max(f64::MIN_POSITIVE);
        assert!(
            ratio < 48.0,
            "n=64 took {large:?}, n=16 took {small:?}: ratio {ratio:.1}"
        );
    }

    /// Exercise both mask callers and both orders without stopping
    /// at the first failure, so inversions report every affected case and path.
    fn assert_masked_on_all_paths(cases: &[(&str, &[&str])]) {
        assert_output_on_all_paths(cases, "********");
    }

    fn assert_output_on_all_paths(cases: &[(&str, &[&str])], expected: &str) {
        let mut failures = Vec::new();
        for &(text, raw_secrets) in cases {
            let mut secrets = raw_secrets
                .iter()
                .copied()
                .map(SecretString::from)
                .collect::<Vec<_>>();
            for order in ["forward", "reverse"] {
                failures.extend(
                    outputs_on_all_paths(text, &secrets)
                        .into_iter()
                        .filter(|(_, actual)| actual != expected)
                        .map(|(path, actual)| {
                            format!(
                                "{text:?} ({order}, {path}): expected {expected:?}, actual {actual:?}"
                            )
                        }),
                );
                secrets.reverse();
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// Masks `text` through each caller: plain text and a JSON string value.
    fn outputs_on_all_paths(text: &str, secrets: &[SecretString]) -> [(&'static str, String); 2] {
        let plain = PreparedSecrets::new(secrets).mask(text, false).into_owned();
        let mut json = serde_json::json!({"message": text});
        PreparedSecrets::new(secrets).redact_json(&mut json);
        let json = json
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string();
        [("plain", plain), ("json", json)]
    }

    #[test]
    fn request_secret_form_ranges_include_self_overlaps() {
        assert_output_on_all_paths(
            &[
                ("value=aaa%61", &["aa"]),
                ("value=ababa%62a", &["aba"]),
                ("value=ééé%C3%A9", &["éé"]),
            ],
            "value=********",
        );
    }

    #[test]
    fn request_secret_recreated_by_mask_is_masked_whole() {
        assert_masked_on_all_paths(&[
            ("aXb", &["X", "a********b"]),
            ("aX%62", &["X", "a********b"]),
            ("safe aXb tail", &["X", "a********b"]),
            ("abtail", &["ab", "*tail"]),
            (r"aX\nb", &["X", "a********\nb"]),
        ]);
    }

    #[test]
    fn request_secret_form_ranges_use_the_original_text() {
        let cases: &[(&str, &[&str], &str)] = &[
            ("value=aX%62", &["ab", "X"], "value=a********%62"),
            ("aX%62=value", &["ab", "X"], "a********%62=value"),
            (r#"value=a\"%62"#, &["ab", "\""], "value=a********%62"),
            ("value=a%62", &["ab", "%62"], "value=********"),
            ("safe a%62 tail", &["ab", "%"], "safe ******** tail"),
            (
                "user=bob&password=hunter2",
                &["hunter2"],
                "user=bob&password=********",
            ),
        ];
        let mut failures = Vec::new();
        for (text, secrets, expected) in cases {
            let mut secrets = secrets
                .iter()
                .copied()
                .map(SecretString::from)
                .collect::<Vec<_>>();
            for order in ["forward", "reverse"] {
                let actual = PreparedSecrets::new(&secrets)
                    .mask(text, false)
                    .into_owned();
                if actual != *expected {
                    failures.push(format!(
                        "{text:?} ({order}): expected {expected:?}, actual {actual:?}"
                    ));
                }
                secrets.reverse();
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}

#[cfg(test)]
mod properties;
