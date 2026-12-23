//! Bounded paging, limit, and offset values for request query parameters.
//!
//! Each type holds an `i32` between its minimum and a `MAX` const parameter.
//! `MAX` defaults to `i32::MAX`, the largest value Prowlarr's `int` query
//! parameters accept. Adapters that need a tighter bound name it as `MAX`,
//! for example `PageSize<100>`. The bound is then checked during parsing and
//! advertised in the JSON schema. [`ProwlarrClient`](crate::ProwlarrClient)
//! queries accept any `MAX` and store the uncapped value.
//!
//! Every type parses from strings ([`FromStr`](std::str::FromStr), which clap
//! uses for arguments) and deserializes from JSON integers. Both reject an
//! out-of-range value with [`Error::InvalidInput`], naming the field and the
//! bounds.
//!
//! # Examples
//!
//! ```
//! use prowlarr_core::models::PageSize;
//!
//! # fn main() -> prowlarr_core::Result<()> {
//! let size = PageSize::<100>::new(100)?;
//! assert_eq!(size.get(), 100);
//! assert!(PageSize::<100>::new(101).is_err());
//! assert!("0".parse::<PageSize<100>>().is_err());
//!
//! // Queries store the uncapped type.
//! let uncapped: PageSize = size.uncapped();
//! assert_eq!(uncapped.get(), 100);
//! # Ok(())
//! # }
//! ```

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::Error;

macro_rules! define_bounded {
    ($name:ident, $field:literal, $min:literal, $docs:literal) => {
        #[doc = $docs]
        ///
        /// See the [module documentation](self) for how `MAX` is used.
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name<const MAX: i32 = { i32::MAX }>(i32);

        impl<const MAX: i32> $name<MAX> {
            /// Smallest accepted value.
            pub const MIN: i32 = $min;

            /// Creates a value from `MIN` through `MAX`.
            ///
            /// # Errors
            ///
            /// Returns [`Error::InvalidInput`] when `value` is outside the
            /// bounds.
            pub fn new(value: i32) -> crate::Result<Self> {
                Self::from_i64(i64::from(value))
            }

            /// Creates a value checked at compile time, for constants and
            /// defaults.
            ///
            /// # Panics
            ///
            /// Never at run time: a `VALUE` outside the bounds fails to
            /// compile.
            #[must_use]
            pub const fn new_const<const VALUE: i32>() -> Self {
                const {
                    assert!(
                        VALUE >= $min && VALUE <= MAX,
                        concat!(stringify!($name), " constant is out of range")
                    );
                }
                Self(VALUE)
            }

            /// Returns the value.
            #[must_use]
            pub const fn get(self) -> i32 {
                self.0
            }

            /// Drops the tighter `MAX`, keeping the value.
            #[must_use]
            pub const fn uncapped(self) -> $name {
                $name(self.0)
            }

            fn from_i64(value: i64) -> crate::Result<Self> {
                i32::try_from(value)
                    .ok()
                    .filter(|value| ($min..=MAX).contains(value))
                    .map(Self)
                    .ok_or_else(Self::out_of_range)
            }

            fn out_of_range() -> Error {
                Error::InvalidInput {
                    field: $field,
                    message: format!("must be an integer from {} through {MAX}", $min),
                }
            }
        }

        impl<const MAX: i32> fmt::Display for $name<MAX> {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(formatter)
            }
        }

        impl<const MAX: i32> std::str::FromStr for $name<MAX> {
            type Err = Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                value
                    .parse::<i64>()
                    .ok()
                    .map_or_else(|| Err(Self::out_of_range()), Self::from_i64)
            }
        }

        impl<'de, const MAX: i32> Deserialize<'de> for $name<MAX> {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = i64::deserialize(deserializer)?;
                Self::from_i64(value).map_err(serde::de::Error::custom)
            }
        }

        #[cfg(feature = "schema")]
        impl<const MAX: i32> schemars::JsonSchema for $name<MAX> {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(stringify!($name))
            }

            fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({
                    "type": "integer",
                    "format": "int32",
                    "minimum": $min,
                    "maximum": MAX,
                })
            }
        }
    };
}

define_bounded!(Page, "page", 1, "One-based page number of a paged read.");
define_bounded!(
    PageSize,
    "page_size",
    1,
    "Positive number of records per page of a paged read."
);
define_bounded!(
    SearchLimit,
    "limit",
    0,
    "Nonnegative result limit a search passes to Prowlarr; more releases can come back."
);
define_bounded!(
    Offset,
    "offset",
    0,
    "Nonnegative result offset a search passes to Prowlarr."
);
define_bounded!(
    HistoryLimit,
    "limit",
    1,
    "Positive maximum number of history records to read."
);
define_bounded!(
    TriageHistoryLimit,
    "history_limit",
    1,
    "Positive maximum number of history records an indexer triage reads per non-healthy indexer."
);

impl<const MAX: i32> From<TriageHistoryLimit<MAX>> for HistoryLimit {
    /// Every triage history limit is a valid uncapped history limit: both
    /// start at 1.
    fn from(value: TriageHistoryLimit<MAX>) -> Self {
        Self(value.0)
    }
}

impl From<u8> for SearchLimit {
    /// Every `u8` is a valid uncapped search limit.
    fn from(value: u8) -> Self {
        Self(i32::from(value))
    }
}

impl From<u8> for Offset {
    /// Every `u8` is a valid offset.
    fn from(value: u8) -> Self {
        Self(i32::from(value))
    }
}

#[cfg(test)]
mod tests {
    use super::{HistoryLimit, Offset, Page, PageSize, SearchLimit, TriageHistoryLimit};
    use crate::Error;
    use serde::de::DeserializeOwned;
    use std::fmt::Debug;
    use std::str::FromStr;

    /// Asserts the edges of one bounded type through serde and string
    /// parsing: `min` and `max` are accepted, `min - 1` and `max + 1` are
    /// rejected with an error naming `field` and both bounds.
    fn assert_edges<T>(field: &str, min: i64, max: i64)
    where
        T: DeserializeOwned + FromStr<Err = Error> + Debug + ToString,
    {
        let message =
            format!("invalid input for {field}: must be an integer from {min} through {max}");
        for accepted in [min, max] {
            let from_json = serde_json::from_value::<T>(serde_json::json!(accepted))
                .unwrap_or_else(|error| panic!("{field} {accepted}: {error}"));
            assert_eq!(from_json.to_string(), accepted.to_string());
            let from_text = accepted
                .to_string()
                .parse::<T>()
                .unwrap_or_else(|error| panic!("{field} {accepted}: {error}"));
            assert_eq!(from_text.to_string(), accepted.to_string());
        }
        let below = min.checked_sub(1).expect("min - 1 fits in i64");
        let above = max.checked_add(1).expect("max + 1 fits in i64");
        for rejected in [below, above] {
            let json_error = serde_json::from_value::<T>(serde_json::json!(rejected))
                .expect_err("out-of-range JSON is rejected");
            assert_eq!(json_error.to_string(), message, "{field} {rejected}");
            let text_error = rejected
                .to_string()
                .parse::<T>()
                .expect_err("out-of-range text is rejected");
            assert_eq!(text_error.to_string(), message, "{field} {rejected}");
        }
    }

    const CAP: i32 = 100;
    const UNCAPPED: i64 = i32::MAX as i64;

    #[test]
    fn uncapped_types_accept_their_minimum_through_i32_max() {
        assert_edges::<Page>("page", 1, UNCAPPED);
        assert_edges::<PageSize>("page_size", 1, UNCAPPED);
        assert_edges::<SearchLimit>("limit", 0, UNCAPPED);
        assert_edges::<Offset>("offset", 0, UNCAPPED);
        assert_edges::<HistoryLimit>("limit", 1, UNCAPPED);
        assert_edges::<TriageHistoryLimit>("history_limit", 1, UNCAPPED);
    }

    #[test]
    fn capped_types_accept_their_minimum_through_the_cap() {
        assert_edges::<Page<CAP>>("page", 1, 100);
        assert_edges::<PageSize<CAP>>("page_size", 1, 100);
        assert_edges::<SearchLimit<CAP>>("limit", 0, 100);
        assert_edges::<Offset<CAP>>("offset", 0, 100);
        assert_edges::<HistoryLimit<CAP>>("limit", 1, 100);
        assert_edges::<TriageHistoryLimit<50>>("history_limit", 1, 50);
    }

    #[test]
    fn non_integers_are_rejected_with_the_bounds() {
        let error = "ten"
            .parse::<PageSize<CAP>>()
            .expect_err("text is rejected");
        assert_eq!(
            error.to_string(),
            "invalid input for page_size: must be an integer from 1 through 100"
        );
        serde_json::from_value::<PageSize<CAP>>(serde_json::json!(1.5)).expect_err("is rejected");
        serde_json::from_value::<PageSize<CAP>>(serde_json::json!("10")).expect_err("is rejected");
    }

    #[test]
    fn constructors_serialize_and_widen_the_value() {
        let size = PageSize::<CAP>::new(25).expect("in range");
        assert_eq!(size, PageSize::<CAP>::new_const::<25>());
        assert_eq!(serde_json::to_value(size).expect("serializes"), 25);
        assert_eq!(size.uncapped(), PageSize::new(25).expect("in range"));
        assert_eq!(PageSize::<CAP>::MIN, 1);
        assert_eq!(SearchLimit::<CAP>::MIN, 0);
        assert_eq!(SearchLimit::from(255_u8).get(), 255);
        assert_eq!(Offset::from(0_u8).get(), 0);
        let triage = TriageHistoryLimit::<50>::new_const::<50>();
        assert_eq!(
            HistoryLimit::from(triage),
            HistoryLimit::new(50).expect("in range")
        );
    }

    #[cfg(feature = "clap")]
    #[test]
    fn clap_arguments_accept_the_edges_and_reject_one_past_them() {
        let command = clap::Command::new("test")
            .arg(
                clap::Arg::new("page-size")
                    .long("page-size")
                    .value_parser(clap::value_parser!(PageSize<CAP>)),
            )
            .arg(
                clap::Arg::new("limit")
                    .long("limit")
                    .value_parser(clap::value_parser!(SearchLimit<CAP>)),
            );
        for (flag, value, expected) in [
            ("--page-size", "1", Some(1)),
            ("--page-size", "100", Some(100)),
            ("--page-size", "0", None),
            ("--page-size", "101", None),
            ("--limit", "0", Some(0)),
            ("--limit", "100", Some(100)),
            ("--limit", "-1", None),
            ("--limit", "101", None),
        ] {
            let matches = command.clone().try_get_matches_from(["test", flag, value]);
            let parsed = matches.ok().map(|matches| {
                let id = flag.trim_start_matches("--");
                if id == "limit" {
                    matches
                        .get_one::<SearchLimit<CAP>>(id)
                        .map(|limit| limit.get())
                } else {
                    matches.get_one::<PageSize<CAP>>(id).map(|size| size.get())
                }
            });
            assert_eq!(parsed.flatten(), expected, "{flag} {value}");
        }

        let error = command
            .try_get_matches_from(["test", "--page-size", "101"])
            .expect_err("out of range");
        let rendered = error.to_string();
        assert!(
            rendered.contains("invalid value '101' for '--page-size <page-size>'")
                && rendered.contains("page_size: must be an integer from 1 through 100"),
            "{rendered}"
        );
    }

    #[cfg(feature = "schema")]
    #[test]
    fn schemas_are_inline_integers_with_both_bounds() {
        let page_size = serde_json::to_value(
            schemars::SchemaGenerator::default().into_root_schema_for::<PageSize<CAP>>(),
        )
        .expect("schema serializes");
        assert_eq!(page_size["type"], "integer");
        assert_eq!(page_size["minimum"], 1);
        assert_eq!(page_size["maximum"], 100);

        let offset = serde_json::to_value(
            schemars::SchemaGenerator::default().into_root_schema_for::<Offset>(),
        )
        .expect("schema serializes");
        assert_eq!(offset["minimum"], 0);
        assert_eq!(offset["maximum"], i32::MAX);
        assert!(<SearchLimit<CAP> as schemars::JsonSchema>::inline_schema());
    }
}
