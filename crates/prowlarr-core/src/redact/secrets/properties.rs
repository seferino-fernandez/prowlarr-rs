//! Exhaustive request-secret properties across response paths.
use crate::models::{ProviderTestResult, ProviderValidationFailure};
use crate::{Error, ExposeSecret, SecretString};
use std::fmt::Write as _;

const POOL: [&str; 9] = [
    "hunter2",
    "hunter2&tail",
    "ab",
    "bb",
    "aa",
    "a\\",
    "\nb",
    "p&ss=1+",
    "0123456789abcdef0123456789abcdef",
];

fn texts() -> Vec<String> {
    let mut texts = vec![
        "abb%62",
        "password=hunter%32",
        "rejected password=hunter2&tail",
        "a\\nb",
        "value=aaa%61",
        "safe a%62 tail",
        "password=X&abb%62",
        "safe no credentials",
        "http://user:OTHER@example.invalid/path",
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<Vec<_>>();
    for secret in POOL {
        let escaped = serde_json::to_string(secret).unwrap();
        let escaped = escaped
            .strip_prefix('"')
            .unwrap()
            .strip_suffix('"')
            .unwrap();
        let encoded = secret.bytes().fold(String::new(), |mut encoded, byte| {
            write!(encoded, "%{byte:02X}").unwrap();
            encoded
        });
        texts.extend([
            format!("prefix {secret} suffix"),
            format!("prefix {escaped} suffix"),
            format!("prefix {encoded} suffix"),
            format!("mixed {secret} / {escaped} / {encoded} end"),
            format!("https://user:{encoded}@example.invalid/path?q={secret}"),
        ]);
    }
    texts
}

fn orders() -> Vec<Vec<SecretString>> {
    fn visit(order: &mut Vec<usize>, result: &mut Vec<Vec<SecretString>>) {
        result.push(order.iter().map(|&i| SecretString::from(POOL[i])).collect());
        if order.len() == 3 {
            return;
        }
        for i in 0..POOL.len() {
            if !order.contains(&i) {
                order.push(i);
                visit(order, result);
                order.pop();
            }
        }
    }
    let mut result = Vec::new();
    visit(&mut Vec::new(), &mut result);
    result
}

fn outputs(text: &str, secrets: &[SecretString]) -> [String; 4] {
    let secrets = &super::PreparedSecrets::new(secrets);
    let api = |body: &str| {
        let Error::Api(error) = Error::api_with_secrets(500, body, secrets) else {
            panic!("API error")
        };
        error.message().to_string()
    };
    let plain = api(text);
    let json = api(&serde_json::json!({"message": text}).to_string());
    let mut success = serde_json::json!({"message": text});
    secrets.scrub_json(&mut success);
    let mut provider = ProviderTestResult {
        is_valid: false,
        failures: vec![ProviderValidationFailure {
            property_name: "BaseUrl".into(),
            error_message: text.into(),
        }],
    };
    super::scrub_provider_test_result(&mut provider, secrets);
    [
        plain,
        json,
        success["message"].as_str().unwrap().to_string(),
        provider.failures.remove(0).error_message,
    ]
}

fn assert_no_secret(output: &str, secrets: &[SecretString]) {
    // Independent, deliberately naive oracle: no production matcher or ranges.
    let mut decoded = Vec::new();
    let mut bytes = output.bytes().peekable();
    while let Some(byte) = bytes.next() {
        let mut trial = bytes.clone();
        if byte == b'%'
            && let (Some(high), Some(low)) = (trial.next(), trial.next())
            && let (Some(high), Some(low)) =
                ((high as char).to_digit(16), (low as char).to_digit(16))
        {
            decoded.push(u8::try_from((high << 4) | low).unwrap());
            bytes = trial;
            continue;
        }
        decoded.push(if byte == b'+' { b' ' } else { byte });
    }
    for secret in secrets {
        let raw = secret.expose_secret();
        let escaped = serde_json::to_string(raw).unwrap();
        let escaped = escaped
            .strip_prefix('"')
            .unwrap()
            .strip_suffix('"')
            .unwrap();
        assert!(!output.contains(raw), "raw secret {raw:?} in {output:?}");
        assert!(
            !output.contains(escaped),
            "escaped secret {raw:?} in {output:?}"
        );
        assert!(
            !decoded
                .windows(raw.len())
                .any(|window| window == raw.as_bytes()),
            "decoded secret {raw:?} in {output:?}"
        );
    }
}

#[test]
fn exhaustive_secret_orders_and_representations() {
    let orders = orders();
    for text in texts() {
        let mut expected = std::collections::BTreeMap::new();
        for secrets in &orders {
            let actual = outputs(&text, secrets);
            let mut key = secrets
                .iter()
                .map(ExposeSecret::expose_secret)
                .collect::<Vec<_>>();
            key.sort_unstable();
            if let Some(first) = expected.get(&key) {
                assert_eq!(&actual, first, "order changed output for {text:?}, {key:?}");
            } else {
                expected.insert(key, actual.clone());
            }
            for output in actual {
                assert_no_secret(&output, secrets);
            }
        }
    }
}

#[test]
fn encoded_overlap_is_wholly_masked_on_four_paths() {
    for order in [["ab", "bb"], ["bb", "ab"]] {
        assert_eq!(
            outputs("abb%62", &order.map(SecretString::from)),
            ["********"; 4]
        );
    }
}

#[test]
fn encoded_secret_retains_diagnostics_on_four_paths() {
    assert_eq!(
        outputs("password=hunter%32", &[SecretString::from("hunter2")]),
        ["password=********"; 4]
    );
}

#[test]
fn containing_secret_tail_is_hidden_on_four_paths() {
    for order in [["hunter2", "hunter2&tail"], ["hunter2&tail", "hunter2"]] {
        assert_eq!(
            outputs(
                "rejected password=hunter2&tail",
                &order.map(SecretString::from)
            ),
            ["rejected password=********"; 4]
        );
    }
}

#[test]
fn mask_recreated_secret_is_wholly_masked_on_four_paths() {
    for order in [["X", "a********b"], ["a********b", "X"]] {
        assert_eq!(
            outputs("safe aX%62 tail", &order.map(SecretString::from)),
            ["********"; 4]
        );
    }
}

#[test]
fn form_view_preserves_delimiters_and_invalid_bytes() {
    let secrets = [SecretString::from("p&ss=1+")];
    assert_eq!(
        outputs("prefix p%26ss%3D1%2B suffix", &secrets),
        ["prefix ******** suffix"; 4]
    );
    assert_eq!(
        outputs("bad %FF p%26ss%3D1%2B end", &secrets),
        ["bad %FF ******** end"; 4]
    );
}

#[test]
fn request_secret_count_ratio() {
    use std::time::{Duration, Instant};
    let secrets = (0..50)
        .map(|i| SecretString::from(format!("sentinel-{i:03}")))
        .collect::<Vec<_>>();
    let one = super::PreparedSecrets::new(&secrets[..1]);
    let fifty = super::PreparedSecrets::new(&secrets);
    let text = format!(
        "{} sentinel-000",
        "ordinary diagnostic sentinels remain useful.\n".repeat(800)
    );
    assert!(text.len() >= 32_768);
    let mut best = [Duration::MAX; 2];
    let mut samples = [Vec::new(), Vec::new()];
    for _ in 0..7 {
        for (index, prepared) in [&one, &fifty].into_iter().enumerate() {
            let start = Instant::now();
            let output = prepared.mask(std::hint::black_box(&text), false);
            let elapsed = start.elapsed();
            assert!(output.ends_with(" ********"));
            samples[index].push(elapsed);
            best[index] = best[index].min(elapsed);
        }
    }
    assert!(
        best[1] <= best[0] * 3,
        "50-secret masking exceeded 3x on {} bytes: best {best:?}, samples {samples:?}",
        text.len()
    );
}
