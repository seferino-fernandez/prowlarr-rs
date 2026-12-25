//! Dual-protocol confirmation for destructive tools:
//!
//! - MCP `2026-07-28+` clients confirm through a stateless, sealed, single-use
//!   MRTR `input_required` round-trip bound to the tool name and a hash of its
//!   arguments.
//! - Legacy MCP `2025-06-18` through `2025-11-25` clients with form elicitation
//!   confirm through server-initiated `elicitation/create` requests.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use rmcp::RoleServer;
use rmcp::model::{
    CallToolRequestParams, ElicitRequest, ElicitRequestParams, ElicitResult, ElicitationAction,
    ElicitationSchema, InputRequest, InputRequiredResult, ProtocolVersion, RequestStateCodec,
    SealOptions,
};
use rmcp::service::RequestContext;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const CONFIRM_KEY: &str = "confirm";
const SEAL_TTL: Duration = Duration::from_secs(300);
const UNAVAILABLE: &str = "confirmation_unavailable: cannot ask for a confirmation";

/// How many accepted confirmations are remembered; the oldest is forgotten
/// first. A forgotten one can be replayed only until its seal expires.
const CONSUMED_CAPACITY: usize = 4096;

/// The identifier of one confirmation request.
type RequestId = [u8; 16];

/// What a confirmation request seals: its identifier and the arguments it
/// confirms. The tool name is bound as associated data.
#[derive(Serialize, Deserialize)]
struct SealedState {
    id: RequestId,
    args: String,
}

/// Seals confirmation requests and opens their answers.
pub(super) struct Confirmations {
    codec: RequestStateCodec,
    consumed: ConsumedConfirmations,
}

impl Confirmations {
    /// Confirmations sealed with a fresh random key, so a state sealed by
    /// another server never opens here.
    pub(super) fn new() -> Self {
        let mut key = [0_u8; 32];
        let (first, second) = key.split_at_mut(16);
        first.copy_from_slice(Uuid::new_v4().as_bytes());
        second.copy_from_slice(Uuid::new_v4().as_bytes());
        // The key has exactly `RequestStateCodec::MIN_KEY_LENGTH` bytes.
        Self {
            codec: RequestStateCodec::new_unchecked(key.to_vec()),
            consumed: ConsumedConfirmations::default(),
        }
    }

    /// Asks a modern (`2026-07-28+`) client to confirm running `request`'s tool
    /// with `arguments`, which does `action`.
    ///
    /// # Errors
    ///
    /// Returns a tool-error message when the request cannot be built.
    pub(super) fn request(
        &self,
        request: &CallToolRequestParams,
        arguments: &Value,
        action: &str,
    ) -> Result<InputRequiredResult, String> {
        let form_params = form_elicitation_params(request.name.as_ref(), action)?;
        let elicitation = InputRequest::Elicitation(ElicitRequest::new(form_params));
        let state = SealedState {
            id: Uuid::new_v4().into_bytes(),
            args: args_fingerprint(arguments),
        };
        let sealed = self
            .codec
            .seal_json_with(
                &state,
                &SealOptions::new()
                    .ttl(SEAL_TTL)
                    .associated_data(request.name.as_bytes()),
            )
            .map_err(|_error| UNAVAILABLE.to_string())?;
        let input_requests = BTreeMap::from([(CONFIRM_KEY.to_string(), elicitation)]);
        Ok(InputRequiredResult::new(Some(input_requests), Some(sealed)))
    }

    /// Checks that `sealed` confirms `request`'s tool with `arguments` and
    /// that the client accepted. An accepted confirmation is spent; a
    /// declined one can be answered again.
    ///
    /// # Errors
    ///
    /// Returns the tool-error message of an invalid, declined or replayed
    /// confirmation.
    pub(super) fn verify(
        &self,
        sealed: &str,
        request: &CallToolRequestParams,
        arguments: &Value,
    ) -> Result<(), String> {
        let state = self
            .codec
            .open_json_with::<SealedState>(sealed, request.name.as_bytes())
            .map_err(|_error| {
                "confirmation_invalid: stale or invalid confirmation state; call the tool again"
                    .to_string()
            })?;
        if state.args != args_fingerprint(arguments) {
            return Err(
                "confirmation_invalid: arguments changed between confirmation rounds".to_string(),
            );
        }
        verdict(request).map_err(|reason| format!("confirmation_declined: {reason}"))?;
        if self.consumed.consume(state.id) {
            Ok(())
        } else {
            Err("confirmation_replayed: request a new confirmation".to_string())
        }
    }
}

/// Builds the form elicitation parameters for confirming that `tool_name` does
/// `action`.
fn form_elicitation_params(tool_name: &str, action: &str) -> Result<ElicitRequestParams, String> {
    let requested_schema = ElicitationSchema::builder()
        .required_bool_with(CONFIRM_KEY, |builder| {
            builder
                .title("Confirm destructive operation")
                .description(format!(
                    "Confirm execution of the destructive tool '{tool_name}'."
                ))
        })
        .build()
        .map_err(|_error| UNAVAILABLE.to_string())?;
    Ok(ElicitRequestParams::FormElicitationParams {
        meta: None,
        message: format!("Tool '{tool_name}' will {action}. This cannot be undone. Confirm?"),
        requested_schema,
    })
}

/// Asks a legacy (`2025-06-18` ..< `2026-07-28`) client to confirm that
/// `tool_name` does `action`, through server-initiated form elicitation.
///
/// # Errors
///
/// Returns a `confirmation_declined:` tool-error message when the client
/// declines, cancels, omits `confirm: true`, times out, or returns an error, and
/// when it cancels the tool call itself.
pub(super) async fn confirm_legacy(
    tool_name: &str,
    action: &str,
    context: &RequestContext<RoleServer>,
) -> Result<(), String> {
    let form_params = form_elicitation_params(tool_name, action)?;
    let answer = context
        .peer
        .create_elicitation_with_timeout(form_params, Some(SEAL_TTL));
    let result = tokio::select! {
        // First, so an answer that arrives with the cancellation does not count.
        biased;
        () = context.ct.cancelled() => {
            return Err("confirmation_declined: the client cancelled the call".to_string());
        }
        result = answer => result.map_err(|error| format!("confirmation_declined: {error}"))?,
    };
    check_elicit_result(&result).map_err(|reason| format!("confirmation_declined: {reason}"))
}

/// Whether the client's answer confirms the operation, or why not.
fn verdict(request: &CallToolRequestParams) -> Result<(), &'static str> {
    let response = request
        .input_responses
        .as_ref()
        .and_then(|responses| responses.get(CONFIRM_KEY))
        .cloned()
        .ok_or("missing confirmation response")?;
    let elicitation = serde_json::from_value::<ElicitResult>(response)
        .map_err(|_error| "invalid confirmation response")?;
    check_elicit_result(&elicitation)
}

/// Validates a decoded [`ElicitResult`]: only `Accept` with `confirm == true`
/// confirms the destructive call.
fn check_elicit_result(elicitation: &ElicitResult) -> Result<(), &'static str> {
    let confirmed = elicitation
        .content
        .as_ref()
        .and_then(Value::as_object)
        .and_then(|content| content.get(CONFIRM_KEY))
        .and_then(Value::as_bool)
        == Some(true);
    match elicitation.action {
        ElicitationAction::Accept if confirmed => Ok(()),
        ElicitationAction::Accept => Err("accept response did not confirm the operation"),
        ElicitationAction::Decline => Err("client returned the decline action"),
        ElicitationAction::Cancel => Err("client returned the cancel action"),
        _ => Err("client returned an unsupported elicitation action"),
    }
}

/// The confirmation requests already accepted once.
#[derive(Default)]
pub(super) struct ConsumedConfirmations(Mutex<Consumed>);

#[derive(Default)]
struct Consumed {
    ids: HashSet<RequestId>,
    order: VecDeque<RequestId>,
}

impl ConsumedConfirmations {
    /// Spends `id`; false when it was already spent.
    pub(super) fn consume(&self, id: RequestId) -> bool {
        // A panic while holding the lock leaves the set consistent, so a
        // poisoned lock is still usable.
        let mut consumed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !consumed.ids.insert(id) {
            return false;
        }
        consumed.order.push_back(id);
        if consumed.order.len() > CONSUMED_CAPACITY
            && let Some(oldest) = consumed.order.pop_front()
        {
            consumed.ids.remove(&oldest);
        }
        true
    }
}

/// How the connected client can confirm a destructive tool call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ConfirmationChannel {
    /// MCP `2026-07-28+` client with form elicitation: stateless MRTR.
    Mrtr,
    /// MCP `2025-06-18` ..< `2026-07-28` client with form elicitation:
    /// server-initiated `elicitation/create`.
    LegacyElicitation,
    /// Client cannot confirm (no form elicitation or protocol older than
    /// `2025-06-18`).
    None,
}

/// Determines how the client on `context` can confirm a destructive tool call.
pub(super) fn confirmation_channel(context: &RequestContext<RoleServer>) -> ConfirmationChannel {
    let supports_form_elicitation = context
        .client_capabilities()
        .and_then(|capabilities| capabilities.elicitation)
        .is_some_and(|elicitation| {
            elicitation.form.is_some() || (elicitation.form.is_none() && elicitation.url.is_none())
        });
    if !supports_form_elicitation {
        return ConfirmationChannel::None;
    }
    match context.protocol_version() {
        Some(version) if version >= ProtocolVersion::V_2026_07_28 => ConfirmationChannel::Mrtr,
        Some(version) if version >= ProtocolVersion::V_2025_06_18 => {
            ConfirmationChannel::LegacyElicitation
        }
        _ => ConfirmationChannel::None,
    }
}

fn args_fingerprint(arguments: &Value) -> String {
    let encoded = serde_json::to_vec(arguments).unwrap_or_default();
    Sha256::digest(encoded)
        .iter()
        .flat_map(|byte| [byte / 16, byte % 16])
        .filter_map(|nibble| char::from_digit(u32::from(nibble), 16))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request(name: &'static str, response: Value) -> CallToolRequestParams {
        CallToolRequestParams::new(name)
            .with_input_responses(BTreeMap::from([(CONFIRM_KEY.to_string(), response)]))
    }

    fn accept() -> Value {
        json!({"action": "accept", "content": {"confirm": true}})
    }

    fn sealed_for(
        confirmations: &Confirmations,
        request: &CallToolRequestParams,
        arguments: &Value,
    ) -> String {
        confirmations
            .request(request, arguments, "delete Prowlarr indexer 7")
            .expect("confirmation request builds")
            .request_state
            .expect("confirmation state is present")
    }

    #[test]
    fn an_accepted_confirmation_verifies_once() {
        let confirmations = Confirmations::new();
        let request = request("prowlarr_delete_provider", accept());
        let arguments = json!({"id": 7});
        let sealed = sealed_for(&confirmations, &request, &arguments);

        assert_eq!(confirmations.verify(&sealed, &request, &arguments), Ok(()));
        assert_eq!(
            confirmations.verify(&sealed, &request, &arguments),
            Err("confirmation_replayed: request a new confirmation".to_string())
        );
    }

    #[test]
    fn a_declined_or_unconfirmed_answer_is_declined() {
        let confirmations = Confirmations::new();
        let arguments = json!({"id": 7});
        for (response, reason) in [
            (json!({"action": "decline"}), "decline"),
            (json!({"action": "cancel"}), "cancel"),
            (
                json!({"action": "accept", "content": {"confirm": false}}),
                "accept",
            ),
        ] {
            let request = request("prowlarr_delete_provider", response);
            let sealed = sealed_for(&confirmations, &request, &arguments);
            let error = confirmations
                .verify(&sealed, &request, &arguments)
                .expect_err("declined");
            assert!(
                error.starts_with("confirmation_declined:") && error.contains(reason),
                "{error}"
            );
        }
    }

    #[test]
    fn tampered_sealed_state_is_rejected() {
        let confirmations = Confirmations::new();
        let request = request("prowlarr_delete_provider", accept());
        let arguments = json!({"id": 7});
        let mut sealed = sealed_for(&confirmations, &request, &arguments);
        sealed.push('x');

        let error = confirmations
            .verify(&sealed, &request, &arguments)
            .expect_err("tampered state must be rejected");
        assert!(error.starts_with("confirmation_invalid:"), "{error}");
    }

    #[test]
    fn state_sealed_for_a_different_tool_is_rejected() {
        let confirmations = Confirmations::new();
        let arguments = json!({"id": 7});
        let sealed = sealed_for(
            &confirmations,
            &request("prowlarr_delete_provider", accept()),
            &arguments,
        );

        let error = confirmations
            .verify(
                &sealed,
                &request("prowlarr_bulk_delete_providers", accept()),
                &arguments,
            )
            .expect_err("state must be bound to its tool name");
        assert!(error.starts_with("confirmation_invalid:"), "{error}");
    }

    #[test]
    fn changed_arguments_are_rejected() {
        let confirmations = Confirmations::new();
        let request = request("prowlarr_delete_provider", accept());
        let sealed = sealed_for(&confirmations, &request, &json!({"id": 7}));

        assert_eq!(
            confirmations.verify(&sealed, &request, &json!({"id": 8})),
            Err("confirmation_invalid: arguments changed between confirmation rounds".to_string())
        );
    }

    fn id(index: usize) -> RequestId {
        let mut id = [0_u8; 16];
        id[..8].copy_from_slice(&index.to_le_bytes());
        id
    }

    #[test]
    fn the_first_spend_of_an_id_succeeds_and_later_ones_fail() {
        let consumed = ConsumedConfirmations::default();
        assert!(consumed.consume(id(1)));
        assert!(!consumed.consume(id(1)));
        assert!(consumed.consume(id(2)));
    }

    #[test]
    fn the_4097th_distinct_id_evicts_the_oldest() {
        let consumed = ConsumedConfirmations::default();
        for index in 0..=4096 {
            assert!(consumed.consume(id(index)), "{index}");
        }

        assert!(!consumed.consume(id(1)), "the second-oldest is still spent");
        assert!(!consumed.consume(id(4096)), "the newest is still spent");
        assert!(consumed.consume(id(0)), "the oldest was forgotten");
    }
}
