use super::coverage::Coverage;

mod tests {
    use crate::tools::test_support::{
        Mock, Reply, Upstream, assert_sent, call_tool, structured, tool, tools_for,
    };
    use prowlarr_catalog::mcp::McpOperation as _;
    use prowlarr_catalog::ops::logs;
    use prowlarr_core::Method;
    use prowlarr_core::models::{Page, PageSize, SortDirection};
    use prowlarr_core::{LogFileName, LogLevel, LogQuery};
    use serde_json::json;

    const SECRET: &str = "hunter2-log-secret";

    /// The log query `arguments` give `prowlarr_list_logs`, in its debug form.
    fn list_query(arguments: serde_json::Value) -> String {
        let (query, _verbose) =
            logs::List::params(serde_json::from_value(arguments).expect("arguments decode"))
                .expect("list params");
        format!("{query:?}")
    }

    /// List filters become an ordered log query with the MCP default page
    /// size of 25, and a file name becomes the validated name with the
    /// requested tail; the request those params send is the catalogue's
    /// contract.
    #[test]
    fn log_arguments_become_queries_file_names_and_tails() {
        assert_eq!(
            list_query(json!({ "page": 3, "sort_direction": "descending", "level": "debug" })),
            format!(
                "{:?}",
                LogQuery::default()
                    .page_size(PageSize::new_const::<25>())
                    .page(Page::new_const::<3>())
                    .sort_direction(SortDirection::Descending)
                    .level(LogLevel::Debug)
            )
        );
        assert_eq!(
            list_query(json!({ "page_size": 100 })),
            format!(
                "{:?}",
                LogQuery::default().page_size(PageSize::new_const::<100>())
            )
        );
        for (arguments, filename, tail) in [
            (json!({ "filename": "prowlarr.txt" }), "prowlarr.txt", 200),
            (
                json!({ "filename": "prowlarr.0.txt", "tail_lines": 2000 }),
                "prowlarr.0.txt",
                2000,
            ),
        ] {
            let (name, tail_lines) =
                logs::File::params(serde_json::from_value(arguments).expect("arguments decode"))
                    .expect("file params");
            assert_eq!(name, LogFileName::new(filename).expect("valid name"));
            assert_eq!(tail_lines, tail);
        }
    }

    fn numbered_lines(count: usize) -> String {
        (1..=count).fold(String::new(), |mut lines, line| {
            lines.push_str("line ");
            lines.push_str(&line.to_string());
            lines.push('\n');
            lines
        })
    }

    fn mount_log_file(server: &Upstream, body: String) {
        Mock::given(Method::GET, "/api/v1/log/file/prowlarr.txt")
            .respond_with(Reply::new(200).text(body))
            .mount(server);
    }

    fn assert_no_requests(server: &Upstream) {
        assert_sent(server, &[]);
    }

    #[tokio::test]
    pub(super) async fn log_tools_route_all_three_reads_and_return_typed_results() {
        let server = Upstream::new();
        Mock::given(Method::GET, "/api/v1/log")
            .respond_with(Reply::new(200).json(json!({
                "page": 3,
                "pageSize": 25,
                "sortDirection": "descending",
                "totalRecords": 51,
                "records": [{
                    "id": 1,
                    "time": "2026-10-19T18:00:00Z",
                    "level": "debug",
                    "logger": "HttpClient",
                    "message": format!("GET http://operator:{SECRET}@tracker.invalid/api")
                }]
            })))
            .expect(1)
            .mount(&server);
        Mock::given(Method::GET, "/api/v1/log/file")
            .respond_with(Reply::new(200).json(json!([{
                "id": 1,
                "filename": "prowlarr.txt",
                "lastWriteTime": "2026-10-19T18:00:00Z"
            }])))
            .expect(1)
            .mount(&server);
        mount_log_file(&server, "first\nsecond\n".to_string());
        let tools = tools_for(&server);

        let page = structured(
            call_tool(
                &tools,
                "prowlarr_list_logs",
                json!({ "page": 3, "sort_direction": "descending", "level": "debug" }),
            )
            .await,
        );
        assert_eq!(page["total_records"], 51);
        assert_eq!(page["items"][0]["logger"], "HttpClient");
        assert_eq!(
            page["items"][0]["message"],
            "GET http://operator:********@tracker.invalid/api"
        );

        let files = structured(call_tool(&tools, "prowlarr_list_log_files", json!({})).await);
        assert_eq!(files["count"], 1);
        assert_eq!(files["items"][0]["filename"], "prowlarr.txt");

        let file = structured(
            call_tool(
                &tools,
                "prowlarr_get_log_file",
                json!({ "filename": "prowlarr.txt" }),
            )
            .await,
        );
        assert_eq!(
            file,
            json!({ "filename": "prowlarr.txt", "lines": ["first", "second"], "truncated": false })
        );
    }

    #[tokio::test]
    async fn list_logs_accepts_page_sizes_from_one_through_one_hundred_and_rejects_others_before_io()
     {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for page_size in [-1, 0, 101] {
            let result = call_tool(
                &tools,
                "prowlarr_list_logs",
                json!({ "page_size": page_size }),
            )
            .await;
            assert_eq!(result.is_error, Some(true), "page_size {page_size}");
        }
        assert_no_requests(&server);

        Mock::given(Method::GET, "/api/v1/log")
            .respond_with(Reply::new(200).json(json!({
                "page": 1,
                "pageSize": 100,
                "totalRecords": 0,
                "records": []
            })))
            .expect(1)
            .mount(&server);

        let page =
            structured(call_tool(&tools, "prowlarr_list_logs", json!({ "page_size": 100 })).await);
        assert_eq!(page["items"], json!([]));
    }

    #[tokio::test]
    async fn get_log_file_returns_the_last_two_hundred_lines_by_default_and_flags_dropped_lines() {
        let server = Upstream::new();
        mount_log_file(&server, numbered_lines(250));
        let tools = tools_for(&server);

        let file = structured(
            call_tool(
                &tools,
                "prowlarr_get_log_file",
                json!({ "filename": "prowlarr.txt" }),
            )
            .await,
        );

        let lines = file["lines"].as_array().expect("lines is an array");
        assert_eq!(lines.len(), 200);
        assert_eq!(lines.first(), Some(&json!("line 51")));
        assert_eq!(lines.last(), Some(&json!("line 250")));
        assert_eq!(file["truncated"], true);
    }

    #[tokio::test]
    async fn get_log_file_returns_up_to_two_thousand_lines_and_rejects_other_tails_before_io() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for tail_lines in [0, 2001] {
            let result = call_tool(
                &tools,
                "prowlarr_get_log_file",
                json!({ "filename": "prowlarr.txt", "tail_lines": tail_lines }),
            )
            .await;
            assert_eq!(result.is_error, Some(true), "tail_lines {tail_lines}");
        }
        assert_no_requests(&server);

        mount_log_file(&server, numbered_lines(2000));
        let file = structured(
            call_tool(
                &tools,
                "prowlarr_get_log_file",
                json!({ "filename": "prowlarr.txt", "tail_lines": 2000 }),
            )
            .await,
        );
        let lines = file["lines"].as_array().expect("lines is an array");
        assert_eq!(lines.len(), 2000);
        assert_eq!(lines.first(), Some(&json!("line 1")));
        assert_eq!(file["truncated"], false);
    }

    #[tokio::test]
    async fn get_log_file_masks_a_url_credential_in_file_text() {
        let server = Upstream::new();
        mount_log_file(
            &server,
            format!(
                "Info|Bootstrap|Starting\nWarn|HttpClient|GET https://operator:{SECRET}@tracker.invalid/api\n"
            ),
        );
        let tools = tools_for(&server);

        let file = structured(
            call_tool(
                &tools,
                "prowlarr_get_log_file",
                json!({ "filename": "prowlarr.txt", "tail_lines": 1 }),
            )
            .await,
        );

        assert_eq!(
            file["lines"],
            json!(["Warn|HttpClient|GET https://operator:********@tracker.invalid/api"])
        );
        assert_eq!(file["truncated"], true);
        assert!(!file.to_string().contains(SECRET));
    }

    #[tokio::test]
    async fn get_log_file_redacts_each_line_on_its_own_and_keeps_every_line() {
        let server = Upstream::new();
        mount_log_file(
            &server,
            "a|Debug|Api|[GET] /api/v1/system/status?apikey=(removed): 200.OK (3 ms)\n\
             b|Info|Bootstrap|Second line\n\
             c|Info|Bootstrap|Third line\n"
                .to_string(),
        );
        Mock::given(Method::GET, "/api/v1/log/file/prowlarr.0.txt")
            .respond_with(
                Reply::new(200).text("x|see ?x=1\ny|GET /api/v1/indexer?apikey=SECRET3&t=1\n"),
            )
            .mount(&server);
        let tools = tools_for(&server);

        let file = structured(
            call_tool(
                &tools,
                "prowlarr_get_log_file",
                json!({ "filename": "prowlarr.txt" }),
            )
            .await,
        );
        assert_eq!(
            file,
            json!({
                "filename": "prowlarr.txt",
                "lines": [
                    "a|Debug|Api|[GET] /api/v1/system/status?apikey=******** 200.OK (3 ms)",
                    "b|Info|Bootstrap|Second line",
                    "c|Info|Bootstrap|Third line"
                ],
                "truncated": false
            })
        );

        let rotated = structured(
            call_tool(
                &tools,
                "prowlarr_get_log_file",
                json!({ "filename": "prowlarr.0.txt" }),
            )
            .await,
        );
        assert_eq!(
            rotated["lines"],
            json!(["x|see ?x=1", "y|GET /api/v1/indexer?apikey=********&t=1"])
        );
        assert_eq!(rotated["truncated"], false);
        assert!(!rotated.to_string().contains("SECRET3"));
    }

    #[tokio::test]
    async fn get_log_file_redacts_each_line_separately() {
        let server = Upstream::new();
        mount_log_file(&server, "token: S\nAuthorization:\nnext".to_string());
        let tools = tools_for(&server);

        let file = structured(
            call_tool(
                &tools,
                "prowlarr_get_log_file",
                json!({ "filename": "prowlarr.txt" }),
            )
            .await,
        );

        assert_eq!(
            file,
            json!({
                "filename": "prowlarr.txt",
                "lines": ["token: ********", "Authorization:", "next"],
                "truncated": false
            })
        );
    }

    #[tokio::test]
    async fn get_log_file_rejects_an_invalid_filename_before_io() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for filename in ["../config.xml", "prowlarr.log", "logs/prowlarr.txt"] {
            let result = call_tool(
                &tools,
                "prowlarr_get_log_file",
                json!({ "filename": filename }),
            )
            .await;
            assert_eq!(result.is_error, Some(true), "{filename}");
        }
        assert_no_requests(&server);
    }

    #[tokio::test]
    async fn log_tool_annotations_match_the_read_only_policy() {
        let server = Upstream::new();
        let tools = tools_for(&server);

        for name in [
            "prowlarr_list_logs",
            "prowlarr_list_log_files",
            "prowlarr_get_log_file",
        ] {
            let tool = tool(&tools, name).unwrap_or_else(|| panic!("missing tool {name}"));
            let annotations = tool.annotations.as_ref().expect("annotations exist");
            assert_eq!(annotations.read_only_hint, Some(true), "{name}");
            assert_eq!(annotations.destructive_hint, Some(false), "{name}");
            assert_eq!(annotations.idempotent_hint, Some(true), "{name}");
            assert_eq!(annotations.open_world_hint, Some(false), "{name}");
        }
    }
}

/// The body test of each tool in this group.
pub(super) const COVERAGE: Coverage = &[
    (
        "prowlarr_list_logs",
        tests::log_tools_route_all_three_reads_and_return_typed_results,
    ),
    (
        "prowlarr_list_log_files",
        tests::log_tools_route_all_three_reads_and_return_typed_results,
    ),
    (
        "prowlarr_get_log_file",
        tests::log_tools_route_all_three_reads_and_return_typed_results,
    ),
];
