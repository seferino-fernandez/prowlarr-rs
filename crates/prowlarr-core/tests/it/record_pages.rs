//! Pages cut from lists that Prowlarr only returns whole.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a failed setup step or assertion must fail the test"
)]

use crate::common::client_for;
use prowlarr_core::models::{Indexer, Page, PageSize, RecordPage};
use prowlarr_core::testing::InMemory;
use prowlarr_core::{Error, Method, Result, SchemaFilter};
use serde_json::{Value, json};

const SCHEMA: &str = "/api/v1/indexer/schema";

/// Reads one page of the indexer templates in `body`.
async fn schemas_page(
    body: &str,
    filter: SchemaFilter,
    page: i32,
    page_size: i32,
) -> Result<RecordPage<Indexer>> {
    let server = InMemory::new();
    server.respond(Method::GET, SCHEMA, 200, body.to_owned());
    let result = client_for(&server)
        .indexers()
        .schemas_page(
            &filter,
            Page::new(page).unwrap(),
            PageSize::new(page_size).unwrap(),
        )
        .await;
    assert_eq!(server.requests().len(), 1);
    result
}

fn names(page: &RecordPage<Indexer>) -> Vec<&str> {
    page.records
        .iter()
        .map(|template| template.name.as_deref().unwrap())
        .collect()
}

fn templates() -> Value {
    json!([
        {"name": "Alpha", "definitionName": "alpha-api", "implementation": "Cardigann", "implementationName": "Cardigann"},
        {"name": "Beta", "definitionName": "beta", "implementation": "Cardigann", "implementationName": "Cardigann"},
        {"name": "", "implementation": "Newznab", "implementationName": "Generic Newznab"},
        {"name": "ALPHABET", "implementation": "Torznab", "implementationName": "Generic Torznab"},
        {"name": "Größe", "implementation": "Cardigann", "implementationName": "Cardigann"}
    ])
}

/// The position a decoding error reports.
fn position<T>(result: Result<T>) -> (usize, usize) {
    match result {
        Err(Error::Deserialization { endpoint, source }) => {
            assert_eq!(endpoint, SCHEMA);
            (source.line(), source.column())
        }
        Err(other) => panic!("not a decoding error: {other}"),
        Ok(_) => panic!("decoded"),
    }
}

#[tokio::test]
async fn a_page_is_that_slice_of_the_whole_list() {
    let templates = templates();
    let whole: Vec<Indexer> = serde_json::from_value(templates.clone()).unwrap();

    for page_size in 1..=6 {
        for page in 1..=6 {
            let start = usize::try_from((page - 1) * page_size).unwrap();
            let expected: Vec<Indexer> = whole
                .iter()
                .skip(start)
                .take(usize::try_from(page_size).unwrap())
                .cloned()
                .collect();

            let found = schemas_page(
                &templates.to_string(),
                SchemaFilter::default(),
                page,
                page_size,
            )
            .await
            .unwrap();

            assert_eq!(found.records, expected, "page {page} of {page_size}");
            assert_eq!(found.total_records, whole.len());
            assert_eq!(found.page.get(), page);
            assert_eq!(found.page_size.get(), page_size);
        }
    }
}

#[tokio::test]
async fn the_largest_page_number_and_size_do_not_overflow() {
    let body = templates().to_string();

    let last = schemas_page(&body, SchemaFilter::default(), i32::MAX, i32::MAX)
        .await
        .unwrap();
    assert_eq!(last.records, []);
    assert_eq!(last.total_records, 5);

    let first = schemas_page(&body, SchemaFilter::default(), 1, i32::MAX)
        .await
        .unwrap();
    assert_eq!(first.records.len(), 5);
}

#[tokio::test]
async fn a_filter_chooses_the_templates_the_pages_are_cut_from() {
    let all = SchemaFilter::default;
    for (filter, expected) in [
        (all().name("alpha"), vec!["Alpha", "ALPHABET"]),
        (all().name("ALPHA-API"), vec!["Alpha"]),
        (all().name("generic"), vec!["", "ALPHABET"]),
        (all().name("GRÖSSE"), vec![]),
        (all().name("GRÖ"), vec!["Größe"]),
        // `implementation` is not one of the names a part matches.
        (all().name("newznab"), vec![""]),
        (
            all().implementation("Cardigann"),
            vec!["Alpha", "Beta", "Größe"],
        ),
        (all().implementation("Generic Newznab"), vec![""]),
        (all().implementation("cardigann"), vec![]),
        (all().implementation("Cardi"), vec![]),
        (
            all().name("alpha").implementation("Torznab"),
            vec!["ALPHABET"],
        ),
    ] {
        let page = schemas_page(&templates().to_string(), filter.clone(), 1, 10)
            .await
            .unwrap();
        assert_eq!(names(&page), expected, "{filter:?}");
        assert_eq!(page.total_records, expected.len(), "{filter:?}");
    }

    let second = schemas_page(
        &templates().to_string(),
        all().implementation("Cardigann"),
        2,
        2,
    )
    .await
    .unwrap();
    assert_eq!(names(&second), ["Größe"]);
    assert_eq!(second.total_records, 3);
}

#[tokio::test]
async fn an_undecodable_record_fails_only_the_page_it_is_on() {
    let body = "[\n  {\"name\": \"Alpha\"},\n  {\"name\": \"Beta\"},\n  {\n    \"name\": \"Gamma\", \"priority\": \"high\"\n  }, {\"name\": 4}\n]";
    let whole = serde_json::from_str::<Vec<Indexer>>(body).unwrap_err();

    let first = schemas_page(body, SchemaFilter::default(), 1, 2)
        .await
        .unwrap();
    assert_eq!(names(&first), ["Alpha", "Beta"]);
    assert_eq!(first.total_records, 4);

    // The error points into the whole response, on a record's first line and
    // on a later one.
    let third = schemas_page(body, SchemaFilter::default(), 3, 1).await;
    assert_eq!(position(third), (whole.line(), whole.column()));
    let fourth = schemas_page(body, SchemaFilter::default(), 4, 1).await;
    assert_eq!(position(fourth), (6, 15));
}

#[tokio::test]
async fn an_undecodable_template_fails_only_the_searches_that_match_it() {
    let body = r#"[{"name": 4}, 5, {"name": "Beta", "definitionName": 7}, {"name": "Alpha"}]"#;

    for filter in [
        SchemaFilter::default().name("alpha"),
        SchemaFilter::default().name("4"),
        SchemaFilter::default().implementation("Cardigann"),
    ] {
        let expected = usize::from(filter.name.as_deref() == Some("alpha"));
        let found = schemas_page(body, filter.clone(), 1, 10).await.unwrap();
        assert_eq!(found.total_records, expected, "{filter:?}");
        assert_eq!(found.records.len(), expected, "{filter:?}");
    }

    let matched = schemas_page(body, SchemaFilter::default().name("beta"), 1, 10).await;
    assert_eq!(position(matched), (1, 53));
}

#[tokio::test]
async fn a_response_that_is_not_a_json_array_fails_every_page() {
    for body in ["[{\"name\": \"Alpha\"}, {\"name\": ]", "[{}", "{}", ""] {
        for page in [1, 2, 9] {
            let whole = serde_json::from_str::<Vec<Value>>(body).unwrap_err();
            let result = schemas_page(body, SchemaFilter::default(), page, 1).await;
            assert_eq!(
                position(result),
                (whole.line(), whole.column()),
                "{body:?} page {page}"
            );
        }
    }
}

#[tokio::test]
async fn a_failed_read_is_the_same_error_as_an_unpaged_one() {
    let server = InMemory::new();
    server.respond(Method::GET, SCHEMA, 401, "");
    let error = client_for(&server)
        .indexers()
        .schemas_page(
            &SchemaFilter::default(),
            Page::new_const::<1>(),
            PageSize::new_const::<25>(),
        )
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Authentication), "{error}");
}
