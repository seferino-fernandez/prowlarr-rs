//! Output schemas that describe what a tool's result serializes to.

use std::sync::Arc;

use rmcp::model::JsonObject;
use schemars::generate::SchemaSettings;
use schemars::transform::transform_subschemas;
use schemars::{JsonSchema, Schema};

/// The draft 2020-12 schema of what serde emits for `T`, structure only.
///
/// rmcp's `schema_for_output` describes what `T` accepts when decoded, which
/// differs from what a tool returns wherever serialization differs, such as
/// optional fields that are omitted rather than sent as `null`.
///
/// Every `description` is dropped: model documentation was about 40% of
/// `tools/list`, and agents read field meaning from the self-describing keys
/// and the tool description, while the schema's job is the shape.
pub(crate) fn output_schema<T: JsonSchema>() -> Arc<JsonObject> {
    let mut schema = SchemaSettings::draft2020_12()
        .for_serialize()
        .into_generator()
        .into_root_schema_for::<T>();
    drop_descriptions(&mut schema);
    let object = schema.ensure_object();
    object.remove("title");
    Arc::new(std::mem::take(object))
}

fn drop_descriptions(schema: &mut Schema) {
    schema.remove("description");
    transform_subschemas(&mut drop_descriptions, schema);
}
