//! The result of a delete, which Prowlarr answers without a resource.

use serde::ser::{Serialize, SerializeMap, Serializer};

/// What a delete asked for: the operation and the ids it targeted.
///
/// Prowlarr answers a delete without a resource, so there is nothing of its own
/// to return. It also accepts the id of a provider that does not exist, so a
/// listed id did not necessarily exist.
///
/// Serializes as `{"operation": "...", "<noun>Ids": [...], "count": n,
/// "queued": false}`, for example
/// `{"operation":"indexers_delete","indexerIds":[7],"count":1,"queued":false}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    operation: &'static str,
    noun: &'static str,
    ids: Vec<i64>,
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
        }
    }
}

impl Serialize for Receipt {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(4))?;
        map.serialize_entry("operation", self.operation)?;
        map.serialize_entry(&format!("{}Ids", self.noun), &self.ids)?;
        map.serialize_entry("count", &self.ids.len())?;
        // Prowlarr deletes at once.
        map.serialize_entry("queued", &false)?;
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
    use serde_json::json;

    use super::Receipt;

    fn json(receipt: &Receipt) -> serde_json::Value {
        serde_json::to_value(receipt).expect("a receipt serializes")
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
    fn the_keys_keep_contract_order() {
        let text = serde_json::to_string(&Receipt::new("tags_delete", "tag", vec![1]))
            .expect("a receipt serializes");
        assert_eq!(
            text,
            r#"{"operation":"tags_delete","tagIds":[1],"count":1,"queued":false}"#
        );
    }
}
