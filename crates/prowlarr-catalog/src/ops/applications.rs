//! Application operations beyond the shared provider ones.

use prowlarr_core::client::ApplicationSyncCheck;
use prowlarr_core::{ApplicationSyncCheckOptions, ProwlarrClient};

#[cfg(feature = "cli")]
use super::cli;
#[cfg(feature = "mcp")]
use super::mcp;
use super::spec;
#[cfg(feature = "cli")]
use crate::{CliFace, views};
use crate::{Operation, Policy, Spec};

/// Tests every application and reports which enabled indexers each one is
/// eligible to receive, optionally running and awaiting a sync.
pub struct SyncCheck;

impl Operation for SyncCheck {
    type Params = ApplicationSyncCheckOptions;
    type Output = ApplicationSyncCheck;
    const SPEC: Spec = spec!(
        "applications_sync_check",
        "Check Prowlarr application sync",
        Policy::EXTERNAL_ACTION,
        CliFace {
            long_about: Some(
                "Test every application and show which enabled indexers each one is eligible to receive by its sync level and tags.\n\nAn application with sync level addOnly or fullSync and no tags is eligible for every enabled indexer. One with tags is eligible for the enabled indexers that share at least one tag with it. Prowlarr may still skip an eligible indexer whose settings are invalid, or an application that is failing.",
            ),
            display_order: Some(12),
            ..cli(
                "applications",
                "sync-check",
                "Test every application and show which enabled indexers each one is eligible to receive by its sync level and tags",
                views::APPLICATIONS_SYNC_CHECK
            )
        },
        mcp(
            "prowlarr_check_application_sync",
            "Test every saved application and report, per application, its sync level, tags, test result, and the enabled indexers it is eligible to receive by tag eligibility: an addOnly or fullSync app with no tags receives every enabled indexer, one with tags receives the enabled indexers sharing at least one tag, and a disabled app receives none. Also lists enabled indexers no application receives. Prowlarr may still skip indexers with invalid settings or failing apps. Invalid tests remain structured results; test is null for apps Prowlarr did not test. With sync=true also queues an application indexer sync (full-sync apps drop indexers that no longer match; force_sync sends forceSync) and waits up to timeout_secs (default 60, max 120). Read sync.status: when it is not completed the sync failed or is still running, so follow up with prowlarr_get_command"
        ),
    );

    async fn call(
        client: &ProwlarrClient,
        options: ApplicationSyncCheckOptions,
    ) -> prowlarr_core::Result<ApplicationSyncCheck> {
        client.applications().sync_check(options).await
    }
}

#[cfg(feature = "cli")]
mod cli_args {

    use prowlarr_core::ApplicationSyncCheckOptions;
    use prowlarr_core::client::ApplicationSyncRequest;
    use serde_json::Value;

    use crate::Failure;
    use crate::cli::{CliOperation, Outcome, command_outcome};

    #[derive(Debug, clap::Args)]
    pub struct SyncCheckArgs {
        /// Run an application indexer sync after the checks and wait for it;
        /// full-sync apps drop indexers that no longer match.
        #[arg(long)]
        pub sync: bool,
        /// Send `forceSync: true` with the sync (requires --sync).
        #[arg(long, requires = "sync")]
        pub force_sync: bool,
        /// Seconds to wait for the sync before giving up (requires --sync).
        #[arg(
            long,
            value_name = "SECONDS",
            default_value_t = 300,
            requires = "sync",
            value_parser = clap::value_parser!(u64).range(1..)
        )]
        pub timeout: u64,
    }

    impl CliOperation for super::SyncCheck {
        type Args = SyncCheckArgs;

        fn params(
            args: &SyncCheckArgs,
            _stdin: &mut dyn std::io::Read,
        ) -> Result<ApplicationSyncCheckOptions, Failure> {
            Ok(ApplicationSyncCheckOptions {
                sync: args.sync.then_some(ApplicationSyncRequest {
                    force_sync: args.force_sync,
                    wait: crate::ops::commands::wait_for(args.timeout)?,
                }),
            })
        }

        /// A sync that did not complete decides the outcome; otherwise any
        /// invalid application test fails it.
        fn outcome(args: &SyncCheckArgs, output: &Value) -> Outcome {
            let all_valid = output
                .get("applications")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .all(|application| {
                    application
                        .get("test")
                        .filter(|test| !test.is_null())
                        .is_none_or(|test| {
                            test.get("isValid").and_then(Value::as_bool) == Some(true)
                        })
                });
            let outcome = output
                .get("sync")
                .filter(|value| !value.is_null())
                .map_or(Outcome::Success, |command| {
                    command_outcome(command, "application indexer sync", Some(args.timeout))
                });
            if outcome == Outcome::Success && !all_valid {
                Outcome::Failed("application validation failed".to_string())
            } else {
                outcome
            }
        }
    }
}

#[cfg(feature = "mcp")]
mod mcp_args {
    use std::borrow::Cow;

    use prowlarr_core::ApplicationSyncCheckOptions;
    use prowlarr_core::client::{ApplicationSyncCheck, ApplicationSyncRequest};
    use schemars::{JsonSchema, Schema, SchemaGenerator};
    use serde::Deserialize;

    use crate::Failure;
    use crate::mcp::McpOperation;

    /// Longest sync wait `prowlarr_check_application_sync` accepts, in seconds.
    const MAX_SYNC_TIMEOUT_SECONDS: u32 = 120;
    /// Sync wait used when `timeout_secs` is omitted, in seconds.
    const DEFAULT_SYNC_TIMEOUT_SECONDS: u32 = 60;

    /// Parameters for checking application sync.
    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct SyncCheckParams {
        /// Run an application indexer sync after the checks and wait for it.
        /// Full-sync apps drop indexers that no longer match.
        #[serde(default)]
        sync: bool,
        /// Send `forceSync: true` with the sync. Rejected without `sync`.
        #[serde(default)]
        force_sync: bool,
        /// Seconds to wait for the sync, 1 to 120; defaults to 60. Rejected
        /// without `sync`.
        #[serde(default)]
        #[schemars(range(min = 1, max = 120))]
        timeout_secs: Option<u32>,
    }

    /// Validated `prowlarr_check_application_sync` input. Invalid combinations
    /// fail to deserialize, so rmcp rejects them as invalid params before any
    /// request is sent.
    #[derive(Debug, Deserialize)]
    #[serde(try_from = "SyncCheckParams")]
    pub struct SyncCheckRequest {
        sync: Option<ApplicationSyncRequest>,
    }

    impl TryFrom<SyncCheckParams> for SyncCheckRequest {
        type Error = String;

        fn try_from(params: SyncCheckParams) -> Result<Self, Self::Error> {
            if !params.sync {
                if params.force_sync {
                    return Err("force_sync requires sync".to_string());
                }
                if params.timeout_secs.is_some() {
                    return Err("timeout_secs requires sync".to_string());
                }
                return Ok(Self { sync: None });
            }
            let timeout_secs = params.timeout_secs.unwrap_or(DEFAULT_SYNC_TIMEOUT_SECONDS);
            if !(1..=MAX_SYNC_TIMEOUT_SECONDS).contains(&timeout_secs) {
                return Err(format!(
                    "timeout_secs must be from 1 to {MAX_SYNC_TIMEOUT_SECONDS}"
                ));
            }
            Ok(Self {
                sync: Some(ApplicationSyncRequest {
                    force_sync: params.force_sync,
                    wait: crate::ops::commands::wait_for(u64::from(timeout_secs))
                        .map_err(|error| error.to_string())?,
                }),
            })
        }
    }

    impl JsonSchema for SyncCheckRequest {
        fn schema_name() -> Cow<'static, str> {
            SyncCheckParams::schema_name()
        }

        fn json_schema(generator: &mut SchemaGenerator) -> Schema {
            SyncCheckParams::json_schema(generator)
        }
    }

    impl McpOperation for super::SyncCheck {
        type Args = SyncCheckRequest;
        type Shape = ();
        type Result = ApplicationSyncCheck;
        fn params(request: SyncCheckRequest) -> Result<(ApplicationSyncCheckOptions, ()), Failure> {
            Ok((ApplicationSyncCheckOptions { sync: request.sync }, ()))
        }
        fn result(output: ApplicationSyncCheck, (): ()) -> ApplicationSyncCheck {
            output
        }
    }
}
