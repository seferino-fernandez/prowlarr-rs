//! Paged, date-bounded and per-indexer history reads.

use jiff::Timestamp;
use prowlarr_core::models::{
    History, HistoryEventFilter, HistoryLimit, HistoryPage, IndexerId, Page, PageSize, RecordPage,
};
use prowlarr_core::{HistoryQuery, ProwlarrClient};

#[cfg(feature = "mcp")]
use super::mcp;
use super::spec;
#[cfg(feature = "cli")]
use super::{cli, with_examples};
#[cfg(feature = "cli")]
use crate::views;
use crate::{Operation, Policy, Spec};

#[cfg(feature = "cli")]
const GROUP: &str = "history";

/// Lists one page of history.
pub struct List;

impl Operation for List {
    type Params = HistoryQuery;
    type Output = HistoryPage;
    const SPEC: Spec = spec!(
        "history_list",
        "List Prowlarr history",
        Policy::READ,
        with_examples(
            cli(GROUP, "list", "List one page of history", views::HISTORY),
            "Examples:\n  prowlarr history list\n  prowlarr history list --page 2 --page-size 100\n  prowlarr history list --event-type releaseGrabbed --indexer-id 7"
        ),
        mcp(
            "prowlarr_list_history",
            "List one page of Prowlarr history as compact summaries (`id`, `date`, `eventType`, `indexerId`, `successful`) with `page`, `page_size`, `total_records`, `sort_key` and `sort_direction`; set `verbose` for full records. Filter by optional `page`, `page_size` (default 25, at most 100), `sort_direction` by date, ordered `event_types` and `indexer_ids`, `successful` and `download_id`"
        ),
    );

    async fn call(
        client: &ProwlarrClient,
        query: HistoryQuery,
    ) -> prowlarr_core::Result<HistoryPage> {
        client.history().list(query).await
    }
}

/// The inclusive lower bound and optional event type of a history read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SinceParams {
    /// Inclusive lower bound.
    pub date: Timestamp,
    /// Event type to include.
    pub event_type: Option<HistoryEventFilter>,
}

/// Lists history recorded at or after a UTC timestamp.
pub struct Since;

impl Operation for Since {
    type Params = SinceParams;
    type Output = Vec<History>;
    const SPEC: Spec = spec!(
        "history_since",
        "List Prowlarr history since a date",
        Policy::READ,
        cli(
            GROUP,
            "since",
            "List history recorded at or after a UTC timestamp",
            views::HISTORY
        ),
        hidden: "the MCP server reads it a page at a time",
    );

    async fn call(
        client: &ProwlarrClient,
        params: SinceParams,
    ) -> prowlarr_core::Result<Vec<History>> {
        client.history().since(params.date, params.event_type).await
    }
}

/// Lists one page of the history recorded at or after a UTC timestamp.
pub struct SincePage;

impl Operation for SincePage {
    type Params = (SinceParams, Page, PageSize);
    type Output = RecordPage<History>;
    const SPEC: Spec = spec!(
        "history_since_page",
        "List Prowlarr history since a date",
        Policy::READ,
        hidden: "the CLI prints the whole list",
        crate::McpFace {
            covers: &[Since::SPEC.id],
            ..mcp(
                "prowlarr_list_history_since",
                "List one page of the Prowlarr history recorded at or after the RFC 3339 `date`, oldest first, optionally for one `event_type`, as compact summaries (`id`, `date`, `eventType`, `indexerId`, `successful`) with `page`, `page_size` (default 25, at most 100) and `total_records`; set `verbose` for full records. The newest records are on the last page"
            )
        },
    );

    async fn call(
        client: &ProwlarrClient,
        (since, page, page_size): Self::Params,
    ) -> prowlarr_core::Result<RecordPage<History>> {
        client
            .history()
            .since_page(since.date, since.event_type, page, page_size)
            .await
    }
}

/// One indexer, a record limit and an optional event type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexerParams {
    /// Persisted indexer.
    pub indexer_id: IndexerId,
    /// Maximum number of records.
    pub limit: HistoryLimit,
    /// Event type to include.
    pub event_type: Option<HistoryEventFilter>,
}

/// Lists one indexer's most recent history.
pub struct Indexer;

impl Operation for Indexer {
    type Params = IndexerParams;
    type Output = Vec<History>;
    const SPEC: Spec = spec!(
        "history_indexer",
        "List Prowlarr indexer history",
        Policy::READ,
        cli(
            GROUP,
            "indexer",
            "List one indexer's most recent history",
            views::HISTORY
        ),
        mcp(
            "prowlarr_list_indexer_history",
            "List one Prowlarr indexer's most recent history, optionally for one `event_type`, as compact summaries (`id`, `date`, `eventType`, `indexerId`, `successful`); `limit` defaults to 25 (at most 100), and `verbose` returns full records"
        ),
    );

    async fn call(
        client: &ProwlarrClient,
        params: IndexerParams,
    ) -> prowlarr_core::Result<Vec<History>> {
        client
            .history()
            .for_indexer(params.indexer_id, params.limit, params.event_type)
            .await
    }
}

#[cfg(feature = "cli")]
mod cli_args {
    use jiff::Timestamp;
    use prowlarr_core::HistoryQuery;
    use prowlarr_core::models::{HistoryEventFilter, HistoryLimit, IndexerId, SortDirection};

    use super::{IndexerParams, SinceParams};
    use crate::Failure;
    use crate::cli::{CliOperation, PageArgs};

    #[derive(Debug, clap::Args)]
    pub struct ListArgs {
        #[command(flatten)]
        pub paging: PageArgs,
        /// Date sort direction.
        #[arg(long, value_enum)]
        pub sort_direction: Option<SortDirection>,
        /// Event type to include (unknown, releaseGrabbed, indexerQuery,
        /// indexerRss, indexerAuth, indexerInfo); repeat to preserve multiple
        /// event types.
        #[arg(long = "event-type", value_name = "EVENT_TYPE", value_enum)]
        pub event_types: Vec<HistoryEventFilter>,
        /// Include only successful (`true`) or failed (`false`) records.
        #[arg(long, value_name = "true|false")]
        pub successful: Option<bool>,
        /// Include only records for this download identifier.
        #[arg(long)]
        pub download_id: Option<String>,
        /// Persisted indexer to include; repeat to preserve multiple indexers.
        #[arg(long = "indexer-id", value_name = "INDEXER_ID")]
        pub indexer_ids: Vec<IndexerId>,
    }

    impl CliOperation for super::List {
        type Args = ListArgs;
        fn params(
            args: &ListArgs,
            _stdin: &mut dyn std::io::Read,
        ) -> Result<HistoryQuery, Failure> {
            let mut query = HistoryQuery::default();
            if let Some(value) = args.paging.page {
                query = query.page(value);
            }
            query = query.page_size(args.paging.page_size.uncapped());
            if let Some(value) = &args.sort_direction {
                query = query.sort_direction(value.clone());
            }
            for value in &args.event_types {
                query = query.event_type(*value);
            }
            if let Some(value) = args.successful {
                query = query.successful(value);
            }
            if let Some(value) = &args.download_id {
                query = query.download_id(value.clone());
            }
            for id in &args.indexer_ids {
                query = query.indexer(*id);
            }
            Ok(query)
        }
    }

    #[derive(Debug, clap::Args)]
    pub struct SinceArgs {
        /// Inclusive lower bound (RFC 3339).
        #[arg(long)]
        pub date: Timestamp,
        /// Event type to include (unknown, releaseGrabbed, indexerQuery,
        /// indexerRss, indexerAuth, indexerInfo).
        #[arg(long, value_enum)]
        pub event_type: Option<HistoryEventFilter>,
    }

    impl CliOperation for super::Since {
        type Args = SinceArgs;
        fn params(
            args: &SinceArgs,
            _stdin: &mut dyn std::io::Read,
        ) -> Result<SinceParams, Failure> {
            Ok(SinceParams {
                date: args.date,
                event_type: args.event_type,
            })
        }
    }

    #[derive(Debug, clap::Args)]
    pub struct IndexerArgs {
        /// Positive persisted indexer identifier.
        pub indexer_id: IndexerId,
        /// Event type to include (unknown, releaseGrabbed, indexerQuery,
        /// indexerRss, indexerAuth, indexerInfo).
        #[arg(long, value_enum)]
        pub event_type: Option<HistoryEventFilter>,
        /// Maximum number of records to return.
        #[arg(long, default_value_t = HistoryLimit::new_const::<50>())]
        pub limit: HistoryLimit,
    }

    impl CliOperation for super::Indexer {
        type Args = IndexerArgs;
        fn params(
            args: &IndexerArgs,
            _stdin: &mut dyn std::io::Read,
        ) -> Result<IndexerParams, Failure> {
            Ok(IndexerParams {
                indexer_id: args.indexer_id,
                limit: args.limit,
                event_type: args.event_type,
            })
        }
    }
}

#[cfg(feature = "mcp")]
mod mcp_args {
    use jiff::Timestamp;
    use prowlarr_core::HistoryQuery;
    use prowlarr_core::models::{
        History, HistoryEventFilter, HistoryLimit, HistoryPage, IndexerId, Page, PageSize,
        RecordPage, SortDirection,
    };
    use schemars::JsonSchema;
    use serde::Deserialize;

    use super::{IndexerParams, SinceParams};
    use crate::Failure;
    use crate::mcp::views::{HistorySummary, Projection};
    use crate::mcp::{Items, McpOperation};

    type HistoryItems = Items<Projection<HistorySummary, History>>;

    /// Most records one `prowlarr_list_history` or
    /// `prowlarr_list_history_since` page returns, so the page fits the MCP
    /// response budget.
    const MAX_HISTORY_PAGE_SIZE: i32 = 100;

    /// Most records one `prowlarr_list_indexer_history` call returns, so the
    /// records fit the MCP response budget.
    const MAX_INDEXER_HISTORY_LIMIT: i32 = 100;

    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListHistoryParams {
        /// Optional positive one-based page number.
        page: Option<Page>,
        /// Number of records per page, from 1 through 100.
        #[serde(default = "default_history_page_size")]
        page_size: PageSize<MAX_HISTORY_PAGE_SIZE>,
        /// Optional date sort direction.
        sort_direction: Option<SortDirection>,
        /// Ordered event types to include.
        #[serde(default)]
        event_types: Vec<HistoryEventFilter>,
        /// Include only successful (`true`) or failed (`false`) records.
        successful: Option<bool>,
        /// Include only records for this download identifier.
        download_id: Option<String>,
        /// Ordered positive persisted indexer identifiers to include.
        #[serde(default)]
        #[schemars(transform = crate::mcp::id_list_schema)]
        indexer_ids: Vec<IndexerId>,
        /// Return full records instead of compact summaries.
        #[serde(default)]
        verbose: bool,
    }

    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListHistorySinceParams {
        /// Inclusive UTC lower bound as an RFC 3339 timestamp.
        #[serde(deserialize_with = "crate::mcp::timestamp")]
        #[schemars(with = "prowlarr_core::models::TimestampSchema")]
        date: Timestamp,
        /// Optional event type to include.
        event_type: Option<HistoryEventFilter>,
        /// Optional positive one-based page number.
        page: Option<Page>,
        /// Number of records per page, from 1 through 100.
        #[serde(default = "default_history_page_size")]
        page_size: PageSize<MAX_HISTORY_PAGE_SIZE>,
        /// Return full records instead of compact summaries.
        #[serde(default)]
        verbose: bool,
    }

    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListIndexerHistoryParams {
        /// Positive persisted indexer identifier.
        indexer_id: IndexerId,
        /// Optional event type to include.
        event_type: Option<HistoryEventFilter>,
        /// Maximum number of records to return, from 1 through 100.
        #[serde(default = "default_indexer_history_limit")]
        limit: HistoryLimit<MAX_INDEXER_HISTORY_LIMIT>,
        /// Return full records instead of compact summaries.
        #[serde(default)]
        verbose: bool,
    }

    const fn default_history_page_size() -> PageSize<MAX_HISTORY_PAGE_SIZE> {
        PageSize::new_const::<25>()
    }

    const fn default_indexer_history_limit() -> HistoryLimit<MAX_INDEXER_HISTORY_LIMIT> {
        HistoryLimit::new_const::<25>()
    }

    impl McpOperation for super::List {
        type Args = ListHistoryParams;
        type Shape = bool;
        type Result = HistoryItems;
        fn params(params: ListHistoryParams) -> Result<(HistoryQuery, bool), Failure> {
            let mut query = HistoryQuery::default().page_size(params.page_size.uncapped());
            if let Some(value) = params.page {
                query = query.page(value);
            }
            if let Some(value) = params.sort_direction {
                if matches!(value, SortDirection::Other(_)) {
                    return Err(Failure::Input(
                        "invalid sort_direction: expected default, ascending, or descending"
                            .to_string(),
                    ));
                }
                query = query.sort_direction(value);
            }
            for value in params.event_types {
                query = query.event_type(value);
            }
            if let Some(value) = params.successful {
                query = query.successful(value);
            }
            if let Some(value) = params.download_id {
                query = query.download_id(value);
            }
            for value in params.indexer_ids {
                query = query.indexer(value);
            }
            Ok((query, params.verbose))
        }
        fn result(output: HistoryPage, verbose: bool) -> HistoryItems {
            Items::project(output.records.unwrap_or_default(), verbose)
                .paged(output.page, output.page_size, output.total_records)
                .sorted(output.sort_key, output.sort_direction)
                .with_extra(output.extra)
        }
    }

    impl McpOperation for super::SincePage {
        type Args = ListHistorySinceParams;
        type Shape = bool;
        type Result = HistoryItems;
        fn params(params: ListHistorySinceParams) -> Result<(Self::Params, bool), Failure> {
            let since = SinceParams {
                date: params.date,
                event_type: params.event_type,
            };
            let page = params.page.unwrap_or(Page::new_const::<1>());
            Ok(((since, page, params.page_size.uncapped()), params.verbose))
        }
        fn result(output: RecordPage<History>, verbose: bool) -> HistoryItems {
            Items::project_page(output, verbose)
        }
    }

    impl McpOperation for super::Indexer {
        type Args = ListIndexerHistoryParams;
        type Shape = bool;
        type Result = HistoryItems;
        fn params(params: ListIndexerHistoryParams) -> Result<(IndexerParams, bool), Failure> {
            Ok((
                IndexerParams {
                    indexer_id: params.indexer_id,
                    limit: params.limit.uncapped(),
                    event_type: params.event_type,
                },
                params.verbose,
            ))
        }
        fn result(output: Vec<History>, verbose: bool) -> HistoryItems {
            Items::project(output, verbose)
        }
    }
}
