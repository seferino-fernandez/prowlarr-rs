//! The declaration of a compact view over a model.

/// Declares a summary struct holding a subset of a model's optional fields,
/// serialized under the model's own keys and omitted when absent, and the
/// conversion that moves those fields out of the model.
macro_rules! summary {
    (
        $(#[$doc:meta])*
        $name:ident from $model:ty {
            $($(#[$field_doc:meta])* $field:ident: $ty:ty),+ $(,)?
        }
    ) => {
        $(#[$doc])*
        #[derive(Debug, serde::Serialize, schemars::JsonSchema)]
        #[serde(rename_all = "camelCase")]
        pub struct $name {
            $(
                $(#[$field_doc])*
                #[serde(skip_serializing_if = "Option::is_none")]
                pub $field: Option<$ty>,
            )+
        }

        impl From<$model> for $name {
            fn from(record: $model) -> Self {
                Self {
                    $($field: record.$field,)+
                }
            }
        }
    };
}

pub(crate) use summary;
