//! The generic operations every provider family shares.

use std::marker::PhantomData;

use prowlarr_core::models::{ProviderTestAllResult, ProviderTestResult};
use prowlarr_core::{ForceSave, ForceTest, ProwlarrClient};

use super::family::{BulkFamily, Family};
#[cfg(feature = "cli")]
use super::family::{
    action_about, bulk_delete_about, bulk_update_about, create_about, delete_about, face,
    get_about, list_about, list_examples, schema_about, test_about, test_all_about, update_about,
};
use super::macros::{family_spec, operation_types};
use crate::operation::id_list;
#[cfg(feature = "cli")]
use crate::{CliFace, Text, View, views};
use crate::{Operation, Policy, Receipt, Spec};

operation_types! {
    /// Lists configured resources.
    List: Family;
    /// Shows one persisted resource.
    Get: Family;
    /// Creates a resource from a complete document.
    Create: Family;
    /// Replaces one persisted resource with a complete document.
    Update: Family;
    /// Permanently deletes one resource.
    Delete: Family;
    /// Lists implementation templates.
    Schema: Family;
    /// Tests a candidate definition without saving it.
    Test: Family;
    /// Tests every saved resource.
    TestAll: Family;
    /// Runs an exact named implementation action.
    Action: Family;
    /// Updates selected resources from a complete bulk document.
    BulkUpdate: BulkFamily;
    /// Permanently deletes selected resources.
    BulkDelete: BulkFamily;
}

/// Bulk update policy: replaces resources without contacting external services.
const CLOSED_BULK_UPDATE: Policy = Policy::CLOSED_UPDATE;

impl<K: Family> Operation for List<K> {
    type Params = ();
    type Output = Vec<K>;
    const SPEC: Spec = family_spec!(
        K::OPERATION_TEXT.list,
        Policy::READ,
        CliFace {
            after_long_help: Some(Text::Computed(list_examples::<K>)),
            ..face(K::GROUP, "list", list_about::<K>, 0, K::LIST_VIEW)
        },
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Vec<K>> {
        client.providers::<K>().list().await
    }
}

impl<K: Family> Operation for Get<K> {
    type Params = K::Id;
    type Output = K;
    const SPEC: Spec = family_spec!(
        K::OPERATION_TEXT.get,
        Policy::READ,
        face(K::GROUP, "get", get_about::<K>, 1, View::Detail),
    );

    async fn call(client: &ProwlarrClient, id: K::Id) -> prowlarr_core::Result<K> {
        client.providers::<K>().get(id).await
    }
}

impl<K: Family> Operation for Create<K> {
    type Params = (K, ForceSave);
    type Output = K;
    const SPEC: Spec = family_spec!(
        K::OPERATION_TEXT.create,
        Policy::EXTERNAL_CREATE,
        face(K::GROUP, "create", create_about::<K>, 2, View::Detail),
    );

    async fn call(
        client: &ProwlarrClient,
        (body, force): (K, ForceSave),
    ) -> prowlarr_core::Result<K> {
        client.providers::<K>().create(&body, force).await
    }
}

impl<K: Family> Operation for Update<K> {
    type Params = (K::Id, K, ForceSave);
    type Output = K;
    const SPEC: Spec = family_spec!(
        K::OPERATION_TEXT.update,
        Policy::EXTERNAL_UPDATE,
        face(K::GROUP, "update", update_about::<K>, 3, View::Detail),
    );

    async fn call(
        client: &ProwlarrClient,
        (id, body, force): (K::Id, K, ForceSave),
    ) -> prowlarr_core::Result<K> {
        client.providers::<K>().update(id, &body, force).await
    }
}

impl<K: Family> Operation for Delete<K> {
    type Params = K::Id;
    type Output = Receipt;
    const SPEC: Spec = family_spec!(
        K::OPERATION_TEXT.delete,
        Policy::DELETE,
        face(K::GROUP, "delete", delete_about::<K>, 4, views::RECEIPT),
    );

    async fn call(client: &ProwlarrClient, id: K::Id) -> prowlarr_core::Result<Receipt> {
        client.providers::<K>().delete(id).await?;
        Ok(Receipt::new(
            Self::SPEC.id,
            K::RECEIPT_NOUN,
            vec![i64::from(K::id_value(id))],
        ))
    }

    fn target(id: &K::Id) -> Option<String> {
        Some(id.to_string())
    }
}

impl<K: Family> Operation for Schema<K> {
    type Params = ();
    type Output = Vec<K>;
    const SPEC: Spec = family_spec!(
        K::OPERATION_TEXT.schema,
        Policy::READ,
        face(K::GROUP, "schema", schema_about::<K>, 5, K::SCHEMA_VIEW),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Vec<K>> {
        client.providers::<K>().schemas().await
    }
}

impl<K: Family> Operation for Test<K> {
    type Params = (K, ForceTest);
    type Output = ProviderTestResult;
    const SPEC: Spec = family_spec!(
        K::OPERATION_TEXT.test,
        Policy::EXTERNAL_ACTION,
        face(K::GROUP, "test", test_about::<K>, 10, View::Detail,),
    );

    async fn call(
        client: &ProwlarrClient,
        (body, force): (K, ForceTest),
    ) -> prowlarr_core::Result<ProviderTestResult> {
        client.providers::<K>().test(&body, force).await
    }
}

impl<K: Family> Operation for TestAll<K> {
    type Params = ();
    type Output = Vec<ProviderTestAllResult<K::Id>>;
    const SPEC: Spec = family_spec!(
        K::OPERATION_TEXT.test_all,
        Policy::EXTERNAL_ACTION,
        face(
            K::GROUP,
            "test-all",
            test_all_about::<K>,
            11,
            views::PROVIDERS_TEST_ALL,
        ),
    );

    async fn call(client: &ProwlarrClient, (): ()) -> prowlarr_core::Result<Self::Output> {
        client.providers::<K>().test_all().await
    }
}

impl<K: Family> Operation for Action<K> {
    type Params = (String, K);
    type Output = serde_json::Value;
    const SPEC: Spec = family_spec!(
        K::OPERATION_TEXT.action,
        Policy::EXTERNAL_ACTION,
        face(K::GROUP, "action", action_about::<K>, 13, View::Detail),
    );

    async fn call(
        client: &ProwlarrClient,
        (name, body): (String, K),
    ) -> prowlarr_core::Result<serde_json::Value> {
        Ok(client
            .providers::<K>()
            .action(&name, &body)
            .await?
            .into_value())
    }
}

impl<K: BulkFamily> Operation for BulkUpdate<K> {
    type Params = K::Bulk;
    type Output = Vec<K>;
    const SPEC: Spec = family_spec!(
        K::BULK_UPDATE,
        CLOSED_BULK_UPDATE,
        face(
            K::GROUP,
            "bulk-edit",
            bulk_update_about::<K>,
            14,
            K::LIST_VIEW,
        ),
    );

    async fn call(client: &ProwlarrClient, body: K::Bulk) -> prowlarr_core::Result<Vec<K>> {
        client.providers::<K>().bulk_update(&body).await
    }
}

impl<K: BulkFamily> Operation for BulkDelete<K> {
    type Params = K::Bulk;
    type Output = Receipt;
    const SPEC: Spec = family_spec!(
        K::BULK_DELETE,
        Policy::DELETE,
        face(
            K::GROUP,
            "bulk-delete",
            bulk_delete_about::<K>,
            15,
            views::RECEIPT,
        ),
    );

    async fn call(client: &ProwlarrClient, body: K::Bulk) -> prowlarr_core::Result<Receipt> {
        client.providers::<K>().bulk_delete(&body).await?;
        Ok(Receipt::new(
            Self::SPEC.id,
            K::RECEIPT_NOUN,
            K::bulk_ids(&body),
        ))
    }

    fn target(bulk: &K::Bulk) -> Option<String> {
        Some(id_list(K::bulk_ids(bulk)))
    }
}
