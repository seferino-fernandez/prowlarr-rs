//! The HTTP behaviour of the client against a real server: headers,
//! redirects, timeouts, proxies, error bodies, `Retry-After`, multipart
//! uploads and connection failures. Every other test uses the in-memory
//! transport.

#![expect(
    clippy::unwrap_used,
    reason = "a failed setup step or assertion must fail the test"
)]

use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::common::client_for_server;

use prowlarr_core::error::{ConfigError, TimeoutKind};
use prowlarr_core::models::{BackupUpload, DownloadClient, Indexer, IndexerId, LogFileName};
use prowlarr_core::testing::InMemory;
use prowlarr_core::{Config, Error, ForceTest, Method, ProwlarrClient, SecretString};
use serde_json::json;
use tracing::subscriber::DefaultGuard;
use tracing_subscriber::EnvFilter;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn client_for_key(base_url: &str, api_key: &str) -> ProwlarrClient {
    let config = Config {
        base_url: base_url.parse().unwrap(),
        api_key: Some(SecretString::from(api_key)),
        ..Config::default()
    };
    ProwlarrClient::from_config(&config).unwrap()
}

fn secret_representations(secret: &str) -> Vec<String> {
    let json = serde_json::to_string(secret).unwrap();
    let json_escaped = json
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap()
        .to_string();
    let form_pair = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("secret", secret)
        .finish();
    let form_encoded = form_pair.split_once('=').unwrap().1.to_string();
    let percent_encoded = form_encoded.replace('+', "%20");
    vec![
        secret.to_string(),
        json_escaped,
        percent_encoded,
        form_encoded,
    ]
}

fn assert_secret_absent_from_error(error: &Error, secret: &str) {
    let display = error.to_string();
    let debug = format!("{error:?}");
    for representation in secret_representations(secret) {
        assert!(
            !display.contains(&representation),
            "Display leaked {representation:?}: {display}"
        );
        assert!(
            !debug.contains(&representation),
            "Debug leaked {representation:?}: {debug}"
        );
    }
}

/// Loads a config file holding `base_url = "{url}"` with no environment and
/// returns the load error.
fn file_base_url_error(url: &str) -> Error {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), format!("base_url = \"{url}\"\n")).unwrap();
    Config::load_with_env(
        Some(file.path()),
        &prowlarr_core::ConfigOverrides::default(),
        &prowlarr_core::env::MapEnv::new(),
    )
    .unwrap_err()
}

#[test]
fn non_http_base_url_is_rejected_at_config_load() {
    let error = file_base_url_error("ftp://prowlarr.example.test");
    assert!(
        matches!(error, Error::Config(ConfigError::BaseUrlNotHttp)),
        "{error:?}"
    );
    let parse_error = "ftp://prowlarr.example.test"
        .parse::<prowlarr_core::BaseUrl>()
        .unwrap_err();
    assert!(
        matches!(parse_error, ConfigError::BaseUrlNotHttp),
        "{parse_error:?}"
    );
}

/// The error of loading `env` over an empty configuration file, so the file of
/// whoever runs the tests is never read.
fn env_only_error(env: &prowlarr_core::env::MapEnv) -> Error {
    let empty = tempfile::NamedTempFile::new().unwrap();
    Config::load_with_env(
        Some(empty.path()),
        &prowlarr_core::ConfigOverrides::default(),
        env,
    )
    .unwrap_err()
}

#[test]
fn config_rejects_an_unparsable_base_url_at_load() {
    let error = file_base_url_error("not a url");
    assert!(
        matches!(error, Error::Config(ConfigError::InvalidBaseUrl(_))),
        "{error:?}"
    );
    let env = prowlarr_core::env::MapEnv::new().with("PROWLARR_BASE_URL", "not a url");
    let load_error = env_only_error(&env);
    assert!(
        matches!(
            load_error,
            Error::Config(ConfigError::InvalidEnvBaseUrl {
                var: "PROWLARR_BASE_URL",
                ..
            })
        ),
        "{load_error:?}"
    );
}

#[test]
fn empty_configured_api_key_is_rejected() {
    let config = Config {
        base_url: "http://prowlarr.example.test".parse().unwrap(),
        api_key: Some(SecretString::from("")),
        ..Config::default()
    };

    let error = ProwlarrClient::from_config(&config).unwrap_err();
    assert!(
        matches!(error, Error::Config(ConfigError::EmptyApiKey)),
        "{error:?}"
    );
}

#[test]
fn base_url_userinfo_is_rejected_at_config_load_without_echoing_credentials() {
    let url = "http://sentinel-user:sentinel-pass@prowlarr.example.test";
    let from_file = file_base_url_error(url);
    assert!(
        matches!(from_file, Error::Config(ConfigError::BaseUrlHasUserInfo)),
        "{from_file:?}"
    );
    let env = prowlarr_core::env::MapEnv::new().with("PROWLARR_BASE_URL", url);
    let from_env = env_only_error(&env);
    assert!(
        matches!(
            from_env,
            Error::Config(ConfigError::InvalidEnvBaseUrl {
                var: "PROWLARR_BASE_URL",
                ..
            })
        ),
        "{from_env:?}"
    );
    for error in [from_file, from_env] {
        let display = error.to_string();
        let debug = format!("{error:?}");
        assert!(!display.contains("sentinel-user"), "{display}");
        assert!(!display.contains("sentinel-pass"), "{display}");
        assert!(!debug.contains("sentinel-user"), "{debug}");
        assert!(!debug.contains("sentinel-pass"), "{debug}");
    }
}

#[tokio::test]
async fn normal_routes_normalize_slashes_and_send_header_auth_only() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .and(header("X-Api-Key", "test-key"))
        .and(header(
            "User-Agent",
            format!("prowlarr-rs/{}", env!("CARGO_PKG_VERSION")),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "appName": "Prowlarr",
            "version": "1.2.3"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = client_for_server(&format!("{}/", server.uri())).unwrap();
    let status = client.system().status().await.unwrap();
    assert_eq!(status.app_name.as_deref(), Some("Prowlarr"));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].url.query().is_none());
}

#[tokio::test]
async fn unauthorized_response_becomes_actionable_authentication_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Authentication));
    assert!(error.to_string().contains("PROWLARR_API_KEY"));
}

#[tokio::test]
async fn rate_limit_uses_retry_after_seconds() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::RateLimited { retry_after } if retry_after == Duration::from_secs(7)),
        "{error:?}"
    );
    assert_eq!(error.to_string(), "rate limited; retry after 7s");
}

#[tokio::test]
async fn forbidden_response_is_forbidden() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(403).set_body_string("sentinel-forbidden-body"))
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Forbidden), "{error:?}");
    assert_eq!(
        error.public_message(),
        "Prowlarr refused the request (HTTP 403); check the API key's permissions and any \
         reverse-proxy rules"
    );
    assert!(!format!("{error:?}").contains("sentinel-forbidden-body"));
}

#[tokio::test]
async fn not_found_on_an_identified_resource_names_the_resource() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/indexer/7"))
        .respond_with(ResponseTemplate::new(404).set_body_string("sentinel-missing-body"))
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .indexers()
        .get(IndexerId::new(7).unwrap())
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::NotFound { kind: "indexer", ref id } if id == "7"),
        "{error:?}"
    );
    assert!(error.is_not_found());
    assert_eq!(error.public_message(), "indexer 7 was not found");
}

#[tokio::test]
async fn not_found_on_an_unidentified_route_stays_an_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::Api(ref api) if api.status() == 404),
        "{error:?}"
    );
    assert!(error.is_not_found());
}

#[tokio::test]
async fn unknown_error_bodies_are_bounded_and_credentials_are_redacted() {
    let server = MockServer::start().await;
    let body = format!("upstream echoed test-key {}", "x".repeat(64 * 1024));
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(502).set_body_string(body))
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected API error")
    };
    let message = api.message();
    assert_eq!(api.status(), 502);
    assert!(!message.contains("test-key"));
    assert!(message.contains("exceeded the 8192-byte limit"));
    assert!(message.len() <= 8_300, "body was not bounded");
}

/// Failed provider tests arrive as an HTTP 400 longer than the error cap when
/// many providers fail.
#[tokio::test]
async fn failed_provider_tests_are_read_past_the_error_cap() {
    let server = MockServer::start().await;
    let failure = serde_json::json!({
        "propertyName": "Host",
        "errorMessage": "Unable to connect to the download client",
        "severity": "error"
    });
    let failures = vec![failure; 200];
    let results: Vec<_> = (1..=200)
        .map(|id| serde_json::json!({"id": id, "isValid": false, "validationFailures": [failures[0]]}))
        .collect();
    assert!(serde_json::to_vec(&failures).unwrap().len() > 8 * 1024);
    for (route, body) in [
        ("/api/v1/downloadclient/test", serde_json::json!(failures)),
        ("/api/v1/downloadclient/testall", serde_json::json!(results)),
    ] {
        Mock::given(method("POST"))
            .and(path(route))
            .respond_with(ResponseTemplate::new(400).set_body_json(body))
            .mount(&server)
            .await;
    }
    let client = client_for_server(&server.uri()).unwrap();
    let clients = client.download_clients();

    let tested = clients
        .test(&DownloadClient::default(), ForceTest::No)
        .await
        .unwrap();
    assert_eq!(tested.failures.len(), 200);

    let all = clients.test_all().await.unwrap();
    assert_eq!(all.len(), 200);
    assert!(all.iter().all(|result| !result.is_valid));
}

/// Prowlarr answers a test it cannot run with an HTTP 400 error object, which
/// is an error and not a test result.
#[tokio::test]
async fn an_http_400_error_object_from_a_provider_test_is_an_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(serde_json::json!({"message": "Invalid provider"})),
        )
        .mount(&server)
        .await;
    let client = client_for_server(&server.uri()).unwrap();
    let clients = client.download_clients();

    for error in [
        clients
            .test(&DownloadClient::default(), ForceTest::No)
            .await
            .unwrap_err(),
        clients.test_all().await.unwrap_err(),
    ] {
        assert_eq!(error.to_string(), "API error (400): Invalid provider");
    }
}

#[tokio::test]
async fn truncated_structured_error_fails_closed_without_provider_secrets() {
    let server = MockServer::start().await;
    let body = format!(
        r#"{{"apiKey":"oversized-provider-sentinel","padding":"{}"}}"#,
        "x".repeat(64 * 1024)
    );
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(502).set_body_string(body))
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected API error")
    };
    let message = api.message();
    assert_eq!(
        message,
        "upstream error response exceeded the 8192-byte limit"
    );
    assert!(!message.contains("oversized-provider-sentinel"));
}

#[tokio::test]
async fn invalid_utf8_error_is_bounded_after_lossy_decoding() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(502).set_body_bytes(vec![0xff; 8 * 1024]))
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected API error")
    };
    let message = api.message();
    assert!(message.len() <= 8 * 1024);
    assert!(message.is_char_boundary(message.len()));
}

#[tokio::test]
async fn dense_secret_error_is_bounded_after_redaction_and_message_extraction() {
    let server = MockServer::start().await;
    let body = serde_json::json!({"message": "z".repeat(7_000)}).to_string();
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(502).set_body_string(body))
        .mount(&server)
        .await;

    let error = client_for_key(&server.uri(), "z")
        .system()
        .status()
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected API error")
    };
    let message = api.message();
    assert!(message.len() <= 8 * 1024);
    assert!(!message.contains('z'));
    assert!(message.is_char_boundary(message.len()));
}

#[tokio::test]
async fn dense_structured_secrets_are_bounded_after_json_serialization() {
    let server = MockServer::start().await;
    let body = serde_json::Value::Array(
        (0..500)
            .map(|_| serde_json::json!({"apiKey": "x"}))
            .collect(),
    );
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(502).set_body_json(body))
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected API error")
    };
    let message = api.message();
    assert!(message.len() <= 8 * 1024);
    assert!(!message.contains(r#""apiKey":"x""#));
}

#[tokio::test]
async fn configured_key_text_cannot_disable_structural_provider_redaction() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(502).set_body_json(serde_json::json!({
            "apiKey": "structural-provider-sentinel",
            "padding": "safe"
        })))
        .mount(&server)
        .await;

    let error = client_for_key(&server.uri(), "K")
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(!error.to_string().contains("structural-provider-sentinel"));
    assert!(!format!("{error:?}").contains("structural-provider-sentinel"));
}

#[tokio::test]
async fn nested_message_redacts_escaped_and_encoded_configured_key() {
    let server = MockServer::start().await;
    let secret = r#"header"quote\slash +sentinel"#;
    let representations = secret_representations(secret);
    let echoed = representations.join(" | ");
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .and(header("X-Api-Key", secret))
        .respond_with(ResponseTemplate::new(502).set_body_json(serde_json::json!({
            "error": {"message": echoed}
        })))
        .mount(&server)
        .await;

    let error = client_for_key(&server.uri(), secret)
        .system()
        .status()
        .await
        .unwrap_err();
    assert_secret_absent_from_error(&error, secret);
}

#[tokio::test]
async fn malformed_json_includes_the_route_context() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("Content-Type", "application/json")
                .set_body_string("{not-json"),
        )
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        Error::Deserialization { endpoint, .. }
            if endpoint == "/api/v1/system/status"
    ));
    assert!(error.to_string().contains("/api/v1/system/status"));
}

#[tokio::test]
async fn provider_test_deserialization_error_omits_body_values() {
    let sentinel = "sentinel-provider-secret";
    for body in [serde_json::json!(sentinel), serde_json::json!([sentinel])] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/downloadclient/test"))
            .respond_with(ResponseTemplate::new(400).set_body_json(body))
            .mount(&server)
            .await;

        let client = client_for_server(&server.uri()).unwrap();
        let error = client
            .download_clients()
            .test(&DownloadClient::default(), ForceTest::No)
            .await
            .unwrap_err();

        assert_deserialization_omits(&error, sentinel, "/api/v1/downloadclient/test");
    }
}

#[tokio::test]
async fn json_decode_error_omits_body_values() {
    let sentinel = "sentinel-tag-secret";
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/tag"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!([{"id": sentinel}])),
        )
        .mount(&server)
        .await;

    let client = client_for_server(&server.uri()).unwrap();
    let error = client.tags().list().await.unwrap_err();

    assert_deserialization_omits(&error, sentinel, "/api/v1/tag");
}

/// The key deliberately equals "sequence", text the redaction keeps, so only the secret scrub removes it.
#[tokio::test]
async fn json_decode_error_scrubs_configured_api_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/tag"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!("not-a-list")))
        .mount(&server)
        .await;

    let client = client_for_key(&server.uri(), "sequence");
    let error = client.tags().list().await.unwrap_err();

    assert_api_key_scrubbed(&error, "/api/v1/tag");
}

/// The key deliberately equals "sequence", text the redaction keeps, so only the secret scrub removes it.
#[tokio::test]
async fn provider_test_decode_error_scrubs_configured_api_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/downloadclient/test"))
        .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!("not-a-list")))
        .mount(&server)
        .await;

    let client = client_for_key(&server.uri(), "sequence");
    let error = client
        .download_clients()
        .test(&DownloadClient::default(), ForceTest::No)
        .await
        .unwrap_err();

    assert_api_key_scrubbed(&error, "/api/v1/downloadclient/test");
}

/// Joins the `Display` of `error` and every error in its source chain.
fn chain_text(error: &Error) -> String {
    let mut text = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

fn assert_api_key_scrubbed(error: &Error, route: &str) {
    assert!(matches!(
        error,
        Error::Deserialization { endpoint, .. } if *endpoint == route
    ));
    let display = chain_text(error);
    assert!(display.contains("********"), "{display}");
    assert!(!display.contains("sequence"), "{display}");
    assert!(!format!("{error:?}").contains("sequence"), "{error:?}");
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        assert!(!cause.to_string().contains("sequence"), "{cause}");
        assert!(!format!("{cause:?}").contains("sequence"), "{cause:?}");
        source = cause.source();
    }
}

fn assert_deserialization_omits(error: &Error, sentinel: &str, route: &str) {
    assert!(matches!(
        error,
        Error::Deserialization { endpoint, .. } if *endpoint == route
    ));
    let display = chain_text(error);
    assert!(display.contains(route), "{display}");
    assert!(display.contains(" at line 1 column "), "{display}");
    assert!(!display.contains(sentinel), "{display}");
    assert!(!format!("{error:?}").contains(sentinel), "{error:?}");
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        assert!(!cause.to_string().contains(sentinel), "{cause}");
        assert!(!format!("{cause:?}").contains(sentinel), "{cause:?}");
        source = cause.source();
    }
}

#[tokio::test]
async fn request_timeout_is_a_timeout_with_an_unknown_outcome() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_secs(600))
                .set_body_json(serde_json::json!({"appName": "too late"})),
        )
        .mount(&server)
        .await;

    let config = Config {
        base_url: server.uri().parse().unwrap(),
        api_key: Some(SecretString::from("test-key")),
        http: prowlarr_core::config::HttpConfig {
            timeout: Duration::from_secs(5),
            ..Config::default().http
        },
        ..Config::default()
    };
    let client = ProwlarrClient::from_config(&config).unwrap();
    tokio::time::pause();
    let error = client.system().status().await.unwrap_err();

    assert!(
        matches!(
            error,
            Error::Timeout {
                kind: TimeoutKind::Request
            }
        ),
        "{error:?}"
    );
    assert!(error.outcome_unknown());
    assert_eq!(
        error.public_message(),
        "Prowlarr did not answer within the request timeout"
    );
}

#[tokio::test]
async fn refused_connection_names_the_cause() {
    // Bound but never listening: the port stays reserved for the whole test,
    // so no concurrent mock server can take it, and connecting is refused.
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let address = socket.local_addr().unwrap();

    let error = client_for_server(&format!("http://{address}"))
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Http(_)), "{error:?}");
    assert!(!error.outcome_unknown());
    assert_eq!(
        error.public_message(),
        "cannot reach Prowlarr: connection refused"
    );
    drop(socket);
}

#[tokio::test]
async fn https_against_plain_http_names_the_tls_handshake() {
    let server = MockServer::start().await;
    let address = server.address();

    let error = client_for_server(&format!("https://{address}"))
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Http(_)), "{error:?}");
    assert_eq!(
        error.public_message(),
        "cannot reach Prowlarr: TLS handshake failed"
    );
}

/// The error of a write whose connection closes once `answer` is sent.
async fn error_after_partial_answer(answer: &'static [u8]) -> Error {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = [0_u8; 4096];
        let _read = stream.read(&mut request).await.unwrap();
        stream.write_all(answer).await.unwrap();
    });

    let client = client_for_server(&base_url).unwrap();
    let error = client
        .commands()
        .cancel(prowlarr_core::models::CommandId::new(5).unwrap())
        .await
        .unwrap_err();
    server.await.unwrap();
    error
}

#[tokio::test]
async fn a_success_body_cut_short_is_a_transport_error_even_when_the_body_is_ignored() {
    let error = error_after_partial_answer(
        b"HTTP/1.1 200 OK\r\nContent-Length: 1048576\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(matches!(error, Error::Http(_)), "{error:?}");
}

#[tokio::test]
async fn a_connection_closed_before_the_answer_is_not_an_unreachable_server() {
    let error = error_after_partial_answer(b"").await;
    assert!(matches!(error, Error::Http(_)), "{error:?}");
    assert!(error.outcome_unknown());
    assert_eq!(error.public_message(), "lost the connection to Prowlarr");
}

#[tokio::test]
async fn an_error_body_cut_short_keeps_its_status_and_drops_the_part_read() {
    let error = error_after_partial_answer(
        b"HTTP/1.1 500 Oops\r\nContent-Length: 100\r\n\r\nrejected test-k",
    )
    .await;
    assert_eq!(
        error.to_string(),
        "API error (500): the error response could not be read"
    );
}

#[test]
fn api_key_that_is_not_a_header_value_is_rejected_without_echoing_it() {
    let key = "line-one-key\nline-two-key";
    let config = Config {
        base_url: "http://prowlarr.example.test".parse().unwrap(),
        api_key: Some(SecretString::from(key)),
        ..Config::default()
    };

    let error = ProwlarrClient::from_config(&config).unwrap_err();
    assert!(
        matches!(error, Error::Config(ConfigError::InvalidApiKey)),
        "{error:?}"
    );
    for text in [error.to_string(), format!("{error:?}")] {
        assert!(!text.contains("line-one-key"), "{text}");
        assert!(!text.contains("line-two-key"), "{text}");
    }
}

#[tokio::test]
async fn cross_origin_redirect_is_not_followed_and_never_reaches_the_target() {
    let origin = MockServer::start().await;
    let target = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&target)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{}/api/v1/system/status", target.uri()).as_str(),
        ))
        .expect(1)
        .mount(&origin)
        .await;

    let error = client_for_server(&origin.uri())
        .unwrap()
        .system()
        .status()
        .await
        .unwrap_err();

    assert!(
        matches!(error, Error::Redirected { status: 302 }),
        "{error:?}"
    );
    assert!(target.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn same_origin_permanent_and_temporary_redirects_are_not_followed() {
    for status in [301_u16, 307, 308] {
        let server = MockServer::start().await;
        Mock::given(path("/moved"))
            .respond_with(ResponseTemplate::new(200))
            .expect(0)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/system/status"))
            .respond_with(ResponseTemplate::new(status).insert_header("Location", "/moved"))
            .expect(1)
            .mount(&server)
            .await;

        let error = client_for_server(&server.uri())
            .unwrap()
            .system()
            .status()
            .await
            .unwrap_err();

        assert!(
            matches!(error, Error::Redirected { status: got } if got == status),
            "{status}: {error:?}"
        );
    }
}

#[tokio::test]
async fn redirect_error_and_client_never_show_the_api_key_or_location() {
    let key = "redirect-secret-key-51c0";
    let location = "https://user:location-password@attacker.example/steal?apikey=leak-token";
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .and(header("X-Api-Key", key))
        .respond_with(ResponseTemplate::new(302).insert_header("Location", location))
        .expect(1)
        .mount(&server)
        .await;

    let client = client_for_key(&server.uri(), key);
    let client_debug = format!("{client:?}");
    assert!(!client_debug.contains(key), "{client_debug}");

    let error = client.system().status().await.unwrap_err();
    assert_eq!(
        error.to_string(),
        "Prowlarr answered with a redirect (HTTP 302); check the base URL"
    );
    assert_eq!(error.public_message(), error.to_string());
    assert_secret_absent_from_error(&error, key);
    for text in [
        error.to_string(),
        format!("{error:?}"),
        error.public_message().into_owned(),
    ] {
        for fragment in ["attacker.example", "location-password", "leak-token"] {
            assert!(!text.contains(fragment), "{fragment} leaked: {text}");
        }
    }
}

#[tokio::test]
async fn dot_segments_are_rejected_before_any_request_is_sent() {
    let server = MockServer::start().await;
    let client = client_for_server(&server.uri()).unwrap();

    let error = client
        .indexers()
        .action("..", &Indexer::default())
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::InvalidInput { field: "path", .. }),
        "{error:?}"
    );
    let log_file_error = LogFileName::new("..").unwrap_err();
    assert!(
        matches!(log_file_error, Error::InvalidInput { .. }),
        "{log_file_error:?}"
    );

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn malformed_json_names_the_route_template_not_the_concrete_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/indexer/7"))
        .respond_with(ResponseTemplate::new(200).set_body_raw("{not-json", "application/json"))
        .expect(1)
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .indexers()
        .get(IndexerId::new(7).unwrap())
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            Error::Deserialization {
                endpoint: "/api/v1/indexer/{id}",
                ..
            }
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn base_url_path_prefix_is_kept_in_front_of_the_route() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/prowlarr/api/v1/system/status"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"appName": "Prowlarr"})),
        )
        .expect(1)
        .mount(&server)
        .await;

    let status = client_for_server(&format!("{}/prowlarr", server.uri()))
        .unwrap()
        .system()
        .status()
        .await
        .unwrap();

    assert_eq!(status.app_name.as_deref(), Some("Prowlarr"));
}

/// A client whose request timeout is far shorter than its transfer timeout.
fn client_with_timeouts(base_url: &str) -> ProwlarrClient {
    ProwlarrClient::from_config(&Config {
        base_url: base_url.parse().unwrap(),
        api_key: Some(SecretString::from("test-key")),
        http: prowlarr_core::config::HttpConfig {
            timeout: Duration::from_secs(5),
            transfer_timeout: Duration::from_secs(60),
        },
        ..Config::default()
    })
    .unwrap()
}

/// A [`client_with_timeouts`] that already holds a pooled connection to
/// `server`.
///
/// With time paused, the runtime jumps straight to the earliest timer while
/// the mock server answers on its own thread, so a fresh connection would hit
/// the 10-second connect limit before any longer limit could elapse.
async fn connected_client_with_timeouts(server: &MockServer) -> ProwlarrClient {
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(server)
        .await;
    let client = client_with_timeouts(&server.uri());
    client.system().status().await.unwrap();
    client
}

#[tokio::test]
async fn backup_upload_beyond_the_transfer_timeout_is_a_transfer_timeout() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/system/backup/restore/upload"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(600)))
        .mount(&server)
        .await;
    let client = connected_client_with_timeouts(&server).await;
    let upload = BackupUpload::from_bytes("backup.zip", b"zip".to_vec()).unwrap();
    tokio::time::pause();
    let started = tokio::time::Instant::now();

    let error = client.system().upload_backup(upload).await.unwrap_err();

    assert!(
        matches!(
            error,
            Error::Timeout {
                kind: TimeoutKind::Transfer
            }
        ),
        "{error:?}"
    );
    assert!(started.elapsed() >= Duration::from_secs(60));
}

#[tokio::test]
async fn log_file_read_beyond_the_transfer_timeout_is_a_transfer_timeout() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/log/file/prowlarr.txt"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(600)))
        .mount(&server)
        .await;
    let client = connected_client_with_timeouts(&server).await;
    let name = LogFileName::new("prowlarr.txt").unwrap();
    tokio::time::pause();

    let error = client.logs().file(&name).await.unwrap_err();

    assert!(
        matches!(
            error,
            Error::Timeout {
                kind: TimeoutKind::Transfer
            }
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn ordinary_call_beyond_the_request_timeout_stays_a_request_timeout() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/backup"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(600)))
        .mount(&server)
        .await;
    let client = connected_client_with_timeouts(&server).await;
    tokio::time::pause();
    let started = tokio::time::Instant::now();

    let error = client.system().backups().await.unwrap_err();

    assert!(
        matches!(
            error,
            Error::Timeout {
                kind: TimeoutKind::Request
            }
        ),
        "{error:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(60));
}

#[tokio::test]
async fn an_injected_http_client_sends_the_request_with_the_api_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/system/status"))
        .and(header("X-Injected", "yes"))
        .and(header("X-Api-Key", "test-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .default_headers(reqwest::header::HeaderMap::from_iter([(
            reqwest::header::HeaderName::from_static("x-injected"),
            reqwest::header::HeaderValue::from_static("yes"),
        )]))
        .build()
        .unwrap();
    let client = ProwlarrClient::builder()
        .base_url(server.uri().parse().unwrap())
        .api_key(SecretString::from("test-key"))
        .http_client(http)
        .build()
        .unwrap();

    client.system().status().await.unwrap();
}

#[test]
fn the_builder_rejects_a_missing_or_blank_api_key() {
    let missing = ProwlarrClient::builder().build().unwrap_err();
    assert!(matches!(missing, Error::MissingApiKey), "{missing:?}");

    let blank = ProwlarrClient::builder()
        .api_key(SecretString::from("  "))
        .build()
        .unwrap_err();
    assert!(
        matches!(blank, Error::Config(ConfigError::EmptyApiKey)),
        "{blank:?}"
    );
}

#[tokio::test]
async fn a_raw_request_sends_its_query_pairs_in_order_and_decodes_the_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/tag"))
        .and(header("X-Api-Key", "test-key"))
        .and(wiremock::matchers::body_json(
            serde_json::json!({"label": "new"}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": 3})))
        .expect(1)
        .mount(&server)
        .await;

    let body: serde_json::Value = client_for_server(&server.uri())
        .unwrap()
        .request(Method::POST, ["api", "v1", "tag"])
        .query(&[("zeta", "1"), ("alpha", "2")])
        .query(&[("zeta", "3")])
        .json(&serde_json::json!({"label": "new"}))
        .send()
        .await
        .unwrap();

    assert_eq!(body, serde_json::json!({"id": 3}));
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests[0].url.query(), Some("zeta=1&alpha=2&zeta=3"));
}

#[tokio::test]
async fn a_raw_request_masks_the_api_key_and_body_secrets_in_an_error_body() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/custom"))
        .respond_with(
            ResponseTemplate::new(500)
                .set_body_string("failed for test-key with password body-secret-value"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .request(Method::PUT, ["api", "v1", "custom"])
        .json(&serde_json::json!({"password": "body-secret-value"}))
        .send_empty()
        .await
        .unwrap_err();

    let Error::Api(api) = &error else {
        panic!("expected an API error, got {error:?}")
    };
    assert_eq!(api.status(), 500);
    assert!(api.message().starts_with("failed for "), "{error:?}");
    assert_secret_absent_from_error(&error, "test-key");
    assert_secret_absent_from_error(&error, "body-secret-value");
}

#[tokio::test]
async fn a_raw_request_with_a_dot_segment_is_refused_before_any_request() {
    let server = MockServer::start().await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .request(Method::GET, ["..", "x"])
        .bytes()
        .await
        .unwrap_err();

    assert!(
        matches!(error, Error::InvalidInput { field: "path", .. }),
        "{error:?}"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_raw_decode_error_names_the_route_raw() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/tag/7"))
        .respond_with(ResponseTemplate::new(200).set_body_raw("{not-json", "application/json"))
        .expect(1)
        .mount(&server)
        .await;

    let error = client_for_server(&server.uri())
        .unwrap()
        .request(Method::GET, ["api", "v1", "tag", "7"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            Error::Deserialization {
                endpoint: "(raw)",
                ..
            }
        ),
        "{error:?}"
    );
}

fn multipart_upload_matches(request: &Request, filename: &str, archive_bytes: &[u8]) -> bool {
    let Some(content_type) = request.headers.get("Content-Type") else {
        return false;
    };
    let Ok(content_type) = content_type.to_str() else {
        return false;
    };
    let Some(boundary) = content_type.strip_prefix("multipart/form-data; boundary=") else {
        return false;
    };
    let disposition =
        format!("Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"");
    let mut expected =
        format!("--{boundary}\r\n{disposition}\r\nContent-Type: application/octet-stream\r\n\r\n")
            .into_bytes();
    expected.extend_from_slice(archive_bytes);
    expected.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    content_type.starts_with("multipart/form-data; boundary=")
        && request.body == expected
        && request
            .body
            .windows(disposition.len())
            .filter(|window| *window == disposition.as_bytes())
            .count()
            == 1
}

#[tokio::test]
async fn backup_restore_upload_streams_one_named_part() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/system/backup/restore/upload"))
        .and(|request: &Request| request.url.query().is_none())
        .and(|request: &Request| {
            multipart_upload_matches(request, "backup.zip", b"test-backup-bytes")
        })
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"restartRequired": true})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let stream = futures_util::stream::iter([
        Ok::<_, io::Error>(b"test-backup-".to_vec()),
        Ok::<_, io::Error>(b"bytes".to_vec()),
    ]);
    let upload = BackupUpload::new("backup.zip", reqwest::Body::wrap_stream(stream)).unwrap();

    let result = client_for_server(&server.uri())
        .unwrap()
        .system()
        .upload_backup(upload)
        .await
        .unwrap();

    assert!(result.restart_required);
}

#[tokio::test]
async fn backup_upload_from_bytes_sends_buffered_archive() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/system/backup/restore/upload"))
        .and(|request: &Request| request.url.query().is_none())
        .and(|request: &Request| {
            multipart_upload_matches(request, "backup.db", b"test-backup-bytes")
        })
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"restartRequired": false})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let upload = BackupUpload::from_bytes("backup.db", b"test-backup-bytes".to_vec()).unwrap();

    let result = client_for_server(&server.uri())
        .unwrap()
        .system()
        .upload_backup(upload)
        .await
        .unwrap();

    assert!(!result.restart_required);
}

const TRACE_API_KEY: &str = "trace-api-key-7f3c9a";

/// Shared in-memory sink for formatted tracing output.
#[derive(Clone, Default)]
struct CapturedLogs(Arc<Mutex<Vec<u8>>>);

impl CapturedLogs {
    fn text(&self) -> String {
        let bytes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

impl io::Write for CapturedLogs {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Installs a thread-local subscriber with the CLI's `prowlarr_core` filter.
fn capture() -> (CapturedLogs, DefaultGuard) {
    let captured = CapturedLogs::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new("prowlarr_core=debug"))
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    (captured, tracing::subscriber::set_default(subscriber))
}

fn assert_absent(output: &str, needle: &str) {
    assert!(
        !output.contains(needle),
        "captured output leaked {needle:?}: {output}"
    );
}

#[tokio::test]
async fn transport_failure_emits_event_without_url_or_api_key() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    drop(listener);
    let client = client_for_key(&format!("http://{address}"), TRACE_API_KEY);
    let (captured, _guard) = capture();

    let error = client.system().status().await.unwrap_err();

    assert!(matches!(error, Error::Http(_)), "{error:?}");
    let output = captured.text();
    assert_eq!(output.lines().count(), 1, "expected one event: {output}");
    assert!(
        output.contains(r#"DEBUG call{method=GET route="/api/v1/system/status"}: prowlarr_core"#),
        "{output}"
    );
    assert!(output.contains("request failed"), "{output}");
    assert!(output.contains("elapsed_ms="), "{output}");
    assert!(
        output.contains("error=cannot reach Prowlarr: connection refused"),
        "{output}"
    );
    assert_absent(&output, "status=");
    assert_absent(&output, &address);
    assert_absent(&output, TRACE_API_KEY);
}

#[tokio::test]
async fn a_404_for_one_tag_or_command_names_it() {
    let server = InMemory::new();
    let missing = json!({ "message": "NotFound" });
    server.respond_json(Method::GET, "/api/v1/tag/detail/{id}", 404, &missing);
    server.respond_json(Method::DELETE, "/api/v1/command/{id}", 404, &missing);
    let client = crate::common::client_for(&server);

    let tag = client
        .tags()
        .get_details(prowlarr_core::models::TagId::new(7).unwrap())
        .await
        .unwrap_err();
    let command = client
        .commands()
        .cancel(prowlarr_core::models::CommandId::new(7).unwrap())
        .await
        .unwrap_err();

    assert_eq!(tag.to_string(), "tag 7 was not found");
    assert_eq!(command.to_string(), "command 7 was not found");
}
