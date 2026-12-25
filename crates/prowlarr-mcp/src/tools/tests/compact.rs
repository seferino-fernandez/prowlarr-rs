mod tests {
    use crate::tools::test_support::{Mock, Reply, Upstream, call_tool, structured, tools_for};
    use prowlarr_core::Method;
    use serde_json::{Value, json};

    /// Calls `tool` with `arguments` against a server answering `route` with
    /// `body`, and returns the structured result.
    async fn listed(route: &str, body: Value, tool: &str, arguments: Value) -> Value {
        let upstream = Upstream::new();
        Mock::given(Method::GET, route)
            .respond_with(Reply::new(200).json(body))
            .mount(&upstream);
        let tools = tools_for(&upstream);
        structured(call_tool(&tools, tool, arguments).await)
    }

    /// Asserts that `tool` lists `record` from `route` as exactly `summary`
    /// by default and as the whole record with `verbose: true`.
    async fn assert_compact_unless_verbose(route: &str, tool: &str, record: Value, summary: Value) {
        assert_compact_unless_verbose_with(route, tool, json!({}), record, summary).await;
    }

    /// [`assert_compact_unless_verbose`] for a tool that also takes
    /// `arguments`.
    async fn assert_compact_unless_verbose_with(
        route: &str,
        tool: &str,
        arguments: Value,
        record: Value,
        summary: Value,
    ) {
        let compact = listed(route, json!([record.clone()]), tool, arguments.clone()).await;
        assert_eq!(compact, json!({ "items": [summary], "count": 1 }), "{tool}");

        let mut verbose = arguments;
        verbose["verbose"] = json!(true);
        let full = listed(route, json!([record.clone()]), tool, verbose).await;
        assert_eq!(full, json!({ "items": [record], "count": 1 }), "{tool}");
    }

    fn history_record() -> Value {
        json!({
            "id": 41,
            "indexerId": 7,
            "date": "2026-07-01T12:00:00Z",
            "downloadId": "abc123",
            "successful": true,
            "eventType": "releaseGrabbed",
            "data": { "source": "Prowlarr" }
        })
    }

    fn history_summary() -> Value {
        json!({
            "id": 41,
            "date": "2026-07-01T12:00:00Z",
            "eventType": "releaseGrabbed",
            "indexerId": 7,
            "successful": true
        })
    }

    fn log_record() -> Value {
        json!({
            "id": 9,
            "time": "2026-07-01T12:00:00Z",
            "exception": "System.Exception: boom",
            "exceptionType": "System.Exception",
            "level": "error",
            "logger": "IndexerSearch",
            "message": "Search failed",
            "method": "Fetch"
        })
    }

    #[tokio::test]
    async fn history_since_lists_history_summaries_unless_verbose() {
        for (verbose, item) in [(false, history_summary()), (true, history_record())] {
            let page = listed(
                "/api/v1/history/since",
                json!([history_record()]),
                "prowlarr_list_history_since",
                json!({ "date": "2026-07-01T00:00:00Z", "verbose": verbose }),
            )
            .await;
            assert_eq!(
                page,
                json!({
                    "items": [item],
                    "count": 1,
                    "page": 1,
                    "page_size": 25,
                    "total_records": 1
                })
            );
        }
    }

    #[tokio::test]
    async fn indexer_history_lists_history_summaries_unless_verbose() {
        assert_compact_unless_verbose_with(
            "/api/v1/history/indexer",
            "prowlarr_list_indexer_history",
            json!({ "indexer_id": 7 }),
            history_record(),
            history_summary(),
        )
        .await;
    }

    #[tokio::test]
    async fn paged_history_carries_the_upstream_paging_and_history_summaries() {
        let page = listed(
            "/api/v1/history",
            json!({
                "page": 2,
                "pageSize": 10,
                "sortKey": "date",
                "sortDirection": "descending",
                "totalRecords": 31,
                "filters": [{ "key": "eventType" }],
                "records": [history_record()]
            }),
            "prowlarr_list_history",
            json!({ "page": 2, "page_size": 10 }),
        )
        .await;
        assert_eq!(
            page,
            json!({
                "items": [history_summary()],
                "count": 1,
                "page": 2,
                "page_size": 10,
                "total_records": 31,
                "sort_key": "date",
                "sort_direction": "descending",
                "extra": { "filters": [{ "key": "eventType" }] }
            })
        );
    }

    #[tokio::test]
    async fn verbose_paged_history_returns_full_records() {
        let page = listed(
            "/api/v1/history",
            json!({ "page": 1, "pageSize": 25, "totalRecords": 1, "records": [history_record()] }),
            "prowlarr_list_history",
            json!({ "verbose": true }),
        )
        .await;
        assert_eq!(page["items"], json!([history_record()]));
        assert_eq!(page["total_records"], 1);
    }

    #[tokio::test]
    async fn paged_logs_carry_the_upstream_paging_and_log_summaries_unless_verbose() {
        let envelope = json!({
            "page": 3,
            "pageSize": 5,
            "totalRecords": 12,
            "records": [log_record()]
        });
        let page = listed(
            "/api/v1/log",
            envelope.clone(),
            "prowlarr_list_logs",
            json!({ "page": 3, "page_size": 5 }),
        )
        .await;
        assert_eq!(
            page,
            json!({
                "items": [{
                    "time": "2026-07-01T12:00:00Z",
                    "level": "error",
                    "logger": "IndexerSearch",
                    "message": "Search failed"
                }],
                "count": 1,
                "page": 3,
                "page_size": 5,
                "total_records": 12
            })
        );

        let full = listed(
            "/api/v1/log",
            envelope,
            "prowlarr_list_logs",
            json!({ "verbose": true }),
        )
        .await;
        assert_eq!(full["items"], json!([log_record()]));
    }

    #[tokio::test]
    async fn system_tasks_list_task_summaries_unless_verbose() {
        assert_compact_unless_verbose(
            "/api/v1/system/task",
            "prowlarr_list_system_tasks",
            json!({
                "id": 3,
                "name": "Check Health",
                "taskName": "CheckHealth",
                "interval": 360,
                "lastExecution": "2026-10-21T06:00:00Z",
                "lastStartTime": "2026-10-21T05:59:58Z",
                "nextExecution": "2026-10-21T12:00:00Z",
                "lastDuration": "00:00:01.5000000"
            }),
            json!({
                "id": 3,
                "name": "Check Health",
                "interval": 360,
                "lastExecution": "2026-10-21T06:00:00Z",
                "nextExecution": "2026-10-21T12:00:00Z"
            }),
        )
        .await;
    }

    #[tokio::test]
    async fn backups_list_backup_summaries_unless_verbose() {
        assert_compact_unless_verbose(
            "/api/v1/system/backup",
            "prowlarr_list_backups",
            json!({
                "id": 12,
                "name": "prowlarr_backup.zip",
                "path": "/backup/scheduled/prowlarr_backup.zip",
                "type": "scheduled",
                "size": 524_288,
                "time": "2026-10-20T00:00:00Z"
            }),
            json!({
                "id": 12,
                "name": "prowlarr_backup.zip",
                "type": "scheduled",
                "size": 524_288,
                "time": "2026-10-20T00:00:00Z"
            }),
        )
        .await;
    }

    #[tokio::test]
    async fn updates_list_update_summaries_unless_verbose() {
        assert_compact_unless_verbose(
            "/api/v1/update",
            "prowlarr_list_updates",
            json!({
                "id": 2,
                "version": "2.1.0.5200",
                "branch": "master",
                "releaseDate": "2026-10-15T00:00:00Z",
                "fileName": "Prowlarr.master.2.1.0.5200.linux-core-x64.tar.gz",
                "url": "https://example.invalid/update.tar.gz",
                "installed": false,
                "installable": true,
                "latest": true,
                "changes": { "new": ["Scheduled task reads"], "fixed": [] },
                "hash": "abc"
            }),
            json!({
                "version": "2.1.0.5200",
                "branch": "master",
                "releaseDate": "2026-10-15T00:00:00Z",
                "installed": false,
                "installable": true,
                "latest": true
            }),
        )
        .await;
    }

    #[tokio::test]
    async fn health_checks_list_health_summaries_unless_verbose() {
        assert_compact_unless_verbose(
            "/api/v1/health",
            "prowlarr_list_health_checks",
            json!({
                "id": 4,
                "source": "IndexerStatusCheck",
                "type": "warning",
                "message": "Indexers unavailable due to failures",
                "wikiUrl": "https://wiki.servarr.com/prowlarr/system#indexers-are-unavailable"
            }),
            json!({
                "source": "IndexerStatusCheck",
                "type": "warning",
                "message": "Indexers unavailable due to failures"
            }),
        )
        .await;
    }

    #[tokio::test]
    async fn indexer_statuses_list_status_summaries_unless_verbose() {
        assert_compact_unless_verbose(
            "/api/v1/indexerstatus",
            "prowlarr_list_indexer_statuses",
            json!({
                "id": 5,
                "indexerId": 7,
                "disabledTill": "2026-07-01T13:00:00Z",
                "mostRecentFailure": "2026-07-01T12:00:00Z",
                "initialFailure": "2026-07-01T11:00:00Z"
            }),
            json!({
                "indexerId": 7,
                "disabledTill": "2026-07-01T13:00:00Z",
                "mostRecentFailure": "2026-07-01T12:00:00Z"
            }),
        )
        .await;
    }

    #[tokio::test]
    async fn tags_list_tag_summaries_unless_verbose() {
        assert_compact_unless_verbose(
            "/api/v1/tag",
            "prowlarr_list_tags",
            json!({ "id": 1, "label": "movies", "color": "red" }),
            json!({ "id": 1, "label": "movies" }),
        )
        .await;
    }
}
