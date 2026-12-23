//! Closed request-side search types.

super::wire_enum::wire_enum! {
    request
    /// Search operation sent in the `type` query parameter.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum SearchType {
        /// General search.
        Search => "search",
        /// Television search.
        TvSearch => "tvsearch",
        /// Movie search.
        Movie => "movie",
        /// Music search.
        Music => "music",
        /// Book search.
        Book => "book",
    }
}

#[cfg(test)]
mod tests {
    use super::SearchType;

    #[test]
    fn unknown_search_types_are_rejected() {
        assert_eq!(
            "tvsearch".parse::<SearchType>().ok(),
            Some(SearchType::TvSearch)
        );
        "unknown".parse::<SearchType>().expect_err("is rejected");
        serde_json::from_value::<SearchType>(serde_json::json!("unknown"))
            .expect_err("is rejected");
    }

    #[cfg(feature = "schema")]
    #[test]
    fn schema_is_an_inline_closed_enum() {
        let schema = schemars::SchemaGenerator::default().into_root_schema_for::<SearchType>();
        let schema = serde_json::to_value(schema).expect("schema serializes");
        assert_eq!(schema["type"], "string");
        assert_eq!(
            schema["enum"],
            serde_json::json!(["search", "tvsearch", "movie", "music", "book"])
        );
    }
}
