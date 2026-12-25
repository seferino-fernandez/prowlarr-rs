//! Release search and complete single or bulk grabs.

use prowlarr_core::models::{IndexerId, Reference, Release};
use prowlarr_core::{ProwlarrClient, SearchQuery};
use serde::Serialize;

#[cfg(feature = "mcp")]
use super::mcp;
use super::spec;
#[cfg(feature = "cli")]
use super::{cli, with_examples};
#[cfg(feature = "cli")]
use crate::views;
use crate::{Operation, Policy, Spec};

#[cfg(feature = "cli")]
const GROUP: &str = "releases";

/// Searches configured external indexers for releases.
pub struct Search;

impl Operation for Search {
    type Params = SearchQuery;
    type Output = Vec<Release>;
    const SPEC: Spec = spec!(
        "releases_search",
        "Search Prowlarr releases",
        Policy::SEARCH,
        with_examples(
            cli(
                GROUP,
                "search",
                "Search configured external indexers for releases",
                views::RELEASES
            ),
            "Examples:\n  prowlarr releases search --query ubuntu\n  prowlarr releases search --query ubuntu --indexer-id 7 --category-id 2000\n  prowlarr -o json releases search --query ubuntu > results.json"
        ),
        mcp(
            "prowlarr_search_releases",
            "Search configured external indexers for matching releases by optional `query` and `type`, ordered `indexer_ids` and `categories`, `limit` (default 25, at most 100) and nonnegative `offset`; more releases than `limit` can come back, because an indexer can ignore it and Prowlarr does not trim the results"
        ),
    );

    async fn call(
        client: &ProwlarrClient,
        query: SearchQuery,
    ) -> prowlarr_core::Result<Vec<Release>> {
        client.search().search(query).await
    }
}

/// Grabs one complete release.
pub struct Grab;

impl Operation for Grab {
    type Params = Release;
    type Output = Release;
    const SPEC: Spec = spec!(
        "releases_grab",
        "Grab Prowlarr release",
        Policy::EXTERNAL_ACTION,
        with_examples(
            cli(
                GROUP,
                "grab",
                "Grab one complete release JSON object from a file or `-` for stdin",
                views::RELEASES
            ),
            "Examples:\n  prowlarr releases grab release.json\n  prowlarr -o json releases search --query ubuntu | jq '.[0]' | prowlarr releases grab -"
        ),
        mcp(
            "prowlarr_grab_release",
            "Grab one complete `Release` body, as a search returns it, through a configured download client; not idempotent"
        ),
    );

    async fn call(client: &ProwlarrClient, release: Release) -> prowlarr_core::Result<Release> {
        client.search().grab(&release).await
    }
}

/// The result of a bulk grab.
///
/// It serializes as the grabbed releases alone, which is Prowlarr's answer.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct BulkGrab {
    /// The releases that Prowlarr grabbed.
    pub grabbed: Vec<Release>,
    /// The requested releases that Prowlarr left out of its answer, because it
    /// could not grab them.
    #[serde(skip)]
    pub failed: Vec<Release>,
}

impl BulkGrab {
    /// Compares Prowlarr's answer with the request.
    ///
    /// Prowlarr identifies a release by its indexer and guid. It answers with
    /// one release for each one it grabbed, also when the request repeats one.
    fn new(requested: Vec<Release>, grabbed: Vec<Release>) -> Self {
        let mut answered = grabbed.iter().map(identity).collect::<Vec<_>>();
        let failed = requested
            .into_iter()
            .filter(|release| {
                let found = answered.iter().position(|id| *id == identity(release));
                if let Some(index) = found {
                    answered.swap_remove(index);
                }
                found.is_none()
            })
            .collect();
        Self { grabbed, failed }
    }
}

const fn identity(release: &Release) -> (&Option<Reference<IndexerId>>, &Option<String>) {
    (&release.indexer_id, &release.guid)
}

/// Grabs an ordered array of complete releases.
pub struct GrabBulk;

impl Operation for GrabBulk {
    type Params = Vec<Release>;
    type Output = BulkGrab;
    const SPEC: Spec = spec!(
        "releases_bulk_grab",
        "Grab Prowlarr releases",
        Policy::EXTERNAL_ACTION,
        cli(
            GROUP,
            "bulk-grab",
            "Grab an ordered array of complete releases from a file or `-` for stdin; exits 3 when Prowlarr grabs only some of them",
            views::RELEASES
        ),
        mcp(
            "prowlarr_grab_releases",
            "Grab an ordered array of complete `Release` bodies through configured download clients; not idempotent. `items` are the grabbed releases and `failed` lists the requested ones that Prowlarr could not grab"
        ),
    );

    async fn call(
        client: &ProwlarrClient,
        releases: Vec<Release>,
    ) -> prowlarr_core::Result<BulkGrab> {
        let grabbed = client.search().grab_bulk(&releases).await?;
        Ok(BulkGrab::new(releases, grabbed))
    }
}

/// The CLI face: limits up to 1000 and bodies from a file or stdin.
#[cfg(feature = "cli")]
pub mod cli_args {
    use prowlarr_core::SearchQuery;
    use prowlarr_core::models::{CategoryId, IndexerId, Offset, Release, SearchLimit, SearchType};

    use super::BulkGrab;
    use crate::Failure;
    use crate::cli::{CliOperation, Outcome, SourceArgs, read_json};

    /// Largest `--limit` that `releases search` accepts.
    const MAX_SEARCH_LIMIT: i32 = 1000;

    /// `releases search` arguments.
    #[derive(Debug, clap::Args)]
    pub struct SearchArgs {
        /// Optional free-form search text.
        #[arg(long)]
        pub query: Option<String>,
        /// Optional Prowlarr search type.
        #[arg(long = "type", value_enum)]
        pub search_type: Option<SearchType>,
        /// Persisted indexer to search; repeat to preserve multiple indexers.
        #[arg(long = "indexer-id", value_name = "INDEXER_ID")]
        pub indexer_ids: Vec<IndexerId>,
        /// Newznab category to search; repeat to preserve multiple categories.
        #[arg(long = "category-id", value_name = "CATEGORY_ID")]
        pub category_ids: Vec<CategoryId>,
        /// Result limit passed to Prowlarr; an indexer can ignore it, so more releases can come back.
        #[arg(long, default_value_t = SearchLimit::new_const::<50>())]
        pub limit: SearchLimit<MAX_SEARCH_LIMIT>,
        /// Result offset passed to Prowlarr; an indexer without paging returns nothing when it is above 0.
        #[arg(long, default_value_t = Offset::new_const::<0>())]
        pub offset: Offset,
    }

    impl CliOperation for super::Search {
        type Args = SearchArgs;
        fn params(
            args: &SearchArgs,
            _stdin: &mut dyn std::io::Read,
        ) -> Result<SearchQuery, Failure> {
            let mut search = SearchQuery::default()
                .limit(args.limit.uncapped())
                .offset(args.offset);
            if let Some(query) = &args.query {
                search = search.query(query);
            }
            if let Some(search_type) = args.search_type {
                search = search.search_type(search_type);
            }
            for &id in &args.indexer_ids {
                search = search.indexer(id);
            }
            for &category in &args.category_ids {
                search = search.category(category);
            }
            Ok(search)
        }
    }

    impl CliOperation for super::Grab {
        type Args = SourceArgs;
        fn params(args: &SourceArgs, stdin: &mut dyn std::io::Read) -> Result<Release, Failure> {
            read_json(&args.source, stdin)
        }
    }

    impl CliOperation for super::GrabBulk {
        type Args = SourceArgs;
        fn params(
            args: &SourceArgs,
            stdin: &mut dyn std::io::Read,
        ) -> Result<Vec<Release>, Failure> {
            read_json(&args.source, stdin)
        }

        fn outcome(_args: &SourceArgs, output: &BulkGrab) -> Outcome {
            let failed = output.failed.len();
            if failed == 0 {
                return Outcome::Success;
            }
            // A guid can be a download link with a key in it, so only titles
            // are named.
            let titles = output
                .failed
                .iter()
                .map(|release| {
                    release
                        .title
                        .as_deref()
                        .unwrap_or("a release without a title")
                })
                .collect::<Vec<_>>()
                .join("; ");
            let requested = output.grabbed.len().saturating_add(failed);
            Outcome::Failed(format!(
                "{failed} of {requested} releases not grabbed: {titles}"
            ))
        }
    }
}

/// The MCP face: limits up to 100 and inline bodies.
#[cfg(feature = "mcp")]
pub mod mcp_args {
    use prowlarr_core::SearchQuery;
    use prowlarr_core::models::{
        CategoryId, IndexerId, Offset, Reference, Release, SearchLimit, SearchType,
    };
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    use super::BulkGrab;
    use crate::Failure;
    use crate::mcp::{BodyParams, Items, McpOperation, decode_body};

    /// Largest `limit` that `prowlarr_search_releases` accepts, kept low because
    /// the whole result must fit the MCP response budget.
    const MAX_SEARCH_LIMIT: i32 = 100;

    /// `prowlarr_search_releases` arguments.
    #[derive(Debug, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct SearchReleasesParams {
        /// Optional free-form search text.
        query: Option<String>,
        /// Optional Prowlarr search type.
        #[serde(rename = "type")]
        search_type: Option<SearchType>,
        /// Ordered positive persisted indexer identifiers.
        #[serde(default)]
        #[schemars(transform = crate::mcp::id_list_schema)]
        indexer_ids: Vec<IndexerId>,
        /// Ordered Newznab category numbers.
        #[serde(default)]
        #[schemars(transform = crate::mcp::id_list_schema)]
        categories: Vec<CategoryId>,
        /// Result limit passed to Prowlarr, from 0 through 100; an indexer can
        /// ignore it, so more releases can come back.
        #[serde(default = "default_search_limit")]
        limit: SearchLimit<MAX_SEARCH_LIMIT>,
        /// Nonnegative result offset passed to Prowlarr; an indexer without
        /// paging returns nothing when it is above 0.
        #[serde(default = "default_search_offset")]
        offset: Offset,
    }

    const fn default_search_limit() -> SearchLimit<MAX_SEARCH_LIMIT> {
        SearchLimit::new_const::<25>()
    }

    const fn default_search_offset() -> Offset {
        Offset::new_const::<0>()
    }

    impl McpOperation for super::Search {
        type Args = SearchReleasesParams;
        type Shape = ();
        type Result = Items<Release>;
        fn params(params: SearchReleasesParams) -> Result<(SearchQuery, ()), Failure> {
            let mut query = SearchQuery::default()
                .limit(params.limit.uncapped())
                .offset(params.offset);
            if let Some(value) = params.query {
                query = query.query(value);
            }
            if let Some(value) = params.search_type {
                query = query.search_type(value);
            }
            for value in params.indexer_ids {
                query = query.indexer(value);
            }
            for value in params.categories {
                query = query.category(value);
            }
            Ok((query, ()))
        }
        fn result(output: Vec<Release>, (): ()) -> Items<Release> {
            output.into()
        }
    }

    impl McpOperation for super::Grab {
        type Args = BodyParams;
        type Shape = ();
        type Result = Release;
        fn params(params: BodyParams) -> Result<(Release, ()), Failure> {
            Ok((decode_body(params.body, "body", "Release")?, ()))
        }
        fn result(output: Release, (): ()) -> Release {
            output
        }
    }

    /// `prowlarr_grab_releases` result.
    #[derive(Debug, Serialize, JsonSchema)]
    pub struct GrabbedReleases {
        /// Releases that Prowlarr grabbed.
        items: Vec<Release>,
        /// Number of grabbed releases.
        count: usize,
        /// Requested releases that Prowlarr could not grab.
        failed: Vec<FailedGrab>,
    }

    /// One release that Prowlarr could not grab.
    #[derive(Debug, Serialize, JsonSchema)]
    #[serde(rename_all = "camelCase")]
    pub struct FailedGrab {
        /// The release's indexer.
        indexer_id: Option<Reference<IndexerId>>,
        /// The release's identifier on that indexer.
        guid: Option<String>,
        /// The release's title.
        title: Option<String>,
    }

    impl From<Release> for FailedGrab {
        fn from(release: Release) -> Self {
            Self {
                indexer_id: release.indexer_id,
                guid: release.guid,
                title: release.title,
            }
        }
    }

    impl McpOperation for super::GrabBulk {
        type Args = BodyParams;
        type Shape = ();
        type Result = GrabbedReleases;
        fn params(params: BodyParams) -> Result<(Vec<Release>, ()), Failure> {
            Ok((decode_body(params.body, "body", "array of Release")?, ()))
        }
        fn result(output: BulkGrab, (): ()) -> GrabbedReleases {
            GrabbedReleases {
                count: output.grabbed.len(),
                items: output.grabbed,
                failed: output.failed.into_iter().map(FailedGrab::from).collect(),
            }
        }
    }
}
