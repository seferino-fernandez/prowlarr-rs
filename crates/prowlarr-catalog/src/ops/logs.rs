//! Log-entry, log-file list and log-file text reads.

use prowlarr_core::models::{LogFile, LogPage};
use prowlarr_core::{LogFileName, LogQuery, ProwlarrClient};
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

#[cfg(feature = "cli")]
use super::cli;
#[cfg(feature = "mcp")]
use super::mcp;
use super::{cli_without_args, mcp_without_args, spec};
use crate::{Operation, Policy, Spec};
#[cfg(feature = "cli")]
use crate::{View, views};

#[cfg(feature = "cli")]
const GROUP: &str = "logs";

/// Lists one page of log entries.
pub struct List;

impl Operation for List {
    type Params = LogQuery;
    type Output = LogPage;
    const SPEC: Spec = spec!(
        "logs_list",
        "List Prowlarr logs",
        Policy::READ,
        cli(GROUP, "list", "List one page of log entries", views::LOGS),
        mcp(
            "prowlarr_list_logs",
            "List one page of Prowlarr log entries as compact summaries (`time`, `level`, `logger`, `message`) with `page`, `page_size`, `total_records`, `sort_key` and `sort_direction`; set `verbose` for exceptions. `level` includes that severity and every more severe one. An empty page is normal when Prowlarr's log database is disabled"
        ),
    );

    async fn call(client: &ProwlarrClient, query: LogQuery) -> prowlarr_core::Result<LogPage> {
        client.logs().list(query).await
    }
}

/// Lists the log files.
pub struct Files;

impl Operation for Files {
    type Params = ();
    type Output = Vec<LogFile>;
    const SPEC: Spec = spec!(
        "log_files_list",
        "List Prowlarr log files",
        Policy::READ,
        cli("log-files", "list", "List the log files", views::LOG_FILES),
        mcp(
            "prowlarr_list_log_files",
            "List the Prowlarr log files with their `filename` and last write time"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Vec<LogFile>> {
        client.logs().files().await
    }
}

/// The text of one log file.
///
/// It serializes as `{"filename": "...", "lines": [...]}`, one string per line.
#[derive(Debug)]
pub struct LogFileText {
    /// Requested log file.
    pub filename: LogFileName,
    /// Complete file text.
    pub text: String,
}

/// The lines of a log file. The carriage return that ends each line of a file
/// written on Windows is kept, because Prowlarr sent it.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_terminator('\n')
}

impl Serialize for LogFileText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        struct Lines<'a>(&'a str);
        impl Serialize for Lines<'_> {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_seq(lines(self.0))
            }
        }
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("filename", self.filename.as_str())?;
        map.serialize_entry("lines", &Lines(&self.text))?;
        map.end()
    }
}

/// Prints the text of one log file.
pub struct File;

impl Operation for File {
    type Params = LogFileName;
    type Output = LogFileText;
    const SPEC: Spec = spec!(
        "log_files_get",
        "Get Prowlarr log file",
        Policy::READ,
        cli(
            "log-files",
            "get",
            "Print the text of one log file",
            View::Lines
        ),
        mcp(
            "prowlarr_get_log_file",
            "Get the last `tail_lines` lines (default 200, at most 2000) of one Prowlarr log file by `filename`; `truncated` is true when earlier lines were dropped"
        ),
    );

    async fn call(
        client: &ProwlarrClient,
        filename: LogFileName,
    ) -> prowlarr_core::Result<LogFileText> {
        let text = client.logs().file(&filename).await?;
        Ok(LogFileText { filename, text })
    }
}

cli_without_args!(Files);
mcp_without_args!(list: Files => LogFile);

#[cfg(feature = "cli")]
mod cli_args {
    use prowlarr_core::models::SortDirection;
    use prowlarr_core::{LogFileName, LogLevel, LogQuery};

    use crate::Failure;
    use crate::cli::{CliOperation, PageArgs};

    #[derive(Debug, clap::Args)]
    pub struct ListArgs {
        #[command(flatten)]
        pub paging: PageArgs,
        /// Sort direction.
        #[arg(long, value_enum)]
        pub sort_direction: Option<SortDirection>,
        /// Most verbose severity to include.
        #[arg(long, value_enum)]
        pub level: Option<LogLevel>,
    }

    impl CliOperation for super::List {
        type Args = ListArgs;
        fn params(args: &ListArgs, _stdin: &mut dyn std::io::Read) -> Result<LogQuery, Failure> {
            let mut query = LogQuery::default();
            if let Some(value) = args.paging.page {
                query = query.page(value);
            }
            query = query.page_size(args.paging.page_size.uncapped());
            if let Some(value) = &args.sort_direction {
                query = query.sort_direction(value.clone());
            }
            if let Some(value) = args.level {
                query = query.level(value);
            }
            Ok(query)
        }
    }

    #[derive(Debug, clap::Args)]
    pub struct FileArgs {
        /// Log file name, such as `prowlarr.txt`.
        #[arg(value_parser = log_file_name)]
        pub filename: LogFileName,
    }

    impl CliOperation for super::File {
        type Args = FileArgs;
        fn params(args: &FileArgs, _stdin: &mut dyn std::io::Read) -> Result<LogFileName, Failure> {
            Ok(args.filename.clone())
        }
    }

    fn log_file_name(value: &str) -> Result<LogFileName, String> {
        LogFileName::new(value).map_err(|error| error.to_string())
    }
}

#[cfg(feature = "mcp")]
mod mcp_args {
    use prowlarr_core::models::{Log, LogPage, Page, PageSize, SortDirection};
    use prowlarr_core::{LogFileName, LogLevel, LogQuery};
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    use super::{LogFileText, lines};
    use crate::Failure;
    use crate::mcp::views::{LogSummary, Projection};
    use crate::mcp::{Items, McpOperation};

    /// Most verbose severity `prowlarr_list_logs` includes.
    #[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
    #[serde(rename_all = "snake_case")]
    #[schemars(inline)]
    enum LogLevelParam {
        Fatal,
        Error,
        Warn,
        Info,
        Debug,
        Trace,
    }

    impl From<LogLevelParam> for LogLevel {
        fn from(level: LogLevelParam) -> Self {
            match level {
                LogLevelParam::Fatal => Self::Fatal,
                LogLevelParam::Error => Self::Error,
                LogLevelParam::Warn => Self::Warn,
                LogLevelParam::Info => Self::Info,
                LogLevelParam::Debug => Self::Debug,
                LogLevelParam::Trace => Self::Trace,
            }
        }
    }

    /// Sort direction `prowlarr_list_logs` requests.
    #[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
    #[serde(rename_all = "snake_case")]
    #[schemars(inline)]
    enum SortDirectionParam {
        Ascending,
        Descending,
    }

    impl From<SortDirectionParam> for SortDirection {
        fn from(direction: SortDirectionParam) -> Self {
            match direction {
                SortDirectionParam::Ascending => Self::Ascending,
                SortDirectionParam::Descending => Self::Descending,
            }
        }
    }

    /// Most entries one `prowlarr_list_logs` page returns, so the page fits the
    /// MCP response budget.
    const MAX_LOG_PAGE_SIZE: i32 = 100;

    /// Most lines `prowlarr_get_log_file` returns.
    const MAX_TAIL_LINES: usize = 2000;

    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListLogsParams {
        /// Optional positive one-based page number.
        page: Option<Page>,
        /// Number of entries per page, from 1 through 100.
        #[serde(default = "default_page_size")]
        page_size: PageSize<MAX_LOG_PAGE_SIZE>,
        /// Optional sort direction.
        sort_direction: Option<SortDirectionParam>,
        /// Optional most verbose severity to include.
        level: Option<LogLevelParam>,
        /// Return full entries instead of compact summaries.
        #[serde(default)]
        verbose: bool,
    }

    const fn default_page_size() -> PageSize<MAX_LOG_PAGE_SIZE> {
        PageSize::new_const::<25>()
    }

    impl McpOperation for super::List {
        type Args = ListLogsParams;
        type Shape = bool;
        type Result = Items<Projection<LogSummary, Log>>;
        fn params(params: ListLogsParams) -> Result<(LogQuery, bool), Failure> {
            let mut query = LogQuery::default().page_size(params.page_size.uncapped());
            if let Some(value) = params.page {
                query = query.page(value);
            }
            if let Some(value) = params.sort_direction {
                query = query.sort_direction(value.into());
            }
            if let Some(value) = params.level {
                query = query.level(value.into());
            }
            Ok((query, params.verbose))
        }
        fn result(output: LogPage, verbose: bool) -> Self::Result {
            Items::project(output.records.unwrap_or_default(), verbose)
                .paged(output.page, output.page_size, output.total_records)
                .sorted(output.sort_key, output.sort_direction)
                .with_extra(output.extra)
        }
    }

    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct GetLogFileParams {
        /// Log file name from `prowlarr_list_log_files`, such as `prowlarr.txt`.
        filename: String,
        /// Number of lines to return from the end of the file, from 1 through 2000.
        #[serde(default = "default_tail_lines")]
        tail_lines: usize,
    }

    const fn default_tail_lines() -> usize {
        200
    }

    /// Structured result for the tail of one log file.
    #[derive(Debug, Serialize, JsonSchema)]
    pub struct LogFileTail {
        /// Requested log file name.
        filename: String,
        /// Last lines of the file, oldest first.
        lines: Vec<String>,
        /// Whether earlier lines were dropped to keep only the tail.
        truncated: bool,
    }

    impl McpOperation for super::File {
        type Args = GetLogFileParams;
        type Shape = usize;
        type Result = LogFileTail;
        fn params(params: GetLogFileParams) -> Result<(LogFileName, usize), Failure> {
            if !(1..=MAX_TAIL_LINES).contains(&params.tail_lines) {
                return Err(Failure::Input(
                    "invalid tail_lines: expected a value from 1 through 2000".to_string(),
                ));
            }
            Ok((LogFileName::new(params.filename)?, params.tail_lines))
        }

        /// Keeps the last `max_lines` lines, oldest first.
        fn result(file: LogFileText, max_lines: usize) -> LogFileTail {
            let lines = lines(&file.text).collect::<Vec<_>>();
            let dropped = lines.len().saturating_sub(max_lines);
            LogFileTail {
                filename: file.filename.as_str().to_string(),
                lines: lines
                    .into_iter()
                    .skip(dropped)
                    .map(str::to_string)
                    .collect(),
                truncated: dropped > 0,
            }
        }
    }
}
