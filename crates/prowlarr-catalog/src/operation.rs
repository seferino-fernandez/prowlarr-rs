//! The trait every curated operation implements.

use std::future::Future;

use prowlarr_core::ProwlarrClient;
use serde::Serialize;

use crate::Spec;

/// One curated operation.
pub trait Operation: Sized + 'static {
    /// The typed input [`Operation::call`] takes.
    type Params: Send;
    /// The shared result.
    type Output: Serialize + Send;
    /// Names, policy and default view.
    const SPEC: Spec;

    /// Runs the operation against Prowlarr.
    ///
    /// # Errors
    ///
    /// Returns the client's error.
    fn call(
        client: &ProwlarrClient,
        params: Self::Params,
    ) -> impl Future<Output = Result<Self::Output, prowlarr_core::Error>> + Send;

    /// What the operation acts on, such as `7` or `8, 6`, for the
    /// confirmation of a destructive operation; `None` when its title says it
    /// all.
    fn target(_params: &Self::Params) -> Option<String> {
        None
    }

    /// What running the operation with `params` does, such as
    /// `delete Prowlarr indexer 7`, for a confirmation prompt.
    fn action(params: &Self::Params) -> String {
        describe_action(Self::SPEC.title, Self::target(params).as_deref())
    }
}

/// Joins an operation's title and target into [`Operation::action`].
pub(crate) fn describe_action(title: &str, target: Option<&str>) -> String {
    let mut chars = title.chars();
    let mut action: String = chars
        .next()
        .map_or_default(|first| first.to_lowercase().chain(chars).collect());
    if let Some(target) = target {
        action.push(' ');
        action.push_str(target);
    }
    action
}

/// Joins ids for [`Operation::target`], and says so when there are none, which
/// would otherwise read as all of them.
pub(crate) fn id_list(ids: impl IntoIterator<Item = impl std::fmt::Display>) -> String {
    let ids: Vec<String> = ids.into_iter().map(|id| id.to_string()).collect();
    if ids.is_empty() {
        "(no ids given)".to_string()
    } else {
        ids.join(", ")
    }
}
