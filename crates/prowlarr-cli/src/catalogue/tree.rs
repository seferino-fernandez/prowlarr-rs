//! The curated part of the clap command tree.

use clap::{Args, Command};
use prowlarr_catalog::cli::CliOperation;
use prowlarr_catalog::{GROUPS, Operation, Visitor, visit};

/// Builds one leaf command from an operation's CLI face and arguments.
fn leaf<O: CliOperation>(name: &'static str) -> Command {
    let mut command = O::Args::augment_args(Command::new(name));
    if let Some(face) = O::SPEC.cli.face() {
        command = command
            .about(face.about.get().into_owned())
            .long_about(face.long_about);
        if let Some(text) = &face.after_long_help {
            command = command.after_long_help(text.get().into_owned());
        }
        if let Some(order) = face.display_order {
            command = command.display_order(order);
        }
    }
    command
}

/// Adds the shortcut commands and the command groups, in catalogue order.
pub(crate) fn augment(command: Command) -> Command {
    struct Tree {
        shortcuts: Vec<Command>,
        leaves: Vec<Vec<Command>>,
    }
    impl Visitor for Tree {
        fn cli<O: CliOperation>(&mut self) {
            let Some(face) = O::SPEC.cli.face() else {
                return;
            };
            if let Some(shortcut) = face.shortcut {
                self.shortcuts
                    .push(leaf::<O>(shortcut.name).about(shortcut.about));
            }
            if let Some(index) = GROUPS.iter().position(|group| group.name == face.group)
                && let Some(leaves) = self.leaves.get_mut(index)
            {
                leaves.push(leaf::<O>(face.name));
            }
        }
    }
    let mut tree = Tree {
        shortcuts: Vec::new(),
        leaves: GROUPS.iter().map(|_group| Vec::new()).collect(),
    };
    visit(&mut tree);
    let groups = GROUPS.iter().zip(tree.leaves).map(|(group, leaves)| {
        Command::new(group.name)
            .about(group.about)
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommands(leaves)
    });
    command.subcommands(tree.shortcuts).subcommands(groups)
}

/// Whether `name` is a shortcut or command group.
pub(crate) fn has_command(name: &str) -> bool {
    struct Shortcut<'a>(&'a str, bool);
    impl Visitor for Shortcut<'_> {
        fn operation<O: Operation>(&mut self) {
            self.1 |= O::SPEC
                .cli
                .face()
                .and_then(|face| face.shortcut)
                .is_some_and(|shortcut| shortcut.name == self.0);
        }
    }
    let mut shortcut = Shortcut(name, false);
    visit(&mut shortcut);
    shortcut.1 || GROUPS.iter().any(|group| group.name == name)
}
