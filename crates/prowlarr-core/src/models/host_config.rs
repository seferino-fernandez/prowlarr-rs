//! Host-level configuration for a Prowlarr instance.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::redact::MASKED_VALUE;
use crate::{ExposeSecret, SecretString, models};
use serde::{Deserialize, Serialize};
use std::fmt;

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Configures networking, authentication, updates, proxies, backups, and retention.
pub struct HostConfig {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::HostConfigId>,
    /// Upstream `bindAddress` property; missing and null both mean absent.
    pub bind_address: Option<String>,
    /// Upstream `port` property.
    pub port: Option<i32>,
    /// Upstream `sslPort` property.
    pub ssl_port: Option<i32>,
    /// Upstream `enableSsl` property.
    pub enable_ssl: Option<bool>,
    /// Upstream `launchBrowser` property.
    pub launch_browser: Option<bool>,
    /// Upstream `authenticationMethod` property.
    pub authentication_method: Option<models::AuthenticationType>,
    /// Upstream `authenticationRequired` property.
    pub authentication_required: Option<models::AuthenticationRequiredType>,
    /// Upstream `analyticsEnabled` property.
    pub analytics_enabled: Option<bool>,
    /// Upstream `username` property; missing and null both mean absent.
    pub username: Option<String>,
    /// Upstream `password` property; missing and null both mean absent.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    #[serde(serialize_with = "super::secret_serde::serialize")]
    pub password: Option<SecretString>,
    /// Upstream `passwordConfirmation` property; missing and null both mean absent.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    #[serde(serialize_with = "super::secret_serde::serialize")]
    pub password_confirmation: Option<SecretString>,
    /// Upstream `logLevel` property; missing and null both mean absent.
    pub log_level: Option<String>,
    /// Upstream `logSizeLimit` property.
    pub log_size_limit: Option<i32>,
    /// Upstream `consoleLogLevel` property; missing and null both mean absent.
    pub console_log_level: Option<String>,
    /// Upstream `branch` property; missing and null both mean absent.
    pub branch: Option<String>,
    /// Upstream `apiKey` property; missing and null both mean absent.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    #[serde(serialize_with = "super::secret_serde::serialize")]
    pub api_key: Option<SecretString>,
    /// Upstream `sslCertPath` property; missing and null both mean absent.
    pub ssl_cert_path: Option<String>,
    /// Upstream `sslCertPassword` property; missing and null both mean absent.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    #[serde(serialize_with = "super::secret_serde::serialize")]
    pub ssl_cert_password: Option<SecretString>,
    /// Upstream `urlBase` property; missing and null both mean absent.
    pub url_base: Option<String>,
    /// Upstream `instanceName` property; missing and null both mean absent.
    pub instance_name: Option<String>,
    /// Upstream `applicationUrl` property; missing and null both mean absent.
    pub application_url: Option<String>,
    /// Upstream `updateAutomatically` property.
    pub update_automatically: Option<bool>,
    /// Upstream `updateMechanism` property.
    pub update_mechanism: Option<models::UpdateMechanism>,
    /// Upstream `updateScriptPath` property; missing and null both mean absent.
    pub update_script_path: Option<String>,
    /// Upstream `proxyEnabled` property.
    pub proxy_enabled: Option<bool>,
    /// Upstream `proxyType` property.
    pub proxy_type: Option<models::ProxyType>,
    /// Upstream `proxyHostname` property; missing and null both mean absent.
    pub proxy_hostname: Option<String>,
    /// Upstream `proxyPort` property.
    pub proxy_port: Option<i32>,
    /// Upstream `proxyUsername` property; missing and null both mean absent.
    pub proxy_username: Option<String>,
    /// Upstream `proxyPassword` property; missing and null both mean absent.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    #[serde(serialize_with = "super::secret_serde::serialize")]
    pub proxy_password: Option<SecretString>,
    /// Upstream `proxyBypassFilter` property; missing and null both mean absent.
    pub proxy_bypass_filter: Option<String>,
    /// Upstream `proxyBypassLocalAddresses` property.
    pub proxy_bypass_local_addresses: Option<bool>,
    /// Upstream `certificateValidation` property.
    pub certificate_validation: Option<models::CertificateValidationType>,
    /// Upstream `backupFolder` property; missing and null both mean absent.
    pub backup_folder: Option<String>,
    /// Upstream `backupInterval` property.
    pub backup_interval: Option<i32>,
    /// Upstream `backupRetention` property.
    pub backup_retention: Option<i32>,
    /// Upstream `historyCleanupDays` property.
    pub history_cleanup_days: Option<i32>,
    /// Upstream `trustCgnatIpAddresses` property.
    pub trust_cgnat_ip_addresses: Option<bool>,
    /// Upstream `allowedHosts` property; missing and null both mean absent.
    pub allowed_hosts: Option<String>,
    /// Upstream `trustedNetworks` property; missing and null both mean absent.
    pub trusted_networks: Option<String>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}

impl fmt::Debug for HostConfig {
    #[expect(
        clippy::too_many_lines,
        reason = "one entry per upstream field; the exhaustive pattern makes a new field a compile error"
    )]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            id,
            bind_address,
            port,
            ssl_port,
            enable_ssl,
            launch_browser,
            authentication_method,
            authentication_required,
            analytics_enabled,
            username,
            password,
            password_confirmation,
            log_level,
            log_size_limit,
            console_log_level,
            branch,
            api_key,
            ssl_cert_path,
            ssl_cert_password,
            url_base,
            instance_name,
            application_url,
            update_automatically,
            update_mechanism,
            update_script_path,
            proxy_enabled,
            proxy_type,
            proxy_hostname,
            proxy_port,
            proxy_username,
            proxy_password,
            proxy_bypass_filter,
            proxy_bypass_local_addresses,
            certificate_validation,
            backup_folder,
            backup_interval,
            backup_retention,
            history_cleanup_days,
            trust_cgnat_ip_addresses,
            allowed_hosts,
            trusted_networks,
            extra,
        } = self;
        f.debug_struct("HostConfig")
            .field("id", id)
            .field("bind_address", bind_address)
            .field("port", port)
            .field("ssl_port", ssl_port)
            .field("enable_ssl", enable_ssl)
            .field("launch_browser", launch_browser)
            .field("authentication_method", authentication_method)
            .field("authentication_required", authentication_required)
            .field("analytics_enabled", analytics_enabled)
            .field("username", username)
            .field("password", &masked(password.as_ref()))
            .field(
                "password_confirmation",
                &masked(password_confirmation.as_ref()),
            )
            .field("log_level", log_level)
            .field("log_size_limit", log_size_limit)
            .field("console_log_level", console_log_level)
            .field("branch", branch)
            .field("api_key", &masked(api_key.as_ref()))
            .field("ssl_cert_path", ssl_cert_path)
            .field("ssl_cert_password", &masked(ssl_cert_password.as_ref()))
            .field("url_base", url_base)
            .field("instance_name", instance_name)
            .field("application_url", application_url)
            .field("update_automatically", update_automatically)
            .field("update_mechanism", update_mechanism)
            .field("update_script_path", update_script_path)
            .field("proxy_enabled", proxy_enabled)
            .field("proxy_type", proxy_type)
            .field("proxy_hostname", proxy_hostname)
            .field("proxy_port", proxy_port)
            .field("proxy_username", proxy_username)
            .field("proxy_password", &masked(proxy_password.as_ref()))
            .field("proxy_bypass_filter", proxy_bypass_filter)
            .field("proxy_bypass_local_addresses", proxy_bypass_local_addresses)
            .field("certificate_validation", certificate_validation)
            .field("backup_folder", backup_folder)
            .field("backup_interval", backup_interval)
            .field("backup_retention", backup_retention)
            .field("history_cleanup_days", history_cleanup_days)
            .field("trust_cgnat_ip_addresses", trust_cgnat_ip_addresses)
            .field("allowed_hosts", allowed_hosts)
            .field("trusted_networks", trusted_networks)
            .field("extra", extra)
            .finish()
    }
}

impl PartialEq for HostConfig {
    #[expect(
        clippy::too_many_lines,
        reason = "one comparison per upstream field; the exhaustive pattern makes a new field a compile error"
    )]
    fn eq(&self, other: &Self) -> bool {
        let Self {
            id,
            bind_address,
            port,
            ssl_port,
            enable_ssl,
            launch_browser,
            authentication_method,
            authentication_required,
            analytics_enabled,
            username,
            password,
            password_confirmation,
            log_level,
            log_size_limit,
            console_log_level,
            branch,
            api_key,
            ssl_cert_path,
            ssl_cert_password,
            url_base,
            instance_name,
            application_url,
            update_automatically,
            update_mechanism,
            update_script_path,
            proxy_enabled,
            proxy_type,
            proxy_hostname,
            proxy_port,
            proxy_username,
            proxy_password,
            proxy_bypass_filter,
            proxy_bypass_local_addresses,
            certificate_validation,
            backup_folder,
            backup_interval,
            backup_retention,
            history_cleanup_days,
            trust_cgnat_ip_addresses,
            allowed_hosts,
            trusted_networks,
            extra,
        } = self;
        *id == other.id
            && *bind_address == other.bind_address
            && *port == other.port
            && *ssl_port == other.ssl_port
            && *enable_ssl == other.enable_ssl
            && *launch_browser == other.launch_browser
            && *authentication_method == other.authentication_method
            && *authentication_required == other.authentication_required
            && *analytics_enabled == other.analytics_enabled
            && *username == other.username
            && same_secret(password.as_ref(), other.password.as_ref())
            && same_secret(
                password_confirmation.as_ref(),
                other.password_confirmation.as_ref(),
            )
            && *log_level == other.log_level
            && *log_size_limit == other.log_size_limit
            && *console_log_level == other.console_log_level
            && *branch == other.branch
            && same_secret(api_key.as_ref(), other.api_key.as_ref())
            && *ssl_cert_path == other.ssl_cert_path
            && same_secret(ssl_cert_password.as_ref(), other.ssl_cert_password.as_ref())
            && *url_base == other.url_base
            && *instance_name == other.instance_name
            && *application_url == other.application_url
            && *update_automatically == other.update_automatically
            && *update_mechanism == other.update_mechanism
            && *update_script_path == other.update_script_path
            && *proxy_enabled == other.proxy_enabled
            && *proxy_type == other.proxy_type
            && *proxy_hostname == other.proxy_hostname
            && *proxy_port == other.proxy_port
            && *proxy_username == other.proxy_username
            && same_secret(proxy_password.as_ref(), other.proxy_password.as_ref())
            && *proxy_bypass_filter == other.proxy_bypass_filter
            && *proxy_bypass_local_addresses == other.proxy_bypass_local_addresses
            && *certificate_validation == other.certificate_validation
            && *backup_folder == other.backup_folder
            && *backup_interval == other.backup_interval
            && *backup_retention == other.backup_retention
            && *history_cleanup_days == other.history_cleanup_days
            && *trust_cgnat_ip_addresses == other.trust_cgnat_ip_addresses
            && *allowed_hosts == other.allowed_hosts
            && *trusted_networks == other.trusted_networks
            && *extra == other.extra
    }
}

/// Prints [`MASKED_VALUE`] in place of a secret.
struct Masked;

impl fmt::Debug for Masked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(MASKED_VALUE)
    }
}

fn masked(secret: Option<&SecretString>) -> Option<Masked> {
    secret.map(|_| Masked)
}

fn same_secret(left: Option<&SecretString>, right: Option<&SecretString>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left.expose_secret() == right.expose_secret(),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}
