//! The provider families and their vocabulary.

use prowlarr_core::models::{Application, DownloadClient, Indexer, IndexerProxy, Notification};

use super::{BulkFamily, Family, FamilyOperationText, OperationText};
#[cfg(feature = "cli")]
use crate::{View, views};

impl Family for Indexer {
    const GROUP: &'static str = "indexers";
    const SINGULAR: &'static str = "indexer";
    const PLURAL: &'static str = "indexers";
    const ARTICLE: &'static str = "an";
    const ADJECTIVE: &'static str = "indexer";
    const RECEIPT_NOUN: &'static str = "indexer";
    #[cfg(feature = "cli")]
    const LIST_VIEW: View = views::INDEXERS;
    #[cfg(feature = "cli")]
    const SCHEMA_VIEW: View = views::INDEXERS;
    const MODEL: &'static str = "Indexer";
    const OPERATION_TEXT: FamilyOperationText = FamilyOperationText {
        list: OperationText {
            id: "indexers_list",
            title: "List Prowlarr indexers",
        },
        get: OperationText {
            id: "indexers_get",
            title: "Get Prowlarr indexer",
        },
        create: OperationText {
            id: "indexers_create",
            title: "Create Prowlarr indexer",
        },
        update: OperationText {
            id: "indexers_update",
            title: "Update Prowlarr indexer",
        },
        delete: OperationText {
            id: "indexers_delete",
            title: "Delete Prowlarr indexer",
        },
        schema: OperationText {
            id: "indexers_schema",
            title: "Get Prowlarr indexer schema",
        },
        test: OperationText {
            id: "indexers_test",
            title: "Test Prowlarr indexer",
        },
        test_all: OperationText {
            id: "indexers_test_all",
            title: "Test all Prowlarr indexers",
        },
        action: OperationText {
            id: "indexers_action",
            title: "Run Prowlarr indexer action",
        },
    };
    fn id_value(id: Self::Id) -> i32 {
        id.get()
    }
    fn id(value: i32) -> prowlarr_core::Result<Self::Id> {
        Self::Id::new(value)
    }
}

impl BulkFamily for Indexer {
    fn bulk_ids(bulk: &Self::Bulk) -> Vec<i64> {
        bulk.ids.iter().map(|id| i64::from(id.get())).collect()
    }
    const BULK_UPDATE: OperationText = OperationText {
        id: "indexers_bulk_edit",
        title: "Bulk update Prowlarr indexers",
    };
    const BULK_DELETE: OperationText = OperationText {
        id: "indexers_bulk_delete",
        title: "Bulk delete Prowlarr indexers",
    };
    const BULK_MODEL: &'static str = "IndexerBulk";
}

impl Family for IndexerProxy {
    const GROUP: &'static str = "indexer-proxies";
    const SINGULAR: &'static str = "indexer proxy";
    const PLURAL: &'static str = "indexer proxies";
    const ARTICLE: &'static str = "an";
    const ADJECTIVE: &'static str = "indexer-proxy";
    const RECEIPT_NOUN: &'static str = "indexerProxy";
    #[cfg(feature = "cli")]
    const LIST_VIEW: View = views::INDEXER_PROXIES;
    #[cfg(feature = "cli")]
    const SCHEMA_VIEW: View = views::INDEXER_PROXIES_SCHEMAS;
    const MODEL: &'static str = "IndexerProxy";
    const OPERATION_TEXT: FamilyOperationText = FamilyOperationText {
        list: OperationText {
            id: "indexer_proxies_list",
            title: "List Prowlarr indexer proxies",
        },
        get: OperationText {
            id: "indexer_proxies_get",
            title: "Get Prowlarr indexer proxy",
        },
        create: OperationText {
            id: "indexer_proxies_create",
            title: "Create Prowlarr indexer proxy",
        },
        update: OperationText {
            id: "indexer_proxies_update",
            title: "Update Prowlarr indexer proxy",
        },
        delete: OperationText {
            id: "indexer_proxies_delete",
            title: "Delete Prowlarr indexer proxy",
        },
        schema: OperationText {
            id: "indexer_proxies_schema",
            title: "Get Prowlarr indexer-proxy schema",
        },
        test: OperationText {
            id: "indexer_proxies_test",
            title: "Test Prowlarr indexer proxy",
        },
        test_all: OperationText {
            id: "indexer_proxies_test_all",
            title: "Test all Prowlarr indexer proxies",
        },
        action: OperationText {
            id: "indexer_proxies_action",
            title: "Run Prowlarr indexer-proxy action",
        },
    };
    fn id_value(id: Self::Id) -> i32 {
        id.get()
    }
    fn id(value: i32) -> prowlarr_core::Result<Self::Id> {
        Self::Id::new(value)
    }
}

impl Family for Application {
    const GROUP: &'static str = "applications";
    const SINGULAR: &'static str = "application";
    const PLURAL: &'static str = "applications";
    const ARTICLE: &'static str = "an";
    const ADJECTIVE: &'static str = "application";
    const RECEIPT_NOUN: &'static str = "application";
    #[cfg(feature = "cli")]
    const LIST_VIEW: View = views::APPLICATIONS;
    #[cfg(feature = "cli")]
    const SCHEMA_VIEW: View = views::APPLICATIONS_SCHEMAS;
    const MODEL: &'static str = "Application";
    const OPERATION_TEXT: FamilyOperationText = FamilyOperationText {
        list: OperationText {
            id: "applications_list",
            title: "List Prowlarr applications",
        },
        get: OperationText {
            id: "applications_get",
            title: "Get Prowlarr application",
        },
        create: OperationText {
            id: "applications_create",
            title: "Create Prowlarr application",
        },
        update: OperationText {
            id: "applications_update",
            title: "Update Prowlarr application",
        },
        delete: OperationText {
            id: "applications_delete",
            title: "Delete Prowlarr application",
        },
        schema: OperationText {
            id: "applications_schema",
            title: "Get Prowlarr application schema",
        },
        test: OperationText {
            id: "applications_test",
            title: "Test Prowlarr application",
        },
        test_all: OperationText {
            id: "applications_test_all",
            title: "Test all Prowlarr applications",
        },
        action: OperationText {
            id: "applications_action",
            title: "Run Prowlarr application action",
        },
    };
    fn id_value(id: Self::Id) -> i32 {
        id.get()
    }
    fn id(value: i32) -> prowlarr_core::Result<Self::Id> {
        Self::Id::new(value)
    }
}

impl BulkFamily for Application {
    fn bulk_ids(bulk: &Self::Bulk) -> Vec<i64> {
        bulk.ids.iter().map(|id| i64::from(id.get())).collect()
    }
    const BULK_UPDATE: OperationText = OperationText {
        id: "applications_bulk_edit",
        title: "Bulk update Prowlarr applications",
    };
    const BULK_DELETE: OperationText = OperationText {
        id: "applications_bulk_delete",
        title: "Bulk delete Prowlarr applications",
    };
    const BULK_MODEL: &'static str = "ApplicationBulk";
}

impl Family for DownloadClient {
    const GROUP: &'static str = "download-clients";
    const SINGULAR: &'static str = "download client";
    const PLURAL: &'static str = "download clients";
    const ARTICLE: &'static str = "a";
    const ADJECTIVE: &'static str = "download-client";
    const RECEIPT_NOUN: &'static str = "downloadClient";
    #[cfg(feature = "cli")]
    const LIST_VIEW: View = views::DOWNLOAD_CLIENTS;
    #[cfg(feature = "cli")]
    const SCHEMA_VIEW: View = views::DOWNLOAD_CLIENTS_SCHEMAS;
    const MODEL: &'static str = "DownloadClient";
    const OPERATION_TEXT: FamilyOperationText = FamilyOperationText {
        list: OperationText {
            id: "download_clients_list",
            title: "List Prowlarr download clients",
        },
        get: OperationText {
            id: "download_clients_get",
            title: "Get Prowlarr download client",
        },
        create: OperationText {
            id: "download_clients_create",
            title: "Create Prowlarr download client",
        },
        update: OperationText {
            id: "download_clients_update",
            title: "Update Prowlarr download client",
        },
        delete: OperationText {
            id: "download_clients_delete",
            title: "Delete Prowlarr download client",
        },
        schema: OperationText {
            id: "download_clients_schema",
            title: "Get Prowlarr download client schema",
        },
        test: OperationText {
            id: "download_clients_test",
            title: "Test Prowlarr download client",
        },
        test_all: OperationText {
            id: "download_clients_test_all",
            title: "Test all Prowlarr download clients",
        },
        action: OperationText {
            id: "download_clients_action",
            title: "Run Prowlarr download client action",
        },
    };
    fn id_value(id: Self::Id) -> i32 {
        id.get()
    }
    fn id(value: i32) -> prowlarr_core::Result<Self::Id> {
        Self::Id::new(value)
    }
}

impl BulkFamily for DownloadClient {
    fn bulk_ids(bulk: &Self::Bulk) -> Vec<i64> {
        bulk.ids.iter().map(|id| i64::from(id.get())).collect()
    }
    const BULK_UPDATE: OperationText = OperationText {
        id: "download_clients_bulk_edit",
        title: "Bulk update Prowlarr download clients",
    };
    const BULK_DELETE: OperationText = OperationText {
        id: "download_clients_bulk_delete",
        title: "Bulk delete Prowlarr download clients",
    };
    const BULK_MODEL: &'static str = "DownloadClientBulk";
}

impl Family for Notification {
    const GROUP: &'static str = "notifications";
    const SINGULAR: &'static str = "notification";
    const PLURAL: &'static str = "notifications";
    const ARTICLE: &'static str = "a";
    const ADJECTIVE: &'static str = "notification";
    const RECEIPT_NOUN: &'static str = "notification";
    #[cfg(feature = "cli")]
    const LIST_VIEW: View = views::NOTIFICATIONS;
    #[cfg(feature = "cli")]
    const SCHEMA_VIEW: View = views::NOTIFICATIONS_SCHEMAS;
    const MODEL: &'static str = "Notification";
    const OPERATION_TEXT: FamilyOperationText = FamilyOperationText {
        list: OperationText {
            id: "notifications_list",
            title: "List Prowlarr notifications",
        },
        get: OperationText {
            id: "notifications_get",
            title: "Get Prowlarr notification",
        },
        create: OperationText {
            id: "notifications_create",
            title: "Create Prowlarr notification",
        },
        update: OperationText {
            id: "notifications_update",
            title: "Update Prowlarr notification",
        },
        delete: OperationText {
            id: "notifications_delete",
            title: "Delete Prowlarr notification",
        },
        schema: OperationText {
            id: "notifications_schema",
            title: "Get Prowlarr notification schema",
        },
        test: OperationText {
            id: "notifications_test",
            title: "Test Prowlarr notification",
        },
        test_all: OperationText {
            id: "notifications_test_all",
            title: "Test all Prowlarr notifications",
        },
        action: OperationText {
            id: "notifications_action",
            title: "Run Prowlarr notification action",
        },
    };
    fn id_value(id: Self::Id) -> i32 {
        id.get()
    }
    fn id(value: i32) -> prowlarr_core::Result<Self::Id> {
        Self::Id::new(value)
    }
}
