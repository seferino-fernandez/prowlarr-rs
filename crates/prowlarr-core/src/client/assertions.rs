//! Fails the build if the client or its futures stop being usable from a
//! multi-threaded runtime.

use std::time::Duration;

use super::{CommandWaitOptions, ProwlarrClient, SearchQuery};
use crate::Method;
use crate::models::CommandId;

const fn assert_client<T: Send + Sync + Clone + 'static>() {}

fn assert_send<T: Send>(_: &T) {}

const _: () = assert_client::<ProwlarrClient>();

const _: fn(&ProwlarrClient) = |client| {
    assert_send(&client.system().status());
    assert_send(&client.indexers().list());
    assert_send(&client.search().search(SearchQuery::new("")));
    if let (Ok(id), Ok(options)) = (
        CommandId::new(1),
        CommandWaitOptions::new(Duration::from_secs(1), Duration::from_secs(1)),
    ) {
        assert_send(&client.commands().wait(id, options));
    }
    assert_send(
        &client
            .request(Method::GET, ["api"])
            .send::<serde_json::Value>(),
    );
};
