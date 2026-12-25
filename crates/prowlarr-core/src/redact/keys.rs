//! Decides whether a key name is credential-like.

use super::free_text::is_part_separator;

/// The sensitive keys, in lower case and without `-` and `_`.
const SENSITIVE_KEYS: [&str; 12] = [
    "apikey",
    "apitoken",
    "authkey",
    "password",
    "passwordconfirmation",
    "sslcertpassword",
    "proxypassword",
    "passkey",
    "rsskey",
    "secret",
    "token",
    "torrentpass",
];

/// Text in the name of a provider field that holds a credential, in lower
/// case and without `-` and `_`.
const CREDENTIAL_FIELD_WORDS: [&str; 9] = [
    "2fa",
    "apikey",
    "authkey",
    "cookie",
    "pass",
    "secret",
    "token",
    "twofactor",
    "webhook",
];

/// Whole names of provider fields that hold a credential, written like
/// [`CREDENTIAL_FIELD_WORDS`]. `mamid` is a tracker's session cookie.
const CREDENTIAL_FIELD_NAMES: [&str; 3] = ["mamid", "pin", "rsskey"];

/// Whether the name of a provider field, such as `passkey` or `2facode`,
/// marks its value as a credential.
///
/// Prowlarr's indexer definitions mark most passwords, API keys and cookies
/// with the `normal` privacy, so the name has to say it. This is wider than
/// [`is_sensitive_key`], which also reads ordinary text, where `pass: no` or
/// `cookie: expired` holds nothing to hide.
pub(super) fn is_credential_field_name(name: &str) -> bool {
    let name = name
        .chars()
        .filter(|character| !matches!(character, '-' | '_'))
        .map(|character| character.to_ascii_lowercase())
        .collect::<String>();
    CREDENTIAL_FIELD_NAMES.contains(&name.as_str())
        || CREDENTIAL_FIELD_WORDS
            .iter()
            .any(|word| name.contains(word))
}

/// The length of the longest of the [`SENSITIVE_KEYS`].
const LONGEST_SENSITIVE_KEY: usize = {
    let mut longest = 0;
    let mut rest = SENSITIVE_KEYS.as_slice();
    while let [key, after @ ..] = rest {
        if key.len() > longest {
            longest = key.len();
        }
        rest = after;
    }
    longest
};

/// Matches a sensitive key, or a compound or header name that ends in one.
///
/// This is the one rule wherever a key name decides masking: object members
/// in structured JSON, request-secret collection, `test_all` property names,
/// URL query and path components, and free text.
///
/// A leading `x-` or `x_` is dropped and the name is split into parts at
/// `-` and `_`, and before a capital that follows a small letter or a digit.
/// The name matches when its parts, or some trailing run of them, joined, are
/// a sensitive key, compared in any case. So `X-Api-Key` names `apikey`, and
/// `access_token`, `accessToken` and `X-Auth-Token` end in `token`, but
/// `mytoken` and `authtoken` have no part boundary before `token`.
///
/// The name is read backwards, without `-` and `_`, into a buffer as long as
/// the longest sensitive key, and each trailing run that starts a part is
/// compared as it is read, so nothing is allocated.
pub(super) fn is_sensitive_key(key: &str) -> bool {
    let name = key
        .get(..2)
        .filter(|prefix| prefix.eq_ignore_ascii_case("x-") || prefix.eq_ignore_ascii_case("x_"))
        .and_then(|_| key.get(2..))
        .unwrap_or(key);
    let bytes = name.as_bytes();
    let mut tail = [0_u8; LONGEST_SENSITIVE_KEY];
    let mut tail_start = tail.len();
    for (index, &byte) in bytes.iter().enumerate().rev() {
        if is_part_separator(byte) {
            continue;
        }
        let Some(start) = tail_start.checked_sub(1) else {
            return false;
        };
        tail_start = start;
        if let Some(slot) = tail.get_mut(start) {
            *slot = byte;
        }
        let starts_part = index
            .checked_sub(1)
            .and_then(|before| bytes.get(before))
            .is_none_or(|&before| {
                is_part_separator(before)
                    || (byte.is_ascii_uppercase()
                        && (before.is_ascii_lowercase() || before.is_ascii_digit()))
            });
        if starts_part
            && tail.get(start..).is_some_and(|run| {
                SENSITIVE_KEYS
                    .iter()
                    .any(|sensitive| sensitive.as_bytes().eq_ignore_ascii_case(run))
            })
        {
            return true;
        }
    }
    false
}

pub(super) fn starts_with_ignore_ascii_case(value: &str, prefix: &str) -> bool {
    value
        .get(..prefix.len())
        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(prefix))
}
