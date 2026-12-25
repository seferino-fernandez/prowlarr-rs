//! The catalogue's table and CSV views over JSON output.
//!
//! Views that only pick keys are column declarations; the few views with
//! custom logic are row functions.

use crate::view::{Column, View, value_cell};
use serde_json::Value;

const fn col(key: &'static str, label: &'static str) -> Column {
    Column::new(key, label)
}

const NAME_IMPLEMENTATION_CONTRACT: [Column; 3] = [
    col("name", "Name"),
    col("implementation", "Implementation"),
    col("configContract", "ConfigContract"),
];

/// Configured indexers and indexer schemas.
pub const INDEXERS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("implementation", "Implementation"),
        col("enable", "Enabled"),
        col("protocol", "Protocol"),
        col("priority", "Priority"),
    ],
};

/// Runtime status of configured indexers.
pub const INDEXERS_STATUSES: View = View::Columns {
    columns: &[
        col("indexerId", "IndexerID"),
        col("disabledTill", "DisabledTill"),
        col("mostRecentFailure", "MostRecentFailure"),
        col("initialFailure", "InitialFailure"),
    ],
};

/// The default Newznab category tree, one row per category.
pub const INDEXERS_CATEGORIES: View = View::Rows {
    headers: &["ID", "Name", "Description"],
    rows: indexers_categories,
};

/// Flattens the category tree depth-first, one row per category and subcategory.
fn indexers_categories(value: &Value) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    if let Some(categories) = value.as_array() {
        for category in categories {
            flatten_category(category, &mut rows);
        }
    }
    rows
}

fn flatten_category(category: &Value, rows: &mut Vec<Vec<String>>) {
    rows.push(vec![
        value_cell(category.get("id")),
        value_cell(category.get("name")),
        value_cell(category.get("description")),
    ]);
    if let Some(children) = category.get("subCategories").and_then(Value::as_array) {
        for child in children {
            flatten_category(child, rows);
        }
    }
}

/// One triage verdict per indexer.
pub const INDEXERS_TRIAGE: View = View::Nested {
    key: "indexers",
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("verdict", "Verdict"),
        Column::list("reasons", "Reasons", "; "),
        col("failedQueries", "Failed Queries"),
        col("failedGrabs", "Failed Grabs"),
        col("disabledTill", "Disabled Until"),
    ],
};

/// Configured indexer proxies.
pub const INDEXER_PROXIES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("implementation", "Implementation"),
        col("onHealthIssue", "OnHealthIssue"),
        col("includeHealthWarnings", "IncludeWarnings"),
    ],
};

/// Indexer-proxy implementation templates.
pub const INDEXER_PROXIES_SCHEMAS: View = View::Columns {
    columns: &NAME_IMPLEMENTATION_CONTRACT,
};

/// One sync-check row per application.
pub const APPLICATIONS_SYNC_CHECK: View = View::Rows {
    headers: &["Name", "SyncLevel", "Test", "Tags", "EligibleIndexers"],
    rows: applications_sync_check,
};

/// Summarizes each application's test result, tag labels and eligible-indexer count.
fn applications_sync_check(value: &Value) -> Vec<Vec<String>> {
    value
        .get("applications")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|application| {
            let eligible = application
                .get("eligibleIndexers")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            vec![
                value_cell(application.get("name")),
                value_cell(application.get("syncLevel")),
                test_cell(application.get("test")),
                tags_cell(application.get("tags")),
                eligible.to_string(),
            ]
        })
        .collect::<Vec<_>>()
}

/// One row per saved provider of a test-all.
pub const PROVIDERS_TEST_ALL: View = View::Rows {
    headers: &["ID", "Test"],
    rows: providers_test_all,
};

fn providers_test_all(value: &Value) -> Vec<Vec<String>> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|result| vec![value_cell(result.get("id")), test_cell(Some(result))])
        .collect()
}

/// Shows `valid`, `not tested`, or `invalid` with each property and message.
fn test_cell(test: Option<&Value>) -> String {
    let Some(test) = test.filter(|test| !test.is_null()) else {
        return "not tested".to_string();
    };
    if test.get("isValid").and_then(Value::as_bool) == Some(true) {
        return "valid".to_string();
    }
    let failures = test
        .get("validationFailures")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|failure| {
            format!(
                "{}: {}",
                value_cell(failure.get("propertyName")),
                value_cell(failure.get("errorMessage"))
            )
        })
        .collect::<Vec<_>>();
    if failures.is_empty() {
        "invalid".to_string()
    } else {
        format!("invalid: {}", failures.join("; "))
    }
}

/// Lists tag labels, falling back to the id for a tag without a label.
fn tags_cell(tags: Option<&Value>) -> String {
    tags.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|tag| match tag.get("label").and_then(Value::as_str) {
            Some(label) => label.to_string(),
            None => value_cell(tag.get("id")),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Configured applications.
pub const APPLICATIONS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("implementation", "Implementation"),
        col("syncLevel", "SyncLevel"),
    ],
};

/// Application implementation templates.
pub const APPLICATIONS_SCHEMAS: View = View::Columns {
    columns: &NAME_IMPLEMENTATION_CONTRACT,
};

/// Configured application profiles.
pub const APP_PROFILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("enableRss", "RSS"),
        col("enableAutomaticSearch", "AutomaticSearch"),
        col("enableInteractiveSearch", "InteractiveSearch"),
        col("minimumSeeders", "MinimumSeeders"),
    ],
};

/// Configured download clients.
pub const DOWNLOAD_CLIENTS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("implementation", "Implementation"),
        col("protocol", "Protocol"),
        col("enable", "Enable"),
        col("priority", "Priority"),
    ],
};

/// Download-client implementation templates.
pub const DOWNLOAD_CLIENTS_SCHEMAS: View = View::Columns {
    columns: &[
        col("name", "Name"),
        col("implementation", "Implementation"),
        col("protocol", "Protocol"),
        col("configContract", "ConfigContract"),
    ],
};

/// Configured notifications.
pub const NOTIFICATIONS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("implementation", "Implementation"),
        col("onGrab", "OnGrab"),
        col("onHealthIssue", "OnHealthIssue"),
        col("onHealthRestored", "OnHealthRestored"),
        col("onApplicationUpdate", "OnApplicationUpdate"),
    ],
};

/// Notification implementation templates.
pub const NOTIFICATIONS_SCHEMAS: View = View::Columns {
    columns: &NAME_IMPLEMENTATION_CONTRACT,
};

/// Releases found or grabbed.
pub const RELEASES: View = View::Columns {
    columns: &[
        col("title", "Title"),
        col("indexerId", "Indexer ID"),
        col("protocol", "Protocol"),
        col("size", "Size"),
        Column::rounded("ageHours", "Age (h)"),
        col("seeders", "Seeders"),
        col("guid", "GUID"),
    ],
};

/// Server status fields, in output order.
pub const STATUS_FIELDS: [(&str, &str); 31] = [
    ("appName", "App Name"),
    ("instanceName", "Instance Name"),
    ("version", "Version"),
    ("buildTime", "Build Time"),
    ("isDebug", "Debug"),
    ("isProduction", "Production"),
    ("isAdmin", "Admin"),
    ("isUserInteractive", "User Interactive"),
    ("startupPath", "Startup Path"),
    ("appData", "App Data"),
    ("osName", "OS Name"),
    ("osVersion", "OS Version"),
    ("isNetCore", ".NET Core"),
    ("isLinux", "Linux"),
    ("isOsx", "macOS"),
    ("isWindows", "Windows"),
    ("isDocker", "Docker"),
    ("mode", "Mode"),
    ("branch", "Branch"),
    ("databaseType", "Database Type"),
    ("databaseVersion", "Database Version"),
    ("authentication", "Authentication"),
    ("migrationVersion", "Migration Version"),
    ("urlBase", "URL Base"),
    ("runtimeVersion", "Runtime Version"),
    ("runtimeName", "Runtime Name"),
    ("startTime", "Start Time"),
    ("packageVersion", "Package Version"),
    ("packageAuthor", "Package Author"),
    ("packageUpdateMechanism", "Package Update Mechanism"),
    (
        "packageUpdateMechanismMessage",
        "Package Update Mechanism Message",
    ),
];

/// Host configuration fields, in output order.
pub const HOST_CONFIG_FIELDS: [(&str, &str); 41] = [
    ("id", "ID"),
    ("bindAddress", "Bind Address"),
    ("port", "Port"),
    ("sslPort", "SSL Port"),
    ("enableSsl", "Enable SSL"),
    ("launchBrowser", "Launch Browser"),
    ("authenticationMethod", "Authentication Method"),
    ("authenticationRequired", "Authentication Required"),
    ("analyticsEnabled", "Analytics Enabled"),
    ("username", "Username"),
    ("password", "Password"),
    ("passwordConfirmation", "Password Confirmation"),
    ("logLevel", "Log Level"),
    ("logSizeLimit", "Log Size Limit"),
    ("consoleLogLevel", "Console Log Level"),
    ("branch", "Branch"),
    ("apiKey", "API Key"),
    ("sslCertPath", "SSL Cert Path"),
    ("sslCertPassword", "SSL Cert Password"),
    ("urlBase", "URL Base"),
    ("instanceName", "Instance Name"),
    ("applicationUrl", "Application URL"),
    ("updateAutomatically", "Update Automatically"),
    ("updateMechanism", "Update Mechanism"),
    ("updateScriptPath", "Update Script Path"),
    ("proxyEnabled", "Proxy Enabled"),
    ("proxyType", "Proxy Type"),
    ("proxyHostname", "Proxy Hostname"),
    ("proxyPort", "Proxy Port"),
    ("proxyUsername", "Proxy Username"),
    ("proxyPassword", "Proxy Password"),
    ("proxyBypassFilter", "Proxy Bypass Filter"),
    ("proxyBypassLocalAddresses", "Proxy Bypass Local Addresses"),
    ("certificateValidation", "Certificate Validation"),
    ("backupFolder", "Backup Folder"),
    ("backupInterval", "Backup Interval"),
    ("backupRetention", "Backup Retention"),
    ("historyCleanupDays", "History Cleanup Days"),
    ("trustCgnatIpAddresses", "Trust CGNAT IP Addresses"),
    ("allowedHosts", "Allowed Hosts"),
    ("trustedNetworks", "Trusted Networks"),
];

/// Scheduled-task columns.
pub const TASK_COLUMNS: [Column; 7] = [
    col("id", "ID"),
    col("name", "Name"),
    col("taskName", "Task Name"),
    col("interval", "Interval"),
    col("lastExecution", "Last Execution"),
    col("nextExecution", "Next Execution"),
    col("lastDuration", "Last Duration"),
];

/// Update columns.
pub const UPDATE_COLUMNS: [Column; 6] = [
    col("version", "Version"),
    col("branch", "Branch"),
    col("releaseDate", "Release Date"),
    col("installed", "Installed"),
    col("installable", "Installable"),
    col("latest", "Latest"),
];

/// Ping columns.
pub const PING_COLUMNS: [Column; 1] = [col("status", "Status")];

/// Backup-archive columns.
pub const BACKUP_COLUMNS: [Column; 5] = [
    col("id", "ID"),
    col("name", "Name"),
    col("type", "Type"),
    col("size", "Size"),
    col("time", "Time"),
];

/// Current health checks.
pub const HEALTH: View = View::Columns {
    columns: &[
        col("type", "Severity"),
        col("source", "Source"),
        col("message", "Message"),
        col("wikiUrl", "Wiki"),
    ],
};

/// Background command records.
pub const COMMAND: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("status", "Status"),
        col("queued", "Queued"),
        col("started", "Started"),
        col("ended", "Ended"),
        col("message", "Message"),
    ],
};

/// Receipts of deletes.
pub const RECEIPT: View = View::Receipt;

/// History records, bare or under a page's `records`.
pub const HISTORY: View = View::Nested {
    key: "records",
    columns: &[
        col("id", "ID"),
        col("date", "Date"),
        col("indexerId", "Indexer ID"),
        col("eventType", "Event Type"),
        col("successful", "Successful"),
        col("downloadId", "Download ID"),
    ],
};

/// Log entries under a page's `records`.
pub const LOGS: View = View::Nested {
    key: "records",
    columns: &[
        col("time", "Time"),
        col("level", "Level"),
        col("logger", "Logger"),
        col("message", "Message"),
    ],
};

/// Log files.
pub const LOG_FILES: View = View::Columns {
    columns: &[
        col("filename", "Filename"),
        col("lastWriteTime", "Last Write Time"),
    ],
};

/// Tags.
pub const TAGS: View = View::Columns {
    columns: &[col("id", "ID"), col("label", "Label")],
};

/// Tags with the IDs of the resources that use them.
pub const TAG_DETAILS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("label", "Label"),
        Column::list("indexerIds", "Indexers", ","),
        Column::list("applicationIds", "Applications", ","),
        Column::list("indexerProxyIds", "Indexer Proxies", ","),
        Column::list("notificationIds", "Notifications", ","),
    ],
};

/// Server status as a field/value table.
pub const STATUS: View = View::Fields {
    fields: &STATUS_FIELDS,
};

/// Host configuration as a field/value table.
pub const HOST_CONFIG: View = View::Fields {
    fields: &HOST_CONFIG_FIELDS,
};

/// Scheduled tasks.
pub const TASKS: View = View::Columns {
    columns: &TASK_COLUMNS,
};

/// Installed and available updates.
pub const UPDATES: View = View::Columns {
    columns: &UPDATE_COLUMNS,
};

/// The ping result.
pub const PING: View = View::Columns {
    columns: &PING_COLUMNS,
};

/// Stored backup archives.
pub const BACKUPS: View = View::Columns {
    columns: &BACKUP_COLUMNS,
};
