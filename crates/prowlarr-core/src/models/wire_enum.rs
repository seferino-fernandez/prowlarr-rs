//! Shared wire spelling, parsing, serialization, and optional CLI values.
//!
//! `open` enums keep unrecognized values for tolerant response decoding, and
//! are `#[non_exhaustive]`, because Prowlarr adds values.
//! `closed` enums reject them. `request` enums are closed and also advertise
//! their values as a closed JSON-schema `enum` for request parameters.
//!
//! A variant is written `Variant => "wire"`, optionally followed by
//! `| "alias"` for each other spelling Prowlarr sends or accepts for it.
//! Decoding and parsing accept the wire spelling and every alias; `as_str`,
//! `Display` and `Serialize` always write the wire spelling, and only the wire
//! spelling appears in the `request` schema.

macro_rules! wire_enum {
    (open $(#[$meta:meta])* $vis:vis enum $name:ident {
        $($(#[$variant_meta:meta])* $variant:ident => $wire:literal $(| $alias:literal)*),+ $(,)?
    }) => {
        $crate::models::wire_enum::wire_enum!(@define [$(#[$meta])* #[non_exhaustive]] $vis $name {
            $($(#[$variant_meta])* $variant => $wire $(| $alias)*),+
        } {
            #[serde(untagged)]
            /// Keeps a value this client does not recognize exactly as received.
            Other(String),
        } [Self::Other(value) => value.as_str(),] [Self::Other(_) => None,]);

        impl std::str::FromStr for $name {
            type Err = std::convert::Infallible;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Ok(match value {
                    $($wire $(| $alias)* => Self::$variant,)+
                    other => Self::Other(other.to_owned()),
                })
            }
        }
    };
    (closed $(#[$meta:meta])* $vis:vis enum $name:ident {
        $($(#[$variant_meta:meta])* $variant:ident => $wire:literal $(| $alias:literal)*),+ $(,)?
    }) => {
        $crate::models::wire_enum::wire_enum!(@define [$(#[$meta])*] $vis $name {
            $($(#[$variant_meta])* $variant => $wire $(| $alias)*),+
        } {} [] []);

        impl std::str::FromStr for $name {
            type Err = crate::Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                match value {
                    $($wire $(| $alias)* => Ok(Self::$variant),)+
                    _ => Err(crate::Error::InvalidInput {
                        field: stringify!($name),
                        message: concat!("expected one of: ", $($wire, ", ",)+).trim_end_matches(", ").to_owned(),
                    }),
                }
            }
        }
    };
    (request $(#[$meta:meta])* $vis:vis enum $name:ident {
        $($(#[$variant_meta:meta])* $variant:ident => $wire:literal $(| $alias:literal)*),+ $(,)?
    }) => {
        $crate::models::wire_enum::wire_enum!(closed $(#[$meta])* $vis enum $name {
            $($(#[$variant_meta])* $variant => $wire $(| $alias)*),+
        });

        /// Advertises the closed set of wire spellings inline, so a schema
        /// consumer can reject an unknown value before any request is sent.
        #[cfg(feature = "schema")]
        impl schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(stringify!($name))
            }

            fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({
                    "type": "string",
                    "enum": [$($wire),+],
                })
            }
        }
    };
    (@define [$($meta:tt)*] $vis:vis $name:ident {
        $($(#[$variant_meta:meta])* $variant:ident => $wire:literal $(| $alias:literal)*),+
    } {$($other:tt)*} [$($as_str:tt)*] [$($possible:tt)*]) => {
        $($meta)*
        #[derive(serde::Serialize, serde::Deserialize)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                #[serde(rename = $wire $(, alias = $alias)*)]
                $variant,
            )+
            $($other)*
        }

        impl $name {
            /// Returns the exact Prowlarr wire spelling.
            #[must_use]
            $vis fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $wire,)+
                    $($as_str)*
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        #[cfg(feature = "clap")]
        impl clap::ValueEnum for $name {
            fn value_variants<'a>() -> &'a [Self] {
                &[$(Self::$variant,)+]
            }

            fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
                match self {
                    $(Self::$variant => Some(clap::builder::PossibleValue::new($wire)$(.alias($alias))*),)+
                    $($possible)*
                }
            }
        }
    };
}

pub(super) use wire_enum;

#[cfg(test)]
mod tests {
    use serde_json::json;

    wire_enum! {
        open
        #[derive(Clone, Debug, PartialEq, Eq)]
        enum Protocol {
            Torrent => "torrent" | "Torrent" | "TORRENT",
            Usenet => "usenet",
        }
    }

    wire_enum! {
        closed
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Direction {
            Ascending => "ascending" | "asc",
            Descending => "descending",
        }
    }

    wire_enum! {
        request
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Level {
            Info => "info" | "Info",
            Debug => "debug",
        }
    }

    #[test]
    fn open_enum_decodes_every_alias_and_writes_the_canonical_spelling() {
        for alias in ["torrent", "Torrent", "TORRENT"] {
            let decoded: Protocol = serde_json::from_value(json!(alias)).unwrap();
            assert_eq!(decoded, Protocol::Torrent);
            assert_eq!(alias.parse::<Protocol>().unwrap(), Protocol::Torrent);
            assert_eq!(serde_json::to_value(&decoded).unwrap(), json!("torrent"));
            assert_eq!(decoded.as_str(), "torrent");
            assert_eq!(decoded.to_string(), "torrent");
        }
        let unknown: Protocol = serde_json::from_value(json!("Usenet")).unwrap();
        assert_eq!(unknown, Protocol::Other("Usenet".to_owned()));
    }

    #[test]
    fn closed_enum_accepts_an_alias_and_rejects_an_unknown_value() {
        let decoded: Direction = serde_json::from_value(json!("asc")).unwrap();
        assert_eq!(decoded, Direction::Ascending);
        assert_eq!("asc".parse::<Direction>().unwrap(), Direction::Ascending);
        assert_eq!(serde_json::to_value(decoded).unwrap(), json!("ascending"));

        let error = "sideways".parse::<Direction>().unwrap_err();
        assert!(
            matches!(
                error,
                crate::Error::InvalidInput { field: "Direction", ref message }
                    if message == "expected one of: ascending, descending"
            ),
            "{error:?}"
        );
        serde_json::from_value::<Direction>(json!("sideways")).unwrap_err();
    }

    #[test]
    fn request_enum_accepts_an_alias_and_writes_the_canonical_spelling() {
        assert_eq!("Info".parse::<Level>().unwrap(), Level::Info);
        assert_eq!(Level::Info.as_str(), "info");
        assert_eq!(Level::Debug.to_string(), "debug");
    }

    #[cfg(feature = "schema")]
    #[test]
    fn request_schema_lists_only_canonical_spellings() {
        let schema = serde_json::to_value(schemars::schema_for!(Level)).unwrap();
        assert_eq!(schema["enum"], json!(["info", "debug"]));
    }

    #[cfg(feature = "clap")]
    #[test]
    fn clap_resolves_an_alias_and_lists_it_on_the_canonical_value() {
        use clap::ValueEnum;

        assert_eq!(
            <Direction as ValueEnum>::from_str("asc", false).unwrap(),
            Direction::Ascending
        );
        assert_eq!(
            <Protocol as ValueEnum>::from_str("TORRENT", false).unwrap(),
            Protocol::Torrent
        );
        let value = Direction::Ascending.to_possible_value().unwrap();
        assert_eq!(value.get_name(), "ascending");
        assert!(value.matches("asc", false));
    }
}
