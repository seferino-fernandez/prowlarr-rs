//! Declares the generic operation types and the specs of provider operations.

macro_rules! operation_types {
    ($($(#[$doc:meta])* $name:ident: $bound:ident;)*) => {$(
        $(#[$doc])*
        pub struct $name<K>(PhantomData<fn() -> K>);
    )*};
}

/// The [`Spec`](crate::Spec) of one family operation from its
/// [`OperationText`](super::OperationText), policy and CLI face; the CLI face
/// compiles only with the `cli` feature. The MCP server serves every family
/// through the kind-keyed provider tools instead.
macro_rules! family_spec {
    ($text:expr, $policy:expr, $cli:expr $(,)?) => {{
        let text: $crate::ops::providers::OperationText = $text;
        $crate::Spec {
            id: text.id,
            title: text.title,
            policy: $policy,
            #[cfg(feature = "cli")]
            cli: $crate::Exposure::Exposed($cli),
            #[cfg(feature = "mcp")]
            mcp: $crate::Exposure::Hidden {
                reason: "served by the kind-keyed provider tool",
            },
        }
    }};
}

/// The [`Spec`](crate::Spec) of one kind-keyed provider operation: an MCP tool
/// that covers the per-family operations `$covers` of every family, and no
/// CLI command. The description ends with the names of the `$kinds` enum.
macro_rules! kind_spec {
    (
        id: $id:expr,
        title: $title:expr,
        policy: $policy:expr,
        name: $name:expr,
        description: $description:expr,
        kinds: $kinds:ident,
        covers: [$($covers:ty),+ $(,)?] $(,)?
    ) => {
        $crate::Spec {
            id: $id,
            title: $title,
            policy: $policy,
            #[cfg(feature = "cli")]
            cli: $crate::Exposure::Hidden {
                reason: "the CLI keeps one command group per provider family",
            },
            #[cfg(feature = "mcp")]
            mcp: $crate::Exposure::Exposed($crate::McpFace {
                name: $name,
                description: $crate::Text::Computed(|| {
                    let kinds = $crate::ops::providers::$kinds::ALL
                        .map($crate::ops::providers::$kinds::as_str);
                    ::std::format!(
                        "{}{}",
                        $description,
                        $crate::ops::providers::kinds_text(&kinds)
                    )
                }),
                covers: &[$(<$covers as $crate::Operation>::SPEC.id),+],
            }),
        }
    };
}

pub(crate) use {family_spec, kind_spec, operation_types};
