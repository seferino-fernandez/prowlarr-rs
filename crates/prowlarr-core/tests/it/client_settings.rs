//! Settings contracts.

mod config_singleton {
    #![expect(
        clippy::unwrap_used,
        reason = "a failed setup step or assertion must fail the test"
    )]

    //! The get and update contract every singleton config shares, run once per
    //! config through the generic config handle.

    use std::fmt::Debug;

    use crate::common::{client_for, json_body, query};
    use prowlarr_core::client::ConfigSingleton;
    use prowlarr_core::models::{
        DownloadClientConfig, DownloadClientConfigId, HostConfig, HostConfigId, UiConfig,
        UiConfigId,
    };
    use prowlarr_core::testing::{InMemory, PreparedBody};
    use prowlarr_core::{Method, SecretString};
    use serde_json::{Value, json};

    const SECRET: &str = "test-host-secret";

    /// Reads and updates `C` at `/api/v1/config/{path}`, whose templates are
    /// `route` and `item_route`. `typed` builds the decoded config with ID 42
    /// and `wire` its JSON, so each check covers the route, the query, the sent
    /// body, and the decoded type.
    #[expect(
        clippy::indexing_slicing,
        reason = "the request count is asserted before indexing"
    )]
    async fn exercise_config<C: ConfigSingleton + PartialEq + Debug>(
        path: &str,
        route: &'static str,
        item_route: &'static str,
        typed: fn() -> C,
        wire: fn() -> Value,
    ) {
        assert_eq!(C::PATH, path);
        let server = InMemory::new();
        server.respond_json(Method::GET, route, 200, &wire());
        server.respond_json(Method::PUT, item_route, 200, &wire());
        let client = client_for(&server);
        let config = client.settings().section::<C>();

        assert_eq!(config.get().await.unwrap(), typed());
        assert_eq!(config.update(&typed()).await.unwrap(), typed());

        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, Method::GET);
        assert_eq!(requests[0].path, format!("/api/v1/config/{path}"));
        assert_eq!(query(&requests[0]), [] as [(&str, &str); 0]);
        assert_eq!(requests[0].body, PreparedBody::None);
        assert_eq!(requests[1].method, Method::PUT);
        assert_eq!(requests[1].path, format!("/api/v1/config/{path}/42"));
        assert_eq!(query(&requests[1]), [] as [(&str, &str); 0]);
        assert_eq!(json_body(&requests[1]), Some(wire()));
    }

    fn host() -> HostConfig {
        let secret = || Some(SecretString::from(SECRET));
        HostConfig {
            id: Some(HostConfigId::new(42).unwrap()),
            instance_name: Some("Prowlarr Test".to_string()),
            api_key: secret(),
            password: secret(),
            password_confirmation: secret(),
            ssl_cert_password: secret(),
            proxy_password: secret(),
            ..HostConfig::default()
        }
    }

    fn host_json() -> Value {
        json!({
            "id": 42,
            "instanceName": "Prowlarr Test",
            "apiKey": SECRET,
            "password": SECRET,
            "passwordConfirmation": SECRET,
            "sslCertPassword": SECRET,
            "proxyPassword": SECRET
        })
    }

    fn ui() -> UiConfig {
        UiConfig {
            id: Some(UiConfigId::new(42).unwrap()),
            theme: Some("dark".to_string()),
            ..UiConfig::default()
        }
    }

    fn ui_json() -> Value {
        json!({"id": 42, "theme": "dark"})
    }

    fn download_client() -> DownloadClientConfig {
        DownloadClientConfig {
            id: Some(DownloadClientConfigId::new(42).unwrap()),
            ..DownloadClientConfig::default()
        }
    }

    fn download_client_json() -> Value {
        json!({"id": 42})
    }

    #[tokio::test]
    async fn host_config_get_and_update_use_the_config_routes() {
        exercise_config(
            "host",
            "/api/v1/config/host",
            "/api/v1/config/host/{id}",
            host,
            host_json,
        )
        .await;
    }

    #[tokio::test]
    async fn ui_config_get_and_update_use_the_config_routes() {
        exercise_config(
            "ui",
            "/api/v1/config/ui",
            "/api/v1/config/ui/{id}",
            ui,
            ui_json,
        )
        .await;
    }

    #[tokio::test]
    async fn download_client_config_get_and_update_use_the_config_routes() {
        exercise_config(
            "downloadclient",
            "/api/v1/config/downloadclient",
            "/api/v1/config/downloadclient/{id}",
            download_client,
            download_client_json,
        )
        .await;
    }
}

mod migrated_host_config {
    //! Contracts for owned host-configuration endpoints.

    use crate::common::{client_for, json_body, query};
    use prowlarr_core::Method;
    use prowlarr_core::models::HostConfig;
    use prowlarr_core::testing::{InMemory, PreparedBody};
    use serde_json::json;

    const PASSWORD: &str = "test-host-password";
    const PASSWORD_CONFIRMATION: &str = "test-host-password-confirmation";
    const API_KEY: &str = "test-host-api-key";
    const SSL_CERT_PASSWORD: &str = "test-host-ssl-cert-password";
    const PROXY_PASSWORD: &str = "test-host-proxy-password";

    #[tokio::test]
    async fn host_config_read_modify_write_keeps_allowed_hosts_and_trusted_networks() {
        let server = InMemory::new();
        let stored = json!({
            "id": 1,
            "instanceName": "Prowlarr Test",
            "allowedHosts": "prowlarr.example.com",
            "trustedNetworks": "192.168.1.0/24"
        });
        let mut expected_body = stored.clone();
        expected_body["instanceName"] = json!("Prowlarr Renamed");
        server.respond_json(Method::GET, "/api/v1/config/host", 200, &stored);
        server.respond_json(Method::PUT, "/api/v1/config/host/{id}", 200, &expected_body);
        let client = client_for(&server);

        let mut host = client.settings().host().get().await.unwrap();
        host.instance_name = Some("Prowlarr Renamed".to_string());
        let result = client.settings().host().update(&host).await.unwrap();

        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, Method::GET);
        assert_eq!(requests[0].path, "/api/v1/config/host");
        assert_eq!(query(&requests[0]), [] as [(&str, &str); 0]);
        assert_eq!(requests[0].body, PreparedBody::None);
        assert_eq!(requests[1].method, Method::PUT);
        assert_eq!(requests[1].path, "/api/v1/config/host/1");
        assert_eq!(query(&requests[1]), [] as [(&str, &str); 0]);
        assert_eq!(json_body(&requests[1]), Some(expected_body));
        assert_eq!(
            result.allowed_hosts,
            Some("prowlarr.example.com".to_string())
        );
        assert_eq!(result.trusted_networks, Some("192.168.1.0/24".to_string()));
    }

    #[tokio::test]
    async fn host_config_errors_redact_each_sensitive_named_field() {
        for (field, secret) in [
            ("password", PASSWORD),
            ("passwordConfirmation", PASSWORD_CONFIRMATION),
            ("apiKey", API_KEY),
            ("sslCertPassword", SSL_CERT_PASSWORD),
            ("proxyPassword", PROXY_PASSWORD),
        ] {
            let server = InMemory::new();
            let mut error_body = json!({});
            error_body[field] = json!(secret);
            server.respond_json(Method::GET, "/api/v1/config/host", 400, &error_body);

            let error = client_for(&server)
                .settings()
                .host()
                .get()
                .await
                .unwrap_err();
            let display = error.to_string();
            let debug = format!("{error:?}");

            let requests = server.requests();
            assert_eq!(requests.len(), 1);
            assert_eq!(requests[0].method, Method::GET);
            assert_eq!(requests[0].path, "/api/v1/config/host");
            assert_eq!(query(&requests[0]), [] as [(&str, &str); 0]);
            assert_eq!(requests[0].body, PreparedBody::None);
            assert!(!display.contains(secret), "Display leaked {field}");
            assert!(!debug.contains(secret), "Debug leaked {field}");
        }
    }

    #[tokio::test]
    async fn host_config_update_errors_redact_every_body_secret_echo() {
        let server = InMemory::new();
        let request_body = json!({
            "id": 1,
            "password": PASSWORD,
            "passwordConfirmation": PASSWORD_CONFIRMATION,
            "apiKey": API_KEY,
            "sslCertPassword": SSL_CERT_PASSWORD,
            "proxyPassword": PROXY_PASSWORD
        });
        let body: HostConfig = serde_json::from_value(request_body.clone()).unwrap();
        let echoed_secrets = [
            PASSWORD,
            PASSWORD_CONFIRMATION,
            API_KEY,
            SSL_CERT_PASSWORD,
            PROXY_PASSWORD,
        ]
        .join(" ");
        server.respond_json(
            Method::PUT,
            "/api/v1/config/host/{id}",
            400,
            &json!({"message": format!("rejected {echoed_secrets}")}),
        );

        let error = client_for(&server)
            .settings()
            .host()
            .update(&body)
            .await
            .unwrap_err();
        let display = error.to_string();
        let debug = format!("{error:?}");

        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, Method::PUT);
        assert_eq!(requests[0].path, "/api/v1/config/host/1");
        assert_eq!(query(&requests[0]), [] as [(&str, &str); 0]);
        assert_eq!(json_body(&requests[0]), Some(request_body));
        for secret in [
            PASSWORD,
            PASSWORD_CONFIRMATION,
            API_KEY,
            SSL_CERT_PASSWORD,
            PROXY_PASSWORD,
        ] {
            assert!(!display.contains(secret));
            assert!(!debug.contains(secret));
        }
    }
}
