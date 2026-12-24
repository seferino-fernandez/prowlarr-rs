//! The spec declaration, and face implementations shared by operations
//! without parameters or by id.

/// Declares a [`Spec`](crate::Spec) both adapters expose: id, title, policy,
/// CLI face, MCP face. Either face can be `hidden: "reason"` instead. Each
/// face expression is compiled only with its adapter's feature, so one
/// adapter's text never reaches the other's binary.
macro_rules! spec {
    ($id:expr, $title:expr, $policy:expr, hidden: $reason:expr, $mcp:expr $(,)?) => {
        spec!(@ $id, $title, $policy, $crate::Exposure::Hidden { reason: $reason }, $crate::Exposure::Exposed($mcp))
    };
    ($id:expr, $title:expr, $policy:expr, $cli:expr, hidden: $reason:expr $(,)?) => {
        spec!(@ $id, $title, $policy, $crate::Exposure::Exposed($cli), $crate::Exposure::Hidden { reason: $reason })
    };
    ($id:expr, $title:expr, $policy:expr, $cli:expr, $mcp:expr $(,)?) => {
        spec!(@ $id, $title, $policy, $crate::Exposure::Exposed($cli), $crate::Exposure::Exposed($mcp))
    };
    (@ $id:expr, $title:expr, $policy:expr, $cli:expr, $mcp:expr) => {
        $crate::Spec {
            id: $id,
            title: $title,
            policy: $policy,
            #[cfg(feature = "cli")]
            cli: $cli,
            #[cfg(feature = "mcp")]
            mcp: $mcp,
        }
    };
}

/// Implements a CLI face without arguments for operations without parameters.
macro_rules! cli_without_args {
    ($($operation:ty),* $(,)?) => {$(
        #[cfg(feature = "cli")]
        impl $crate::cli::CliOperation for $operation {
            type Args = $crate::cli::NoArgs;
            fn params(_args: &Self::Args, _stdin: &mut dyn std::io::Read) -> Result<(), $crate::Failure> {
                Ok(())
            }
        }
    )*};
}

/// Implements an MCP face for operations without parameters. `list` wraps
/// a collection output in `Items`; `compact` does too, as summaries unless
/// the caller asks for `verbose` records; `plain` shows the output as it is.
macro_rules! mcp_without_args {
    (list: $($operation:ty => $item:ty),* $(,)?) => {$(
        #[cfg(feature = "mcp")]
        impl $crate::mcp::McpOperation for $operation {
            type Args = $crate::mcp::NoArgs;
            type Shape = ();
            type Result = $crate::mcp::Items<$item>;
            fn params(_args: Self::Args) -> Result<((), ()), $crate::Failure> {
                Ok(((), ()))
            }
            fn result(output: Self::Output, (): ()) -> Self::Result {
                output.into()
            }
        }
    )*};
    (compact: $($operation:ty => $item:ty as $summary:ty),* $(,)?) => {$(
        #[cfg(feature = "mcp")]
        impl $crate::mcp::McpOperation for $operation {
            type Args = $crate::mcp::VerboseParams;
            type Shape = bool;
            type Result = $crate::mcp::Items<$crate::mcp::views::Projection<$summary, $item>>;
            fn params(args: Self::Args) -> Result<((), bool), $crate::Failure> {
                Ok(((), args.verbose))
            }
            fn result(output: Self::Output, verbose: bool) -> Self::Result {
                $crate::mcp::Items::project(output, verbose)
            }
        }
    )*};
    (plain: $($operation:ty),* $(,)?) => {$(
        #[cfg(feature = "mcp")]
        impl $crate::mcp::McpOperation for $operation {
            type Args = $crate::mcp::NoArgs;
            type Shape = ();
            type Result = <Self as $crate::Operation>::Output;
            fn params(_args: Self::Args) -> Result<((), ()), $crate::Failure> {
                Ok(((), ()))
            }
            fn result(output: Self::Output, (): ()) -> Self::Result {
                output
            }
        }
    )*};
}

/// Implements an MCP face for a tool targeting one persisted resource by id,
/// whose result is the output as it is.
macro_rules! mcp_by_id {
    ($($operation:ty => $id:ty),* $(,)?) => {$(
        #[cfg(feature = "mcp")]
        impl $crate::mcp::McpOperation for $operation {
            type Args = $crate::mcp::IdParams<$id>;
            type Shape = ();
            type Result = <Self as $crate::Operation>::Output;
            fn params(args: Self::Args) -> Result<($id, ()), $crate::Failure> {
                Ok((args.id, ()))
            }
            fn result(output: Self::Output, (): ()) -> Self::Result {
                output
            }
        }
    )*};
}

pub(crate) use {cli_without_args, mcp_by_id, mcp_without_args, spec};
