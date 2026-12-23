//! The result of a write that has no resource to return.

use serde::ser::{Serialize, SerializeMap, Serializer};

/// What a write without a resource to return did: the operation, the ids it
/// targeted and whether Prowlarr only queued the work.
///
/// Serializes as `{"operation": "...", "<noun>Ids": [...], "count": n,
/// "queued": bool}`, for example
/// `{"operation":"indexers_delete","indexerIds":[7],"count":1,"queued":false}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    operation: &'static str,
    noun: &'static str,
    ids: Vec<i64>,
    queued: bool,
}

impl Receipt {
    /// Creates a receipt for a completed `operation` on `noun` resources with `ids`.
    ///
    /// `operation` is the operation id, such as `indexers_delete`, and `noun`
    /// the camelCase resource noun that prefixes the ids key, such as
    /// `indexer` for `indexerIds`.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_catalog::Receipt;
    ///
    /// let receipt = Receipt::new("indexers_delete", "indexer", vec![7]);
    /// let value = serde_json::to_value(&receipt)?;
    /// assert_eq!(value["operation"], "indexers_delete");
    /// assert_eq!(value["indexerIds"], serde_json::json!([7]));
    /// assert_eq!(value["count"], 1);
    /// assert_eq!(value["queued"], false);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub const fn new(operation: &'static str, noun: &'static str, ids: Vec<i64>) -> Self {
        Self {
            operation,
            noun,
            ids,
            queued: false,
        }
    }

    /// Creates a receipt for an `operation` Prowlarr accepted and queued.
    #[must_use]
    pub const fn queued(operation: &'static str, noun: &'static str, ids: Vec<i64>) -> Self {
        Self {
            operation,
            noun,
            ids,
            queued: true,
        }
    }
}

impl Serialize for Receipt {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(4))?;
        map.serialize_entry("operation", self.operation)?;
        map.serialize_entry(&format!("{}Ids", self.noun), &self.ids)?;
        map.serialize_entry("count", &self.ids.len())?;
        map.serialize_entry("queued", &self.queued)?;
        map.end()
    }
}

/// An object with `operation`, `count`, `queued` and one `<noun>Ids` array,
/// whose name depends on the operation.
#[cfg(feature = "mcp")]
impl schemars::JsonSchema for Receipt {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Receipt".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "object",
            "properties": {
                "operation": { "type": "string" },
                "count": { "type": "integer", "minimum": 0 },
                "queued": { "type": "boolean" },
            },
            "patternProperties": {
                "^[a-z][A-Za-z]*Ids$": {
                    "type": "array",
                    "items": { "type": "integer", "format": "int64" },
                },
            },
            "required": ["operation", "count", "queued"],
            "minProperties": 4,
            "maxProperties": 4,
        })
    }
}

#[cfg(test)]
mod tests {
    use prowlarr_core::redact::Redacted;
    use serde_json::json;

    use super::Receipt;

    fn json(receipt: &Receipt) -> serde_json::Value {
        Redacted::new(receipt)
            .expect("a receipt redacts")
            .into_value()
    }

    #[test]
    fn a_delete_lists_the_deleted_id_under_its_noun() {
        assert_eq!(
            json(&Receipt::new("indexers_delete", "indexer", vec![7])),
            json!({"operation": "indexers_delete", "indexerIds": [7], "count": 1, "queued": false})
        );
    }

    #[test]
    fn a_bulk_delete_counts_every_id() {
        assert_eq!(
            json(&Receipt::new(
                "download_clients_bulk_delete",
                "downloadClient",
                vec![3, 4, 5]
            )),
            json!({
                "operation": "download_clients_bulk_delete",
                "downloadClientIds": [3, 4, 5],
                "count": 3,
                "queued": false,
            })
        );
    }

    #[test]
    fn a_restart_targets_no_ids() {
        assert_eq!(
            json(&Receipt::new("system_restart", "system", Vec::new())),
            json!({"operation": "system_restart", "systemIds": [], "count": 0, "queued": false})
        );
    }

    #[test]
    fn a_queued_command_says_it_is_queued() {
        assert_eq!(
            json(&Receipt::queued("commands_run", "command", vec![42])),
            json!({"operation": "commands_run", "commandIds": [42], "count": 1, "queued": true})
        );
    }

    #[test]
    fn the_keys_keep_contract_order() {
        let text = serde_json::to_string(&Receipt::new("tags_delete", "tag", vec![1]))
            .expect("a receipt serializes");
        assert_eq!(
            text,
            r#"{"operation":"tags_delete","tagIds":[1],"count":1,"queued":false}"#
        );
    }
}
