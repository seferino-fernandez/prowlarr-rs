//! Helpers shared by the integration tests.

mod client;
mod fixtures;

pub(crate) use client::{API_KEY, client_for, client_for_server, json_body, logged, query};
pub(crate) use fixtures::fixture;
