#![doc = include_str!("../README.md")]

mod app;
mod args;
mod catalogue;
mod commands;
mod confirm;
mod error;
mod input;
mod output;
mod stream;

pub use app::{command, run, run_with_client, run_with_env};
pub use input::Input;
pub use stream::Stream;
