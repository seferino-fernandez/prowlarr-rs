//! Application-profile operations.

use prowlarr_core::ProwlarrClient;
use prowlarr_core::models::{AppProfile, AppProfileId};

#[cfg(feature = "cli")]
use super::cli;
#[cfg(feature = "mcp")]
use super::mcp;
use super::{cli_without_args, mcp_by_id, mcp_without_args, spec};
use crate::{Operation, Policy, Receipt, Spec};
#[cfg(feature = "cli")]
use crate::{View, views};

#[cfg(feature = "cli")]
const GROUP: &str = "app-profiles";

#[cfg(feature = "cli")]
const DETAIL: View = View::Detail;

/// Lists configured application profiles.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<AppProfile>;
    const SPEC: Spec = spec!(
        "app_profiles_list",
        "List Prowlarr app profiles",
        Policy::READ,
        cli(
            GROUP,
            "list",
            "List configured application profiles",
            views::APP_PROFILES
        ),
        mcp(
            "prowlarr_list_app_profiles",
            "List every configured application profile"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Vec<AppProfile>> {
        client.applications().profiles().list().await
    }
}

/// Shows one configured application profile.
pub struct Get;

impl Operation for Get {
    type Params = AppProfileId;
    type Output = AppProfile;
    const SPEC: Spec = spec!(
        "app_profiles_get",
        "Get Prowlarr app profile",
        Policy::READ,
        cli(
            GROUP,
            "get",
            "Show one configured application profile by id",
            DETAIL
        ),
        mcp(
            "prowlarr_get_app_profile",
            "Get one configured application profile by positive persisted id"
        ),
    );

    async fn call(client: &ProwlarrClient, id: AppProfileId) -> prowlarr_core::Result<AppProfile> {
        client.applications().profiles().get(id).await
    }
}

/// Creates an application profile from a complete document.
pub struct Create;

impl Operation for Create {
    type Params = AppProfile;
    type Output = AppProfile;
    const SPEC: Spec = spec!(
        "app_profiles_create",
        "Create Prowlarr app profile",
        Policy::CLOSED_CREATE,
        cli(
            GROUP,
            "create",
            "Create an application profile from a complete JSON document",
            DETAIL
        ),
        mcp(
            "prowlarr_create_app_profile",
            "Create an application profile from one complete typed body"
        ),
    );

    async fn call(client: &ProwlarrClient, body: AppProfile) -> prowlarr_core::Result<AppProfile> {
        client.applications().profiles().create(&body, ()).await
    }
}

/// Replaces one persisted application profile with a complete document.
pub struct Update;

impl Operation for Update {
    type Params = (AppProfileId, AppProfile);
    type Output = AppProfile;
    const SPEC: Spec = spec!(
        "app_profiles_update",
        "Update Prowlarr app profile",
        Policy::CLOSED_UPDATE,
        cli(
            GROUP,
            "update",
            "Replace an application profile with a complete JSON document",
            DETAIL
        ),
        mcp(
            "prowlarr_update_app_profile",
            "Replace the application profile that has the positive `id` with one complete typed `body`, which has the same `id` or none"
        ),
    );

    async fn call(
        client: &ProwlarrClient,
        (id, body): (AppProfileId, AppProfile),
    ) -> prowlarr_core::Result<AppProfile> {
        client.applications().profiles().update(id, &body, ()).await
    }
}

/// Permanently deletes one application profile.
pub struct Delete;

impl Operation for Delete {
    type Params = AppProfileId;
    type Output = Receipt;
    const SPEC: Spec = spec!(
        "app_profiles_delete",
        "Delete Prowlarr app profile",
        Policy::DELETE,
        cli(
            GROUP,
            "delete",
            "Permanently delete one application profile",
            views::RECEIPT
        ),
        mcp(
            "prowlarr_delete_app_profile",
            "Permanently delete one application profile by positive persisted id"
        ),
    );

    async fn call(client: &ProwlarrClient, id: AppProfileId) -> prowlarr_core::Result<Receipt> {
        client.applications().profiles().delete(id).await?;
        Ok(Receipt::new(
            Self::SPEC.id,
            "appProfile",
            vec![i64::from(id.get())],
        ))
    }
}

/// Shows the application-profile schema template.
pub struct Schema;

impl Operation for Schema {
    type Params = ();
    type Output = AppProfile;
    const SPEC: Spec = spec!(
        "app_profiles_schema",
        "Get Prowlarr app profile schema",
        Policy::READ,
        cli(
            GROUP,
            "schema",
            "Show the application-profile schema template",
            DETAIL
        ),
        mcp(
            "prowlarr_get_app_profile_schema",
            "Get the application-profile schema template"
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<AppProfile> {
        client.applications().profiles().schemas().await
    }
}

cli_without_args!(List, Schema);
mcp_without_args!(list: List => AppProfile);
mcp_without_args!(plain: Schema);
mcp_by_id!(Get => AppProfileId, Delete => AppProfileId);

#[cfg(feature = "cli")]
mod cli_args {
    use prowlarr_core::models::{AppProfile, AppProfileId};

    use crate::Failure;
    use crate::cli::{CliOperation, SourceArgs, read_json};

    #[derive(Debug, clap::Args)]
    pub struct IdArgs {
        /// Positive persisted application-profile identifier.
        pub id: AppProfileId,
    }

    #[derive(Debug, clap::Args)]
    pub struct UpdateArgs {
        /// Positive persisted application-profile identifier; the document has the same id or none.
        pub id: AppProfileId,
        /// JSON source path, or `-` for stdin.
        pub source: String,
    }

    impl CliOperation for super::Get {
        type Args = IdArgs;
        fn params(args: &IdArgs, _stdin: &mut dyn std::io::Read) -> Result<AppProfileId, Failure> {
            Ok(args.id)
        }
    }

    impl CliOperation for super::Create {
        type Args = SourceArgs;
        fn params(args: &SourceArgs, stdin: &mut dyn std::io::Read) -> Result<AppProfile, Failure> {
            read_json(&args.source, stdin)
        }
    }

    impl CliOperation for super::Update {
        type Args = UpdateArgs;
        fn params(
            args: &UpdateArgs,
            stdin: &mut dyn std::io::Read,
        ) -> Result<(AppProfileId, AppProfile), Failure> {
            Ok((args.id, read_json(&args.source, stdin)?))
        }
    }

    impl CliOperation for super::Delete {
        type Args = IdArgs;
        fn params(args: &IdArgs, _stdin: &mut dyn std::io::Read) -> Result<AppProfileId, Failure> {
            Ok(args.id)
        }
        fn target(id: &AppProfileId) -> Option<String> {
            Some(id.to_string())
        }
    }
}

#[cfg(feature = "mcp")]
mod mcp_args {
    use prowlarr_core::models::{AppProfile, AppProfileId};

    use crate::Failure;
    use crate::mcp::{BodyParams, IdBodyParams, McpOperation, decode_body};

    impl McpOperation for super::Create {
        type Args = BodyParams;
        type Shape = ();
        type Result = AppProfile;
        fn params(params: BodyParams) -> Result<(AppProfile, ()), Failure> {
            Ok((decode_body(params.body, "body", "AppProfile")?, ()))
        }
        fn result(output: AppProfile, (): ()) -> AppProfile {
            output
        }
    }

    impl McpOperation for super::Update {
        type Args = IdBodyParams<AppProfileId>;
        type Shape = ();
        type Result = AppProfile;
        fn params(
            params: IdBodyParams<AppProfileId>,
        ) -> Result<((AppProfileId, AppProfile), ()), Failure> {
            let body = decode_body(params.body, "body", "AppProfile")?;
            Ok(((params.id, body), ()))
        }
        fn result(output: AppProfile, (): ()) -> AppProfile {
            output
        }
    }
}
