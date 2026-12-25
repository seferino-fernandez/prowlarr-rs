//! Indexer operations beyond the shared provider ones: runtime status,
//! statistics, triage and the default category tree.

use prowlarr_core::models::{IndexerCategory, IndexerStats, IndexerStatus};
use prowlarr_core::{IndexerStatisticsQuery, IndexerTriage, IndexerTriageQuery, ProwlarrClient};

#[cfg(feature = "cli")]
use super::cli;
#[cfg(feature = "mcp")]
use super::mcp;
use super::{cli_without_args, mcp_without_args, spec};
#[cfg(feature = "cli")]
use crate::{CliFace, View, views};
use crate::{Operation, Policy, Spec};

#[cfg(feature = "cli")]
const GROUP: &str = "indexers";

/// Most recent history records triage reads per non-healthy indexer, in both
/// adapters, so the report fits the MCP response budget.
#[cfg(any(feature = "cli", feature = "mcp"))]
const MAX_TRIAGE_HISTORY_LIMIT: i32 = 50;

#[cfg(feature = "cli")]
const fn ordered(face: CliFace, order: usize) -> CliFace {
    CliFace {
        display_order: Some(order),
        ..face
    }
}

/// Lists runtime status for configured indexers.
pub struct Status;

impl Operation for Status {
    type Params = ();
    type Output = Vec<IndexerStatus>;
    const SPEC: Spec = spec!(
        "indexers_status",
        "List Prowlarr indexer statuses",
        Policy::READ,
        ordered(
            cli(
                GROUP,
                "status",
                "List runtime status for configured indexers",
                views::INDEXERS_STATUSES
            ),
            6,
        ),
        mcp(
            "prowlarr_list_indexer_statuses",
            "List runtime status for configured indexers as compact summaries (`indexerId`, `disabledTill`, `mostRecentFailure`); set `verbose` for full records"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.indexers().status().await
    }
}

/// Shows aggregate indexer statistics.
pub struct Stats;

impl Operation for Stats {
    type Params = IndexerStatisticsQuery;
    type Output = IndexerStats;
    const SPEC: Spec = spec!(
        "indexers_stats",
        "Get Prowlarr indexer statistics",
        Policy::READ,
        ordered(
            cli(
                GROUP,
                "stats",
                "Show aggregate indexer statistics",
                View::Detail
            ),
            7
        ),
        mcp(
            "prowlarr_get_indexer_stats",
            "Get aggregate indexer statistics with optional RFC 3339 `start` and `end` and ordered `indexers`, `protocols` and `tags` filters"
        ),
    );

    async fn call(
        client: &ProwlarrClient,
        query: IndexerStatisticsQuery,
    ) -> prowlarr_core::Result<IndexerStats> {
        client.indexers().statistics(query).await
    }
}

/// Gives every configured indexer a verdict without testing it.
pub struct Triage;

impl Operation for Triage {
    type Params = IndexerTriageQuery;
    type Output = IndexerTriage;
    const SPEC: Spec = spec!(
        "indexers_triage",
        "Triage Prowlarr indexers",
        Policy::READ,
        ordered(
            cli(
                GROUP,
                "triage",
                "Give every configured indexer a verdict from its status, health, statistics, and recent history, without testing it",
                views::INDEXERS_TRIAGE
            ),
            8,
        ),
        mcp(
            "prowlarr_triage_indexers",
            "Give every configured indexer, ordered by name, a verdict with short reasons, its back-off and most recent failure, its query and grab counts for the window, and, for indexers that are not healthy, up to `history_limit` recent history records (default 10, at most 50). The window uses optional RFC 3339 `start` and `end` and defaults to the 24 hours before now. Verdicts apply in order: `disabled` when the indexer is not enabled, `failing` when Prowlarr is backing off from it until a later time, `degraded` when the window has failed queries or grabs or the most recent failure falls inside it, and `healthy` otherwise. Indexer health checks are reported once for the whole report, because Prowlarr does not say which indexer each concerns. Only reads; never tests indexers"
        ),
    );

    async fn call(
        client: &ProwlarrClient,
        query: IndexerTriageQuery,
    ) -> prowlarr_core::Result<IndexerTriage> {
        client.indexers().triage(query).await
    }
}

/// Shows Prowlarr's default Newznab category tree.
pub struct Categories;

impl Operation for Categories {
    type Params = ();
    type Output = Vec<IndexerCategory>;
    const SPEC: Spec = spec!(
        "indexers_categories",
        "List Prowlarr indexer categories",
        Policy::READ,
        ordered(
            cli(
                GROUP,
                "categories",
                "Show Prowlarr's default Newznab category tree",
                views::INDEXERS_CATEGORIES
            ),
            9,
        ),
        mcp(
            "prowlarr_list_indexer_categories",
            "List Prowlarr's default Newznab category tree"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.indexers().default_categories().await
    }
}

cli_without_args!(Status, Categories);
mcp_without_args!(compact: Status => IndexerStatus as crate::mcp::views::IndexerStatusSummary);
mcp_without_args!(list: Categories => IndexerCategory);

/// Builds a triage window ending now unless `end` says otherwise.
#[cfg(any(feature = "cli", feature = "mcp"))]
fn triage_query(
    start: Option<jiff::Timestamp>,
    end: Option<jiff::Timestamp>,
    history_limit: prowlarr_core::models::TriageHistoryLimit,
) -> IndexerTriageQuery {
    let mut query = IndexerTriageQuery::new(jiff::Timestamp::now()).history_limit(history_limit);
    if let Some(start) = start {
        query = query.start_date(start);
    }
    if let Some(end) = end {
        query = query.end_date(end);
    }
    query
}

#[cfg(feature = "cli")]
mod cli_args {
    use jiff::Timestamp;
    use prowlarr_core::models::{DownloadProtocol, IndexerId, TagId, TriageHistoryLimit};
    use prowlarr_core::{IndexerStatisticsQuery, IndexerTriageQuery};

    use super::MAX_TRIAGE_HISTORY_LIMIT;
    use crate::Failure;
    use crate::cli::CliOperation;

    #[derive(Debug, clap::Args)]
    pub struct StatsArgs {
        /// Optional inclusive UTC range start (RFC 3339).
        #[arg(long)]
        pub start: Option<Timestamp>,
        /// Optional inclusive UTC range end (RFC 3339).
        #[arg(long)]
        pub end: Option<Timestamp>,
        /// Persisted indexer to include; repeat to preserve multiple indexers.
        #[arg(long = "indexer-id", value_name = "INDEXER_ID")]
        pub indexer_ids: Vec<IndexerId>,
        /// Download protocol to include; repeat to preserve multiple protocols.
        #[arg(long = "protocol", value_enum)]
        pub protocols: Vec<DownloadProtocol>,
        /// Persisted tag to include; repeat to preserve multiple tags.
        #[arg(long = "tag-id", value_name = "TAG_ID")]
        pub tag_ids: Vec<TagId>,
    }

    impl CliOperation for super::Stats {
        type Args = StatsArgs;
        fn params(
            args: &StatsArgs,
            _stdin: &mut dyn std::io::Read,
        ) -> Result<IndexerStatisticsQuery, Failure> {
            let mut query = IndexerStatisticsQuery::default();
            if let Some(start) = args.start {
                query = query.start_date(start);
            }
            if let Some(end) = args.end {
                query = query.end_date(end);
            }
            for &id in &args.indexer_ids {
                query = query.indexer(id);
            }
            for protocol in &args.protocols {
                query = query.protocol(protocol.clone());
            }
            for &id in &args.tag_ids {
                query = query.tag(id);
            }
            Ok(query)
        }
    }

    #[derive(Debug, clap::Args)]
    pub struct TriageArgs {
        /// Optional inclusive UTC window start (RFC 3339); defaults to 24 hours
        /// before the window end.
        #[arg(long)]
        pub start: Option<Timestamp>,
        /// Optional inclusive UTC window end (RFC 3339); defaults to now.
        #[arg(long)]
        pub end: Option<Timestamp>,
        /// Maximum recent history records read per non-healthy indexer, from 1
        /// through 50.
        #[arg(
            long,
            default_value_t = TriageHistoryLimit::new_const::<{ IndexerTriageQuery::DEFAULT_HISTORY_LIMIT.get() }>()
        )]
        pub history_limit: TriageHistoryLimit<MAX_TRIAGE_HISTORY_LIMIT>,
    }

    impl CliOperation for super::Triage {
        type Args = TriageArgs;
        fn params(
            args: &TriageArgs,
            _stdin: &mut dyn std::io::Read,
        ) -> Result<IndexerTriageQuery, Failure> {
            Ok(super::triage_query(
                args.start,
                args.end,
                args.history_limit.uncapped(),
            ))
        }
    }
}

#[cfg(feature = "mcp")]
mod mcp_args {
    use jiff::Timestamp;
    use prowlarr_core::models::{
        DownloadProtocol, IndexerId, IndexerStats, TagId, TriageHistoryLimit,
    };
    use prowlarr_core::{IndexerStatisticsQuery, IndexerTriage, IndexerTriageQuery};
    use schemars::JsonSchema;
    use serde::Deserialize;

    use super::MAX_TRIAGE_HISTORY_LIMIT;
    use crate::Failure;
    use crate::mcp::McpOperation;

    /// Download protocol of an indexer. Closed, because Prowlarr answers a
    /// protocol it does not know with empty statistics instead of an error.
    #[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
    #[serde(rename_all = "snake_case")]
    #[schemars(inline)]
    enum ProtocolParam {
        Torrent,
        Usenet,
    }

    impl From<ProtocolParam> for DownloadProtocol {
        fn from(protocol: ProtocolParam) -> Self {
            match protocol {
                ProtocolParam::Torrent => Self::Torrent,
                ProtocolParam::Usenet => Self::Usenet,
            }
        }
    }

    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct IndexerStatsParams {
        /// Optional inclusive UTC range start as an RFC 3339 timestamp.
        #[serde(default, deserialize_with = "crate::mcp::optional_timestamp")]
        #[schemars(with = "Option<prowlarr_core::models::TimestampSchema>")]
        start: Option<Timestamp>,
        /// Optional inclusive UTC range end as an RFC 3339 timestamp.
        #[serde(default, deserialize_with = "crate::mcp::optional_timestamp")]
        #[schemars(with = "Option<prowlarr_core::models::TimestampSchema>")]
        end: Option<Timestamp>,
        /// Ordered positive persisted indexer identifiers.
        #[serde(default)]
        #[schemars(transform = crate::mcp::id_list_schema)]
        indexers: Vec<IndexerId>,
        /// Ordered download protocols.
        #[serde(default)]
        protocols: Vec<ProtocolParam>,
        /// Ordered positive persisted tag identifiers.
        #[serde(default)]
        #[schemars(transform = crate::mcp::id_list_schema)]
        tags: Vec<TagId>,
    }

    impl McpOperation for super::Stats {
        type Args = IndexerStatsParams;
        type Shape = ();
        type Result = IndexerStats;
        fn params(params: IndexerStatsParams) -> Result<(IndexerStatisticsQuery, ()), Failure> {
            if let (Some(start), Some(end)) = (&params.start, &params.end)
                && start > end
            {
                return Err(Failure::Input(
                    "invalid start: must not be later than end".to_string(),
                ));
            }
            let mut query = IndexerStatisticsQuery::default();
            if let Some(start) = params.start {
                query = query.start_date(start);
            }
            if let Some(end) = params.end {
                query = query.end_date(end);
            }
            for id in params.indexers {
                query = query.indexer(id);
            }
            for protocol in params.protocols {
                query = query.protocol(protocol.into());
            }
            for id in params.tags {
                query = query.tag(id);
            }
            Ok((query, ()))
        }
        fn result(output: IndexerStats, (): ()) -> IndexerStats {
            output
        }
    }

    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct TriageIndexersParams {
        /// Optional inclusive UTC window start as an RFC 3339 timestamp; defaults
        /// to 24 hours before the window end.
        #[serde(default, deserialize_with = "crate::mcp::optional_timestamp")]
        #[schemars(with = "Option<prowlarr_core::models::TimestampSchema>")]
        start: Option<Timestamp>,
        /// Optional inclusive UTC window end as an RFC 3339 timestamp; defaults to now.
        #[serde(default, deserialize_with = "crate::mcp::optional_timestamp")]
        #[schemars(with = "Option<prowlarr_core::models::TimestampSchema>")]
        end: Option<Timestamp>,
        /// Maximum recent history records read per non-healthy indexer, from 1 through 50.
        #[serde(default = "default_triage_history_limit")]
        history_limit: TriageHistoryLimit<MAX_TRIAGE_HISTORY_LIMIT>,
    }

    const fn default_triage_history_limit() -> TriageHistoryLimit<MAX_TRIAGE_HISTORY_LIMIT> {
        TriageHistoryLimit::new_const::<{ IndexerTriageQuery::DEFAULT_HISTORY_LIMIT.get() }>()
    }

    impl McpOperation for super::Triage {
        type Args = TriageIndexersParams;
        type Shape = ();
        type Result = IndexerTriage;
        fn params(params: TriageIndexersParams) -> Result<(IndexerTriageQuery, ()), Failure> {
            Ok((
                super::triage_query(params.start, params.end, params.history_limit.uncapped()),
                (),
            ))
        }
        fn result(output: IndexerTriage, (): ()) -> IndexerTriage {
            output
        }
    }
}
