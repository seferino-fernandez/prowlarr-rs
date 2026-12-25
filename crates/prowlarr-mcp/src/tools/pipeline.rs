//! The checks every tool call passes before it runs, in order: the
//! read-only gate, undeclared argument keys, decoding, then confirmation.
//! Each check runs before anything with an effect, so a malformed call never
//! prompts the user and a refused call never reaches Prowlarr.

use rmcp::RoleServer;
use rmcp::model::{CallToolRequestParams, InputRequiredResult};
use rmcp::service::RequestContext;
use serde_json::Value;

use super::arguments::undeclared_key;
use super::catalogue::{ToolEntry, ToolFuture};
use super::confirm::{ConfirmationChannel, confirm_legacy, confirmation_channel};
use super::handler::AppTools;
use crate::config::ConfirmDestructive;

/// What an admitted tool call does next.
pub(super) enum Admitted<'a> {
    /// Run the decoded call.
    Run(ToolFuture<'a>),
    /// Ask a modern client to confirm first via stateless MRTR.
    Confirm(InputRequiredResult),
}

/// Whether a call must be confirmed before it runs.
enum Gate {
    Run,
    AskMrtr,
    AskLegacy,
    Refuse,
}

impl AppTools {
    /// Checks `request` for the tool `entry` and decodes its arguments.
    /// The arguments move out of `request`; nothing reads them again.
    ///
    /// # Errors
    ///
    /// Returns the tool-error message of the first check that fails.
    pub(super) async fn admit(
        &self,
        entry: &ToolEntry,
        mut request: CallToolRequestParams,
        context: &RequestContext<RoleServer>,
    ) -> Result<Admitted<'_>, String> {
        if self.read_only && !entry.read_only {
            return Err(format!(
                "read_only: the server runs in read-only mode; tool {} modifies prowlarr",
                request.name
            ));
        }
        let arguments = Value::Object(request.arguments.take().unwrap_or_default());
        if let Some(refusal) = undeclared_key(&arguments, &entry.declared_keys) {
            return Err(refusal);
        }
        let call = (entry.prepare)(self, &arguments)?;
        match self.gate(entry, context) {
            Gate::Run => {}
            Gate::Refuse => {
                return Err(
                    "confirmation_required: this client cannot confirm destructive tools"
                        .to_string(),
                );
            }
            Gate::AskMrtr => match request.request_state.as_deref() {
                None => {
                    return Ok(Admitted::Confirm(self.confirmations.request(
                        &request,
                        &arguments,
                        &call.action,
                    )?));
                }
                Some(sealed) => self.confirmations.verify(sealed, &request, &arguments)?,
            },
            Gate::AskLegacy => {
                confirm_legacy(request.name.as_ref(), &call.action, context).await?;
            }
        }
        Ok(Admitted::Run(call.run))
    }

    fn gate(&self, entry: &ToolEntry, context: &RequestContext<RoleServer>) -> Gate {
        if !entry.needs_confirm {
            return Gate::Run;
        }
        match (self.confirm_destructive, confirmation_channel(context)) {
            (ConfirmDestructive::Off, _)
            | (ConfirmDestructive::Auto, ConfirmationChannel::None) => Gate::Run,
            (ConfirmDestructive::Auto | ConfirmDestructive::Require, ConfirmationChannel::Mrtr) => {
                Gate::AskMrtr
            }
            (
                ConfirmDestructive::Auto | ConfirmDestructive::Require,
                ConfirmationChannel::LegacyElicitation,
            ) => Gate::AskLegacy,
            (ConfirmDestructive::Require, ConfirmationChannel::None) => Gate::Refuse,
        }
    }
}
