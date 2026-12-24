//! System information and process lifecycle operations.

use prowlarr_core::ProwlarrClient;
use prowlarr_core::models::{self, TaskId};

#[cfg(feature = "mcp")]
use super::mcp;
#[cfg(feature = "cli")]
use super::{cli, with_examples};
use super::{cli_without_args, mcp_by_id, mcp_without_args, spec};
#[cfg(feature = "cli")]
use crate::{CliFace, Shortcut, views};
use crate::{Operation, Policy, Receipt, Spec};

#[cfg(feature = "cli")]
const GROUP: &str = "system";

/// Shows the server status and runtime information.
pub struct Status;

impl Operation for Status {
    type Params = ();
    type Output = models::SystemStatus;
    const SPEC: Spec = spec!(
        "system_status",
        "Get Prowlarr system status",
        Policy::READ,
        CliFace {
            shortcut: Some(Shortcut {
                name: "status",
                about: "Show server status",
            }),
            ..with_examples(
                cli(
                    GROUP,
                    "status",
                    "Show complete server status and runtime information",
                    views::STATUS
                ),
                "Examples:\n  prowlarr status\n  prowlarr -o json status"
            )
        },
        mcp(
            "prowlarr_get_system_status",
            "Get complete Prowlarr server and runtime status"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.system().status().await
    }
}

/// Lists the current health checks.
pub struct Health;

impl Operation for Health {
    type Params = ();
    type Output = Vec<models::Health>;
    const SPEC: Spec = spec!(
        "health_checks_list",
        "List Prowlarr health checks",
        Policy::READ,
        cli(
            "health-checks",
            "list",
            "List current health checks",
            views::HEALTH
        ),
        mcp(
            "prowlarr_list_health_checks",
            "List current Prowlarr health checks as compact summaries (`source`, `type`, `message`); set `verbose` for full records with their wiki link"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.system().health().await
    }
}

/// Shows the host configuration, its credentials included.
pub struct HostConfig;

impl Operation for HostConfig {
    type Params = ();
    type Output = models::HostConfig;
    const SPEC: Spec = spec!(
        "settings_get",
        "Get Prowlarr host configuration",
        Policy::READ,
        cli(
            "settings",
            "get",
            "Show a settings section, including its credentials",
            views::HOST_CONFIG
        ),
        mcp(
            "prowlarr_get_host_config",
            "Get the Prowlarr host configuration, including its API key and passwords"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.settings().host().get().await
    }
}

/// Lists the scheduled tasks.
pub struct Tasks;

impl Operation for Tasks {
    type Params = ();
    type Output = Vec<models::Task>;
    const SPEC: Spec = spec!(
        "tasks_list",
        "List Prowlarr scheduled tasks",
        Policy::READ,
        cli(
            "tasks",
            "list",
            "List scheduled tasks with their last and next execution",
            views::TASKS
        ),
        mcp(
            "prowlarr_list_system_tasks",
            "List Prowlarr scheduled tasks as compact summaries (`id`, `name`, `interval` in minutes, `lastExecution`, `nextExecution`); set `verbose` for full records with the last duration"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.system().tasks().await
    }
}

/// Shows one scheduled task.
pub struct Task;

impl Operation for Task {
    type Params = TaskId;
    type Output = models::Task;
    const SPEC: Spec = spec!(
        "tasks_get",
        "Get Prowlarr scheduled task",
        Policy::READ,
        cli(
            "tasks",
            "get",
            "Show one scheduled task by id",
            views::TASKS
        ),
        mcp(
            "prowlarr_get_system_task",
            "Get one Prowlarr scheduled task by positive persisted id"
        ),
    );

    async fn call(client: &ProwlarrClient, id: TaskId) -> prowlarr_core::Result<Self::Output> {
        client.system().task(id).await
    }
}

/// Lists installed and available updates.
pub struct Updates;

impl Operation for Updates {
    type Params = ();
    type Output = Vec<models::Update>;
    const SPEC: Spec = spec!(
        "updates_list",
        "List Prowlarr updates",
        Policy::READ,
        cli(
            "updates",
            "list",
            "List installed and available updates",
            views::UPDATES
        ),
        mcp(
            "prowlarr_list_updates",
            "List installed and available Prowlarr updates as compact summaries (`version`, `branch`, `releaseDate`, `installed`, `installable`, `latest`); set `verbose` for full records with their changes"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.system().updates().await
    }
}

/// Checks that Prowlarr and its database are available.
pub struct Ping;

impl Operation for Ping {
    type Params = ();
    type Output = models::Ping;
    const SPEC: Spec = spec!(
        "system_ping",
        "Ping Prowlarr",
        Policy::READ,
        cli(
            GROUP,
            "ping",
            "Check that Prowlarr and its database are available",
            views::PING
        ),
        mcp(
            "prowlarr_ping_system",
            "Check that Prowlarr and its database are available; an unhealthy database is a tool error"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.system().ping().await
    }
}

/// Lists the stored backup archives.
pub struct Backups;

impl Operation for Backups {
    type Params = ();
    type Output = Vec<models::Backup>;
    const SPEC: Spec = spec!(
        "backups_list",
        "List Prowlarr backups",
        Policy::READ,
        with_examples(
            cli(
                "backups",
                "list",
                "List stored backup archives",
                views::BACKUPS
            ),
            "Examples:\n  prowlarr backups list\n  prowlarr -o csv backups list"
        ),
        mcp(
            "prowlarr_list_backups",
            "List the backup archives stored by Prowlarr as compact summaries (`id`, `name`, `type`, `size`, `time`); set `verbose` for full records with their filesystem paths"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.system().backups().await
    }
}

/// Restarts the Prowlarr process.
pub struct Restart;

impl Operation for Restart {
    type Params = ();
    type Output = Receipt;
    const SPEC: Spec = spec!(
        "system_restart",
        "Restart Prowlarr system",
        Policy::PROCESS_ACTION,
        cli(
            GROUP,
            "restart",
            "Immediately restart the Prowlarr process",
            views::RECEIPT
        ),
        mcp(
            "prowlarr_restart_system",
            "Immediately restart the Prowlarr process"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.system().restart().await?;
        Ok(Receipt::new(Self::SPEC.id, "system", Vec::new()))
    }
}

/// Shuts down the Prowlarr process.
pub struct Shutdown;

impl Operation for Shutdown {
    type Params = ();
    type Output = Receipt;
    const SPEC: Spec = spec!(
        "system_shutdown",
        "Shut down Prowlarr system",
        Policy::PROCESS_ACTION,
        cli(
            GROUP,
            "shutdown",
            "Immediately shut down the Prowlarr process",
            views::RECEIPT
        ),
        mcp(
            "prowlarr_shutdown_system",
            "Immediately shut down the Prowlarr process"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.system().shutdown().await?;
        Ok(Receipt::new(Self::SPEC.id, "system", Vec::new()))
    }
}

cli_without_args!(
    Status, Health, Tasks, Updates, Ping, Backups, Restart, Shutdown
);
mcp_without_args!(compact:
    Health => models::Health as crate::mcp::views::HealthSummary,
    Tasks => models::Task as crate::mcp::views::TaskSummary,
    Updates => models::Update as crate::mcp::views::UpdateSummary,
    Backups => models::Backup as crate::mcp::views::BackupSummary,
);
mcp_without_args!(plain: Status, HostConfig, Ping, Restart, Shutdown);
mcp_by_id!(Task => TaskId);

/// `settings get` arguments.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct SettingsArgs {
    /// Settings section to show.
    #[arg(value_parser = clap::builder::PossibleValuesParser::new(["host"]))]
    pub section: String,
}

#[cfg(feature = "cli")]
impl crate::cli::CliOperation for HostConfig {
    type Args = SettingsArgs;
    fn params(_args: &SettingsArgs, _stdin: &mut dyn std::io::Read) -> Result<(), crate::Failure> {
        Ok(())
    }
}

/// `tasks get` arguments.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct TaskArgs {
    /// Positive persisted task identifier.
    pub id: TaskId,
}

#[cfg(feature = "cli")]
impl crate::cli::CliOperation for Task {
    type Args = TaskArgs;
    fn params(args: &TaskArgs, _stdin: &mut dyn std::io::Read) -> Result<TaskId, crate::Failure> {
        Ok(args.id)
    }
}
