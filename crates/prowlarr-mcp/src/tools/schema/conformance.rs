//! Checks a tool result against the output schema the tool advertises, as MCP
//! clients do before they hand a result to the agent.

use serde_json::Value;

/// Keywords that say nothing about a value's shape.
const ANNOTATIONS: &[&str] = &[
    "$schema",
    "$defs",
    "title",
    "description",
    "default",
    "format",
];

/// The first place `value` breaks `schema`, or `None` when it conforms.
///
/// Covers the keywords our output schemas use and panics on any other, so a
/// new keyword is never skipped silently.
pub(crate) fn violation(schema: &Value, value: &Value) -> Option<String> {
    check(schema, value, schema, "$")
}

fn check(schema: &Value, value: &Value, root: &Value, at: &str) -> Option<String> {
    if *schema == Value::Bool(true) {
        return None;
    }
    let Some(map) = schema.as_object() else {
        return Some(format!("{at}: nothing is allowed here, got {value}"));
    };
    map.iter().find_map(|(keyword, rule)| {
        let holds = match keyword.as_str() {
            "$ref" => {
                let pointer = rule.as_str().and_then(|target| target.strip_prefix('#'));
                let target = pointer
                    .and_then(|pointer| root.pointer(pointer))
                    .unwrap_or_else(|| panic!("{at}: unknown reference {rule}"));
                return check(target, value, root, at);
            }
            "anyOf" | "oneOf" => list(rule)
                .iter()
                .any(|option| check(option, value, root, at).is_none()),
            "type" => rule.as_array().map_or_else(
                || is_type(rule, value),
                |names| names.iter().any(|name| is_type(name, value)),
            ),
            "enum" => list(rule).contains(value),
            "const" => rule == value,
            "minimum" => value
                .as_f64()
                .is_none_or(|number| rule.as_f64() <= Some(number)),
            "maximum" => value
                .as_f64()
                .is_none_or(|number| rule.as_f64() >= Some(number)),
            "required" => value.as_object().is_none_or(|object| {
                list(rule)
                    .iter()
                    .all(|key| key.as_str().is_some_and(|key| object.contains_key(key)))
            }),
            "properties" => {
                return value.as_object()?.iter().find_map(|(key, value)| {
                    check(rule.get(key)?, value, root, &format!("{at}.{key}"))
                });
            }
            "patternProperties" => {
                return value.as_object()?.iter().find_map(|(key, value)| {
                    let rule = matching(Some(rule), key)?;
                    check(rule, value, root, &format!("{at}.{key}"))
                });
            }
            "additionalProperties" => {
                let named = map.get("properties").and_then(Value::as_object);
                return value
                    .as_object()?
                    .iter()
                    .filter(|(key, _)| !named.is_some_and(|named| named.contains_key(*key)))
                    .filter(|(key, _)| matching(map.get("patternProperties"), key).is_none())
                    .find_map(|(key, value)| check(rule, value, root, &format!("{at}.{key}")));
            }
            "minProperties" => value
                .as_object()
                .is_none_or(|object| rule.as_u64() <= u64::try_from(object.len()).ok()),
            "maxProperties" => value
                .as_object()
                .is_none_or(|object| rule.as_u64() >= u64::try_from(object.len()).ok()),
            "items" => {
                return value
                    .as_array()?
                    .iter()
                    .enumerate()
                    .find_map(|(index, item)| check(rule, item, root, &format!("{at}[{index}]")));
            }
            annotation if ANNOTATIONS.contains(&annotation) => true,
            unknown => panic!("{at}: teach this checker the keyword {unknown}"),
        };
        (!holds).then(|| format!("{at}: {value} breaks {keyword} {rule}"))
    })
}

/// The rule of `patterns` that applies to `key`. The only pattern in use is a
/// receipt's `<noun>Ids`.
fn matching<'a>(patterns: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    patterns?.as_object()?.iter().find_map(|(pattern, rule)| {
        assert_eq!(
            pattern, "^[a-z][A-Za-z]*Ids$",
            "teach this checker the pattern"
        );
        let noun = key.strip_suffix("Ids")?;
        let matches = noun.starts_with(|c: char| c.is_ascii_lowercase())
            && noun.chars().all(|c| c.is_ascii_alphabetic());
        matches.then_some(rule)
    })
}

fn list(rule: &Value) -> &[Value] {
    rule.as_array().map_or(&[], Vec::as_slice)
}

fn is_type(name: &Value, value: &Value) -> bool {
    match name.as_str() {
        Some("null") => value.is_null(),
        Some("boolean") => value.is_boolean(),
        Some("object") => value.is_object(),
        Some("array") => value.is_array(),
        Some("string") => value.is_string(),
        Some("number") => value.is_number(),
        Some("integer") => value.is_i64() || value.is_u64(),
        _ => panic!("unknown type {name}"),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::violation;

    #[test]
    fn names_the_place_that_breaks_the_schema() {
        let schema = json!({
            "type": "object",
            "properties": {"items": {"type": "array", "items": {"$ref": "#/$defs/Item"}}},
            "required": ["items"],
            "additionalProperties": false,
            "$defs": {"Item": {"anyOf": [{"type": "null"}, {"type": "integer"}]}}
        });
        assert_eq!(violation(&schema, &json!({"items": [1, null]})), None);
        for (value, place) in [
            (json!({"items": [1, "two"]}), "$.items[1]"),
            (json!({"items": [], "extra": 1}), "$.extra"),
            (json!({}), "$"),
            (json!([]), "$"),
        ] {
            let found = violation(&schema, &value).expect("a violation");
            assert!(found.starts_with(&format!("{place}: ")), "{found}");
        }
    }
}
