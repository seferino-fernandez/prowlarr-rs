//! The CLI's top-level command groups.

/// A top-level CLI command group.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    /// Command name.
    pub name: &'static str,
    /// One-line help.
    pub about: &'static str,
}

/// The CLI's command groups, in help order.
pub const GROUPS: &[Group] = &[
    Group {
        name: "system",
        about: "Show status, ping, and restart or shut down the Prowlarr process",
    },
    Group {
        name: "health-checks",
        about: "Read the current health checks",
    },
    Group {
        name: "tasks",
        about: "Read scheduled tasks",
    },
    Group {
        name: "backups",
        about: "Read stored backup archives",
    },
    Group {
        name: "updates",
        about: "Read installed and available updates",
    },
    Group {
        name: "settings",
        about: "Read Prowlarr's server-side settings",
    },
    Group {
        name: "releases",
        about: "Search configured indexers and grab complete releases",
    },
    Group {
        name: "indexers",
        about: "Manage configured indexers, schemas, tests, and statistics",
    },
    Group {
        name: "indexer-proxies",
        about: "Manage configured indexer proxies",
    },
    Group {
        name: "applications",
        about: "Manage configured downstream applications",
    },
    Group {
        name: "app-profiles",
        about: "Manage configured application profiles",
    },
    Group {
        name: "download-clients",
        about: "Manage configured download clients",
    },
    Group {
        name: "notifications",
        about: "Manage configured notifications",
    },
    Group {
        name: "tags",
        about: "Read tags",
    },
    Group {
        name: "tag-details",
        about: "Read tags with the IDs of the resources that use them",
    },
    Group {
        name: "commands",
        about: "Run allowlisted background commands and read their progress",
    },
    Group {
        name: "history",
        about: "Read paged history, history since a date, and one indexer's history",
    },
    Group {
        name: "logs",
        about: "Read paged log entries",
    },
    Group {
        name: "log-files",
        about: "Read the log-file list and log-file text",
    },
];
