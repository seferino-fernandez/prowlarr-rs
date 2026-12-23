//! Allowlisted background-command runs and reads.

#[cfg(any(feature = "cli", feature = "mcp"))]
use std::time::Duration;

use prowlarr_core::client::AllowedCommand;
use prowlarr_core::models::{Command, CommandId};
#[cfg(feature = "mcp")]
use prowlarr_core::models::{CommandOutcome, CommandStatus};
use prowlarr_core::{CommandWaitOptions, ProwlarrClient};
use serde::Serialize;

#[cfg(feature = "mcp")]
use super::mcp;
#[cfg(feature = "cli")]
use super::{cli, with_examples};
use super::{mcp_by_id, spec};
#[cfg(feature = "cli")]
use crate::views;
use crate::{Operation, Policy, Receipt, Spec};

#[cfg(feature = "cli")]
const GROUP: &str = "commands";

/// Time between status reads while an operation waits for a command.
#[cfg(any(feature = "cli", feature = "mcp"))]
const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Waits up to `seconds` for a command, reading it once per second.
#[cfg(any(feature = "cli", feature = "mcp"))]
pub(crate) fn wait_for(seconds: u64) -> prowlarr_core::Result<CommandWaitOptions> {
    CommandWaitOptions::new(POLL_INTERVAL, Duration::from_secs(seconds))
}

/// The command to queue, and how long to wait for it to finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunCommand {
    /// Allowlisted command.
    pub command: AllowedCommand,
    /// How to wait for the command to finish; `None` returns a queued
    /// receipt.
    pub wait: Option<CommandWaitOptions>,
}

/// What running a command returns: a receipt for a command only queued, or
/// the last record of a command waited for.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "mcp", schemars(extend("type" = "object")))]
#[serde(untagged)]
pub enum CommandRun {
    /// The command is queued; nothing waited for it.
    Queued(Receipt),
    /// The last record read while waiting.
    Waited(Box<Command>),
}

/// Queues one allowlisted background command.
pub struct Run;

impl Operation for Run {
    type Params = RunCommand;
    type Output = CommandRun;
    const SPEC: Spec = spec!(
        "commands_run",
        "Run Prowlarr command",
        Policy::DESTRUCTIVE_EXTERNAL_ACTION,
        with_examples(
            cli(
                GROUP,
                "run",
                "Queue one allowlisted background command",
                views::COMMAND
            ),
            "Examples:\n  prowlarr commands run check-health\n  prowlarr --yes commands run backup --wait\n  prowlarr --yes commands run application-indexer-sync --force-sync"
        ),
        crate::McpFace {
            name: "prowlarr_run_command",
            description: crate::Text::Computed(run_command_description),
            covers: &[],
        },
    );

    async fn call(client: &ProwlarrClient, run: RunCommand) -> prowlarr_core::Result<CommandRun> {
        let commands = client.commands();
        match run.wait {
            None => {
                let queued = commands.run(run.command).await?;
                let ids = queued
                    .id
                    .map(|id| i64::from(id.get()))
                    .into_iter()
                    .collect();
                Ok(CommandRun::Queued(Receipt::queued(
                    Self::SPEC.id,
                    "command",
                    ids,
                )))
            }
            Some(wait) => Ok(CommandRun::Waited(Box::new(
                commands.run_and_wait(run.command, wait).await?,
            ))),
        }
    }
}

/// Describes `prowlarr_run_command`. The status guidance is built from
/// [`CommandStatus::outcome`], the classification the CLI also uses.
#[cfg(feature = "mcp")]
fn run_command_description() -> String {
    let with_outcome = |outcome: CommandOutcome| {
        let names = CommandStatus::FINISHED
            .iter()
            .filter(|status| status.outcome() == outcome)
            .map(CommandStatus::as_str)
            .collect::<Vec<_>>();
        match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{}, or {last}", rest.join(", ")),
            Some((last, _)) => (*last).to_string(),
            None => String::new(),
        }
    };
    format!(
        "Queue one allowlisted Prowlarr background command: application_indexer_sync (full-sync apps drop indexers that no longer match), check_health, backup (does not prune old backups), indexer_definition_update, or clean_up_history (deletes history older than the configured retention; nothing when retention is 0). force_sync defaults to false and is valid only with application_indexer_sync. ApplicationUpdateCheck is not available, because it installs any available update and restarts Prowlarr. With wait_seconds 0 (the default, at most 120) returns a receipt with queued true and the command id in commandIds; otherwise waits up to wait_seconds for the command to finish and returns the last record. Read status: {} means the command succeeded; {} mean it finished without succeeding; any other status means it is still running, so follow up with prowlarr_get_command",
        with_outcome(CommandOutcome::Succeeded),
        with_outcome(CommandOutcome::Failed),
    )
}

/// Shows one background command.
pub struct Get;

impl Operation for Get {
    type Params = CommandId;
    type Output = Command;
    const SPEC: Spec = spec!(
        "commands_get",
        "Get Prowlarr command",
        Policy::READ,
        cli(GROUP, "get", "Show one command by id", views::COMMAND),
        mcp(
            "prowlarr_get_command",
            "Get one Prowlarr background command by positive persisted id; use the id from `commandIds` or from the last record to follow a command that is still running"
        ),
    );

    async fn call(client: &ProwlarrClient, id: CommandId) -> prowlarr_core::Result<Command> {
        client.commands().get(id).await
    }
}

mcp_by_id!(Get => CommandId);

#[cfg(feature = "cli")]
mod cli_args {

    use clap::ValueEnum;
    use prowlarr_core::client::AllowedCommand;
    use prowlarr_core::models::CommandId;
    use serde_json::Value;

    use super::RunCommand;
    use crate::cli::{CliOperation, Outcome, command_outcome};
    use crate::{Failure, View};

    #[derive(Debug, clap::Args)]
    pub struct RunArgs {
        /// Command to queue.
        #[arg(value_enum)]
        pub command: AllowedCommand,
        /// Send `forceSync: true` with the sync (application-indexer-sync only).
        #[arg(long)]
        pub force_sync: bool,
        /// Wait for the command to finish and fail unless it completes.
        #[arg(long)]
        pub wait: bool,
        /// Seconds to wait before giving up (requires --wait).
        #[arg(
            long,
            value_name = "SECONDS",
            default_value_t = 300,
            requires = "wait",
            value_parser = clap::value_parser!(u64).range(1..)
        )]
        pub timeout: u64,
    }

    impl CliOperation for super::Run {
        type Args = RunArgs;

        /// `--force-sync` applies only to `application-indexer-sync`.
        fn check(args: &RunArgs) -> Result<(), String> {
            if !args.force_sync
                || matches!(args.command, AllowedCommand::ApplicationIndexerSync { .. })
            {
                return Ok(());
            }
            let name = args
                .command
                .to_possible_value()
                .map_or_default(|value| value.get_name().to_string());
            Err(format!(
                "--force-sync applies only to application-indexer-sync, not {name}"
            ))
        }

        fn params(args: &RunArgs, _stdin: &mut dyn std::io::Read) -> Result<RunCommand, Failure> {
            Ok(RunCommand {
                command: match args.command {
                    AllowedCommand::ApplicationIndexerSync { .. } => {
                        AllowedCommand::ApplicationIndexerSync {
                            force_sync: args.force_sync,
                        }
                    }
                    command @ (AllowedCommand::CheckHealth
                    | AllowedCommand::Backup
                    | AllowedCommand::IndexerDefinitionUpdate
                    | AllowedCommand::CleanUpHistory) => command,
                },
                wait: args
                    .wait
                    .then(|| super::wait_for(args.timeout))
                    .transpose()?,
            })
        }

        fn outcome(args: &RunArgs, output: &Value) -> Outcome {
            if args.wait {
                command_outcome(output, "command", args.timeout)
            } else {
                Outcome::Success
            }
        }

        fn view(args: &RunArgs) -> Option<View> {
            (!args.wait).then_some(crate::views::RECEIPT)
        }

        fn target(run: &RunCommand) -> Option<String> {
            Some(run.command.name().to_owned())
        }
    }

    #[derive(Debug, clap::Args)]
    pub struct GetArgs {
        /// Positive persisted command identifier.
        pub id: CommandId,
    }

    impl CliOperation for super::Get {
        type Args = GetArgs;
        fn params(args: &GetArgs, _stdin: &mut dyn std::io::Read) -> Result<CommandId, Failure> {
            Ok(args.id)
        }
    }
}

#[cfg(feature = "mcp")]
mod mcp_args {
    use std::borrow::Cow;

    use prowlarr_core::client::AllowedCommand;
    use schemars::{JsonSchema, Schema, SchemaGenerator};
    use serde::Deserialize;

    use super::{CommandRun, RunCommand};
    use crate::Failure;
    use crate::mcp::McpOperation;

    /// Longest wait `prowlarr_run_command` accepts, in seconds.
    const MAX_WAIT_SECONDS: u32 = 120;

    /// Background commands that `prowlarr_run_command` may queue.
    #[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
    #[serde(rename_all = "snake_case")]
    #[schemars(inline)]
    enum CommandParam {
        ApplicationIndexerSync,
        CheckHealth,
        Backup,
        IndexerDefinitionUpdate,
        CleanUpHistory,
    }

    /// Parameters for queuing one allowlisted background command.
    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct RunCommandParams {
        /// Command to queue.
        command: CommandParam,
        /// Send `forceSync: true` with `application_indexer_sync`. Rejected with
        /// any other command.
        #[serde(default)]
        force_sync: bool,
        /// Seconds to wait for the command to finish, at most 120. 0 returns a
        /// queued receipt without waiting.
        #[serde(default)]
        #[schemars(range(max = 120))]
        wait_seconds: u32,
    }

    /// Validated `prowlarr_run_command` input. Invalid combinations fail to
    /// deserialize, so rmcp rejects them as invalid params before any request is
    /// sent.
    #[derive(Debug, Deserialize)]
    #[serde(try_from = "RunCommandParams")]
    pub struct RunCommandRequest(RunCommand);

    impl TryFrom<RunCommandParams> for RunCommandRequest {
        type Error = String;

        fn try_from(params: RunCommandParams) -> Result<Self, Self::Error> {
            if params.wait_seconds > MAX_WAIT_SECONDS {
                return Err(format!("wait_seconds must be at most {MAX_WAIT_SECONDS}"));
            }
            let command = match (params.command, params.force_sync) {
                (CommandParam::ApplicationIndexerSync, force_sync) => {
                    AllowedCommand::ApplicationIndexerSync { force_sync }
                }
                (_, true) => {
                    return Err("force_sync applies only to application_indexer_sync".to_string());
                }
                (CommandParam::CheckHealth, false) => AllowedCommand::CheckHealth,
                (CommandParam::Backup, false) => AllowedCommand::Backup,
                (CommandParam::IndexerDefinitionUpdate, false) => {
                    AllowedCommand::IndexerDefinitionUpdate
                }
                (CommandParam::CleanUpHistory, false) => AllowedCommand::CleanUpHistory,
            };
            let wait = (params.wait_seconds > 0)
                .then(|| super::wait_for(u64::from(params.wait_seconds)))
                .transpose()
                .map_err(|error| error.to_string())?;
            Ok(Self(RunCommand { command, wait }))
        }
    }

    impl JsonSchema for RunCommandRequest {
        fn schema_name() -> Cow<'static, str> {
            RunCommandParams::schema_name()
        }

        fn json_schema(generator: &mut SchemaGenerator) -> Schema {
            RunCommandParams::json_schema(generator)
        }
    }

    impl McpOperation for super::Run {
        type Args = RunCommandRequest;
        type Shape = ();
        type Result = CommandRun;
        fn params(RunCommandRequest(run): RunCommandRequest) -> Result<(RunCommand, ()), Failure> {
            Ok((run, ()))
        }
        fn result(output: CommandRun, (): ()) -> CommandRun {
            output
        }
    }
}
