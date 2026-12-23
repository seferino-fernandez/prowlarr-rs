//! Event types recorded in Prowlarr's history.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Classifies an event recorded as a [`History`](crate::models::History) entry.
    ///
    /// The default is [`HistoryEventType::Unknown`].
    pub enum HistoryEventType {
        #[default]
        /// Represents an unclassified event.
        Unknown => "unknown",
        /// Records a release sent to a download client.
        ReleaseGrabbed => "releaseGrabbed",
        /// Records an interactive indexer query.
        IndexerQuery => "indexerQuery",
        /// Records an indexer RSS query.
        IndexerRss => "indexerRss",
        /// Records an indexer authentication request.
        IndexerAuth => "indexerAuth",
        /// Records an indexer information request.
        IndexerInfo => "indexerInfo",
    }
}

impl HistoryEventType {
    /// Returns the numeric value accepted by the paged history endpoint.
    ///
    /// Returns `None` for [`HistoryEventType::Other`], whose numeric value is
    /// not known to this client.
    #[must_use]
    pub const fn code(&self) -> Option<i32> {
        match self {
            Self::Unknown => Some(0),
            Self::ReleaseGrabbed => Some(1),
            Self::IndexerQuery => Some(2),
            Self::IndexerRss => Some(3),
            Self::IndexerAuth => Some(4),
            Self::IndexerInfo => Some(5),
            Self::Other(_) => None,
        }
    }
}

super::wire_enum::wire_enum! {
    request
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    /// Selects history records by event type in a request.
    ///
    /// Unlike the tolerant response-side [`HistoryEventType`], this set is
    /// closed: an unknown spelling fails to parse or deserialize, so it never
    /// reaches a request.
    pub enum HistoryEventFilter {
        /// Selects unclassified events.
        Unknown => "unknown",
        /// Selects releases sent to a download client.
        ReleaseGrabbed => "releaseGrabbed",
        /// Selects interactive indexer queries.
        IndexerQuery => "indexerQuery",
        /// Selects indexer RSS queries.
        IndexerRss => "indexerRss",
        /// Selects indexer authentication requests.
        IndexerAuth => "indexerAuth",
        /// Selects indexer information requests.
        IndexerInfo => "indexerInfo",
    }
}

impl HistoryEventFilter {
    /// Returns the numeric value accepted by the paged history endpoint.
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::Unknown => 0,
            Self::ReleaseGrabbed => 1,
            Self::IndexerQuery => 2,
            Self::IndexerRss => 3,
            Self::IndexerAuth => 4,
            Self::IndexerInfo => 5,
        }
    }
}

impl From<HistoryEventFilter> for HistoryEventType {
    fn from(filter: HistoryEventFilter) -> Self {
        match filter {
            HistoryEventFilter::Unknown => Self::Unknown,
            HistoryEventFilter::ReleaseGrabbed => Self::ReleaseGrabbed,
            HistoryEventFilter::IndexerQuery => Self::IndexerQuery,
            HistoryEventFilter::IndexerRss => Self::IndexerRss,
            HistoryEventFilter::IndexerAuth => Self::IndexerAuth,
            HistoryEventFilter::IndexerInfo => Self::IndexerInfo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HistoryEventFilter, HistoryEventType};

    #[test]
    fn filters_match_the_response_spelling_and_code() {
        for filter in [
            HistoryEventFilter::Unknown,
            HistoryEventFilter::ReleaseGrabbed,
            HistoryEventFilter::IndexerQuery,
            HistoryEventFilter::IndexerRss,
            HistoryEventFilter::IndexerAuth,
            HistoryEventFilter::IndexerInfo,
        ] {
            let event_type = HistoryEventType::from(filter);
            assert_eq!(filter.as_str(), event_type.as_str());
            assert_eq!(Some(filter.code()), event_type.code());
            assert_eq!(
                filter.as_str().parse::<HistoryEventFilter>().ok(),
                Some(filter)
            );
        }
    }

    #[test]
    fn unknown_spellings_are_rejected() {
        "indexerRedirect"
            .parse::<HistoryEventFilter>()
            .expect_err("is rejected");
        serde_json::from_value::<HistoryEventFilter>(serde_json::json!("grabbed"))
            .expect_err("is rejected");
        serde_json::from_value::<HistoryEventFilter>(serde_json::json!(1))
            .expect_err("is rejected");
    }

    #[cfg(feature = "schema")]
    #[test]
    fn schema_is_an_inline_closed_enum() {
        let schema =
            schemars::SchemaGenerator::default().into_root_schema_for::<HistoryEventFilter>();
        let schema = serde_json::to_value(schema).expect("schema serializes");
        assert_eq!(schema["type"], "string");
        assert_eq!(
            schema["enum"],
            serde_json::json!([
                "unknown",
                "releaseGrabbed",
                "indexerQuery",
                "indexerRss",
                "indexerAuth",
                "indexerInfo"
            ])
        );
        assert!(<HistoryEventFilter as schemars::JsonSchema>::inline_schema());
    }
}
