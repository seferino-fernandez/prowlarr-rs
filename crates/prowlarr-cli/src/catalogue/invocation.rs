//! A parsed curated command and its dispatch to the operation.

use std::future::Future;
use std::io::Read;
use std::pin::Pin;

use clap::{ArgMatches, FromArgMatches};
use prowlarr_catalog::cli::CliOperation;
use prowlarr_catalog::cli::Outcome;
use prowlarr_catalog::{CliFace, View, Visitor, visit};
use prowlarr_core::ProwlarrClient;

use crate::confirm::Confirmation;
use crate::error::CliError;
use crate::output::Output;

/// A parsed curated command.
pub(crate) trait Invocation {
    /// The command's group and leaf name.
    fn path(&self) -> (&'static str, &'static str);

    /// Rejects argument combinations clap cannot express.
    ///
    /// # Errors
    ///
    /// Returns the message to report as an argument conflict.
    fn check(&self) -> Result<(), String>;

    /// How the output will be presented, known before any request.
    fn view(&self) -> View;

    /// Decodes the operation's parameters, reading any JSON body from its file
    /// or from `stdin`.
    ///
    /// # Errors
    ///
    /// Returns the input failure when a body cannot be read or parsed.
    fn prepare(self: Box<Self>, stdin: &mut dyn Read) -> Result<Box<dyn Prepared>, CliError>;
}

/// A curated command whose parameters are decoded, ready to run.
pub(crate) trait Prepared {
    /// What the command is about to do, when its policy is destructive.
    fn confirmation(&self) -> Option<Confirmation>;

    /// Runs the operation and builds its redacted output.
    fn run<'a>(
        self: Box<Self>,
        client: &'a ProwlarrClient,
    ) -> Pin<Box<dyn Future<Output = Result<Output, CliError>> + 'a>>;
}

struct Parsed<O: CliOperation> {
    args: O::Args,
    face: CliFace,
}

struct Ready<O: CliOperation> {
    args: O::Args,
    params: O::Params,
    face: CliFace,
}

impl<O: CliOperation> Invocation for Parsed<O> {
    fn path(&self) -> (&'static str, &'static str) {
        (self.face.group, self.face.name)
    }

    fn check(&self) -> Result<(), String> {
        O::check(&self.args)
    }

    fn view(&self) -> View {
        O::view(&self.args).unwrap_or(self.face.view)
    }

    fn prepare(self: Box<Self>, stdin: &mut dyn Read) -> Result<Box<dyn Prepared>, CliError> {
        let params = O::params(&self.args, stdin)?;
        Ok(Box::new(Ready::<O> {
            args: self.args,
            params,
            face: self.face,
        }))
    }
}

impl<O: CliOperation> Prepared for Ready<O> {
    fn confirmation(&self) -> Option<Confirmation> {
        O::SPEC.policy.needs_confirmation().then(|| {
            Confirmation::new(
                (self.face.group, self.face.name),
                O::SPEC.title,
                O::target(&self.params),
            )
        })
    }

    fn run<'a>(
        self: Box<Self>,
        client: &'a ProwlarrClient,
    ) -> Pin<Box<dyn Future<Output = Result<Output, CliError>> + 'a>> {
        Box::pin(async move {
            let Self { args, params, face } = *self;
            let data = O::handle(client, params).await?;
            let outcome = O::outcome(&args, data.as_value());
            let view = O::view(&args).unwrap_or(face.view);
            let mut output = Output::new(data, view);
            if outcome != Outcome::Success {
                output.outcome = outcome;
            }
            Ok(output)
        })
    }
}

/// Parses the matched curated command, given the top-level matches.
///
/// # Errors
///
/// Returns clap's error when no curated command matched or its arguments do
/// not parse.
pub(crate) fn invocation(matches: &ArgMatches) -> Result<Box<dyn Invocation>, clap::Error> {
    struct Find<'a> {
        top: &'a str,
        leaf: Option<(&'a str, &'a ArgMatches)>,
        matches: &'a ArgMatches,
        found: Option<Result<Box<dyn Invocation>, clap::Error>>,
    }
    impl Visitor for Find<'_> {
        fn cli<O: CliOperation>(&mut self) {
            let Some(face) = O::SPEC.cli.face() else {
                return;
            };
            if self.found.is_some() {
                return;
            }
            let matches = if face
                .shortcut
                .is_some_and(|shortcut| shortcut.name == self.top)
            {
                self.matches
            } else {
                match self.leaf {
                    Some((leaf, matches)) if face.group == self.top && face.name == leaf => matches,
                    _ => return,
                }
            };
            self.found =
                Some(O::Args::from_arg_matches(matches).map(|args| {
                    Box::new(Parsed::<O> { args, face: *face }) as Box<dyn Invocation>
                }));
        }
    }
    let Some((top, matches)) = matches.subcommand() else {
        return Err(clap::Error::new(clap::error::ErrorKind::MissingSubcommand));
    };
    let mut find = Find {
        top,
        leaf: matches.subcommand(),
        matches,
        found: None,
    };
    visit(&mut find);
    find.found
        .unwrap_or_else(|| Err(clap::Error::new(clap::error::ErrorKind::InvalidSubcommand)))
}
