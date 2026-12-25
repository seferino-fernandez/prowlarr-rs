//! Rows of the request table: one operation's parameters, the exact requests
//! they send, the responses those requests get, and checks on the output.

use std::future::Future;
use std::pin::Pin;

use prowlarr_catalog::{Failure, Operation};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{Method, ProwlarrClient, SecretString};
use serde_json::{Value, json};

/// A credential that Prowlarr returns and an operation's output must keep.
pub(crate) const SENTINEL: &str = "sentinel-catalogue-secret";

/// One request an operation must send, and the response it gets.
pub(crate) struct Call {
    method: Method,
    route: &'static str,
    path: String,
    query: Vec<(String, String)>,
    body: Option<Value>,
    status: u16,
    response: String,
}

/// A request to `path`, the route template `route` filled in, answered with
/// `200 {}` unless told otherwise.
pub(crate) fn call(method: Method, route: &'static str, path: impl Into<String>) -> Call {
    Call {
        method,
        route,
        path: path.into(),
        query: Vec::new(),
        body: None,
        status: 200,
        response: json!({}).to_string(),
    }
}

impl Call {
    /// The query pairs the request sends, in order.
    pub(crate) fn query(mut self, pairs: &[(&str, &str)]) -> Self {
        self.query = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        self
    }

    /// The JSON body the request sends.
    pub(crate) fn body(mut self, body: Value) -> Self {
        self.body = Some(body);
        self
    }

    pub(crate) fn status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }

    pub(crate) fn respond(mut self, response: &Value) -> Self {
        self.response = response.to_string();
        self
    }

    pub(crate) fn respond_text(mut self, response: impl Into<String>) -> Self {
        self.response = response.into();
        self
    }
}

type Handled = Pin<Box<dyn Future<Output = Result<Value, Failure>>>>;
type Check = Box<dyn Fn(&Value) -> Result<(), String>>;

/// One row of the request table.
pub(crate) struct Row {
    pub(crate) id: &'static str,
    run: Box<dyn FnOnce(ProwlarrClient) -> Handled>,
    calls: Vec<Call>,
    checks: Vec<Check>,
}

/// A row running operation `O` with the parameters `params` builds, which
/// must send exactly `calls`, in order.
pub(crate) fn row<O: Operation>(
    params: impl FnOnce() -> O::Params + 'static,
    calls: Vec<Call>,
) -> Row {
    Row {
        id: O::SPEC.id,
        run: Box::new(move |client| {
            let params = params();
            Box::pin(async move { Ok(serde_json::to_value(O::call(&client, params).await?)?) })
        }),
        calls,
        checks: Vec::new(),
    }
}

impl Row {
    /// The output must equal `expected`.
    pub(crate) fn output(self, expected: Value) -> Self {
        self.check(move |output| {
            if *output == expected {
                Ok(())
            } else {
                Err(format!("output {output} is not {expected}"))
            }
        })
    }

    /// The value at the JSON pointer `pointer` in the output must equal
    /// `expected`.
    pub(crate) fn at(self, pointer: &'static str, expected: Value) -> Self {
        self.check(move |output| match output.pointer(pointer) {
            Some(found) if *found == expected => Ok(()),
            found => Err(format!("{pointer} is {found:?}, not {expected}")),
        })
    }

    /// The output must contain [`SENTINEL`], which the response carried.
    pub(crate) fn keeps_the_sentinel(self) -> Self {
        self.check(|output| {
            if output.to_string().contains(SENTINEL) {
                Ok(())
            } else {
                Err(format!("output lost the sentinel: {output}"))
            }
        })
    }

    fn check(mut self, check: impl Fn(&Value) -> Result<(), String> + 'static) -> Self {
        self.checks.push(Box::new(check));
        self
    }

    fn server(&self) -> InMemory {
        let server = InMemory::new();
        for call in &self.calls {
            server.respond(
                call.method.clone(),
                call.route,
                call.status,
                call.response.clone(),
            );
        }
        server
    }

    /// Runs the row against a fresh [`InMemory`] and describes the first way
    /// it went wrong.
    pub(crate) async fn run(self) -> Result<(), String> {
        let server = self.server();
        let client = client(&server)?;
        let result = (self.run)(client).await;
        let sent = server.requests().iter().map(sent).collect::<Vec<_>>();
        let expected = self.calls.iter().map(expected).collect::<Vec<_>>();
        if sent != expected {
            return Err(format!("sent {sent:#?}\nexpected {expected:#?}"));
        }
        let output = result.map_err(|failure| format!("failed: {failure:?}"))?;
        self.checks.iter().try_for_each(|check| check(&output))
    }
}

fn client(server: &InMemory) -> Result<ProwlarrClient, String> {
    ProwlarrClient::builder()
        .api_key(SecretString::from("test-key"))
        .transport(server.clone())
        .build()
        .map_err(|error| format!("client: {error}"))
}

/// What a request sent, comparable with what a [`Call`] expects.
type Sent = (
    Method,
    &'static str,
    String,
    Vec<(String, String)>,
    Option<Value>,
);

fn sent(request: &PreparedRequest) -> Sent {
    let body = if let PreparedBody::Json(bytes) = &request.body {
        Some(serde_json::from_slice(bytes).unwrap_or_else(|_| json!("<not JSON>")))
    } else if request.body == PreparedBody::None {
        None
    } else {
        Some(json!(format!("{:?}", request.body)))
    };
    (
        request.method.clone(),
        request.route,
        request.path.clone(),
        request.query.clone(),
        body,
    )
}

fn expected(call: &Call) -> Sent {
    (
        call.method.clone(),
        call.route,
        call.path.clone(),
        call.query.clone(),
        call.body.clone(),
    )
}
