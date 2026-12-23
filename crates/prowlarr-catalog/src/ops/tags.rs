//! Tag and tag-usage reads.

use prowlarr_core::ProwlarrClient;
use prowlarr_core::models::{Tag, TagDetails, TagId};

#[cfg(feature = "cli")]
use super::cli;
#[cfg(feature = "mcp")]
use super::mcp;
use super::{cli_without_args, mcp_by_id, mcp_without_args, spec};
#[cfg(feature = "cli")]
use crate::views;
use crate::{Operation, Policy, Spec};

#[cfg(feature = "cli")]
const GROUP: &str = "tags";

/// Lists every tag.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Tag>;
    const SPEC: Spec = spec!(
        "tags_list",
        "List Prowlarr tags",
        Policy::READ,
        cli(GROUP, "list", "List every tag", views::TAGS),
        mcp(
            "prowlarr_list_tags",
            "List every Prowlarr tag as compact summaries (`id`, `label`); set `verbose` for full records"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Vec<Tag>> {
        client.tags().list().await
    }
}

/// Shows one tag.
pub struct Get;

impl Operation for Get {
    type Params = TagId;
    type Output = Tag;
    const SPEC: Spec = spec!(
        "tags_get",
        "Get Prowlarr tag",
        Policy::READ,
        cli(GROUP, "get", "Show one tag by id", views::TAGS),
        mcp(
            "prowlarr_get_tag",
            "Get one Prowlarr tag by positive persisted id"
        ),
    );

    async fn call(client: &ProwlarrClient, id: TagId) -> prowlarr_core::Result<Tag> {
        client.tags().get(id).await
    }
}

/// Lists every tag with the IDs of the resources that use it.
pub struct ListDetails;

impl Operation for ListDetails {
    type Params = ();
    type Output = Vec<TagDetails>;
    const SPEC: Spec = spec!(
        "tag_details_list",
        "List Prowlarr tag details",
        Policy::READ,
        cli(
            "tag-details",
            "list",
            "List every tag with the IDs of the resources that use it",
            views::TAG_DETAILS
        ),
        mcp(
            "prowlarr_list_tag_details",
            "List every Prowlarr tag with the IDs of the resources that use it"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Vec<TagDetails>> {
        client.tags().list_details().await
    }
}

/// Shows one tag with the IDs of the resources that use it.
pub struct GetDetails;

impl Operation for GetDetails {
    type Params = TagId;
    type Output = TagDetails;
    const SPEC: Spec = spec!(
        "tag_details_get",
        "Get Prowlarr tag details",
        Policy::READ,
        cli(
            "tag-details",
            "get",
            "Show one tag by id with the IDs of the resources that use it",
            views::TAG_DETAILS
        ),
        mcp(
            "prowlarr_get_tag_details",
            "Get one Prowlarr tag by positive persisted id with the IDs of the resources that use it"
        ),
    );

    async fn call(client: &ProwlarrClient, id: TagId) -> prowlarr_core::Result<TagDetails> {
        client.tags().get_details(id).await
    }
}

cli_without_args!(List, ListDetails);
mcp_without_args!(compact: List => Tag as crate::mcp::views::TagSummary);
mcp_without_args!(list: ListDetails => TagDetails);
mcp_by_id!(Get => TagId, GetDetails => TagId);

#[cfg(feature = "cli")]
mod cli_args {
    use prowlarr_core::models::TagId;

    use crate::Failure;
    use crate::cli::CliOperation;

    #[derive(Debug, clap::Args)]
    pub struct IdArgs {
        /// Positive persisted tag identifier.
        pub id: TagId,
    }

    impl CliOperation for super::Get {
        type Args = IdArgs;
        fn params(args: &IdArgs, _stdin: &mut dyn std::io::Read) -> Result<TagId, Failure> {
            Ok(args.id)
        }
    }

    impl CliOperation for super::GetDetails {
        type Args = IdArgs;
        fn params(args: &IdArgs, _stdin: &mut dyn std::io::Read) -> Result<TagId, Failure> {
            Ok(args.id)
        }
    }
}
