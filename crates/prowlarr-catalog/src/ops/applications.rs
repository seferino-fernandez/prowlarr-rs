//! Application operations beyond the shared provider ones.

use prowlarr_core::ProwlarrClient;
use prowlarr_core::client::ApplicationSyncCheck;

#[cfg(feature = "cli")]
use super::cli;
#[cfg(feature = "mcp")]
use super::mcp;
use super::spec;
#[cfg(feature = "cli")]
use crate::{CliFace, views};
use crate::{Operation, Policy, Spec};

/// Tests every application and reports which enabled indexers each one is
/// eligible to receive.
pub struct SyncCheck;

impl Operation for SyncCheck {
    type Params = ();
    type Output = ApplicationSyncCheck;
    const SPEC: Spec = spec!(
        "applications_sync_check",
        "Check Prowlarr application sync",
        Policy::EXTERNAL_ACTION,
        CliFace {
            long_about: Some(
                "Test every application and show which enabled indexers each one is eligible to receive by its sync level and tags.\n\nAn application with sync level addOnly or fullSync and no tags is eligible for every enabled indexer. One with tags is eligible for the enabled indexers that share at least one tag with it. Prowlarr may still skip an eligible indexer whose settings are invalid, or an application that is failing.\n\nThis syncs nothing. To sync, run `prowlarr commands run application-indexer-sync --wait`.",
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
            "Test every saved application and report, per application, its sync level, tags, test result, and the enabled indexers it is eligible to receive by tag eligibility: an addOnly or fullSync app with no tags receives every enabled indexer, one with tags receives the enabled indexers sharing at least one tag, and a disabled app receives none. Also lists enabled indexers no application receives. Prowlarr may still skip indexers with invalid settings or failing apps. Invalid tests remain structured results; test is null for apps Prowlarr did not test. Syncs nothing: to sync, run `application_indexer_sync` with prowlarr_run_command"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<ApplicationSyncCheck> {
        client.applications().sync_check().await
    }
}

#[cfg(feature = "cli")]
mod cli_args {
    use serde_json::Value;

    use crate::Failure;
    use crate::cli::{CliOperation, NoArgs, Outcome};

    impl CliOperation for super::SyncCheck {
        type Args = NoArgs;

        fn params(_args: &NoArgs, _stdin: &mut dyn std::io::Read) -> Result<(), Failure> {
            Ok(())
        }

        /// Any invalid application test fails the check.
        fn outcome(_args: &NoArgs, output: &Value) -> Outcome {
            let all_valid = output
                .get("applications")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|application| application.get("test"))
                .filter(|test| !test.is_null())
                .all(|test| test.get("isValid").and_then(Value::as_bool) == Some(true));
            if all_valid {
                Outcome::Success
            } else {
                Outcome::Failed("application validation failed".to_string())
            }
        }
    }
}

#[cfg(feature = "mcp")]
mod mcp_args {
    use prowlarr_core::client::ApplicationSyncCheck;

    use crate::Failure;
    use crate::mcp::{McpOperation, NoArgs};

    impl McpOperation for super::SyncCheck {
        type Args = NoArgs;
        type Shape = ();
        type Result = ApplicationSyncCheck;
        fn params(_args: NoArgs) -> Result<((), ()), Failure> {
            Ok(((), ()))
        }
        fn result(output: ApplicationSyncCheck, (): ()) -> ApplicationSyncCheck {
            output
        }
    }
}
