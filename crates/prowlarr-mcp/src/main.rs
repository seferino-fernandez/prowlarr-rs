#![doc = include_str!("../README.md")]

mod app;
mod commands;
mod config;
mod shared;
mod stdio;
mod tools;

use std::process::ExitCode;

use clap::CommandFactory;
use clap_complete::CompleteEnv;

use crate::shared::Args;

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    // Dynamic completions: `COMPLETE=<shell> prowlarr-mcp`. A no-op for normal runs; exits
    // the process when handling a completion request, so it must precede any stdout use.
    CompleteEnv::with_factory(Args::command).complete();
    app::run().await
}
