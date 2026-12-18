//! Unit & integration tests for all 6 `psefo-wasm` bindings (`tree`, `check`, `put`, `day`, `schema`, `codes`).
use serde_json::{Value, json};

const BOOK: &str = r#"book library
  written_in en

period y2026
  covers 2026
  name en "2026"

universe cities
  from "loans"
  key id
  label city
  size 2
  name en "cities"

measure reading
  from "loans"
  ratio readers / people
  unit "%"
  base "people of the city"
  during y2026
  name en "people who borrowed a book"
"#;

const CHAPTER: &str = r#"claim beta.share
  reading of "Beta" in cities
  is 62.0%
"#;

const LOANS_JSONL: &str = "{\"id\":1,\"city\":\"Alfa\",\"people\":1000,\"readers\":500}\n{\"id\":2,\"city\":\"Beta\",\"people\":1000,\"readers\":620}\n";

#[test]
fn wasm_tree_check_put_day_schema_codes_work() {
    let texts = json!({ "book.psefo": BOOK, "chapter.psefo": CHAPTER }).to_string();
    let tables = json!({ "loans": LOANS_JSONL }).to_string();

    // 1. tree (full & published)
    let tree_str = psefo_wasm::tree(&texts, false).unwrap();
    let tree_val: Value = serde_json::from_str(&tree_str).unwrap();
    assert_eq!(tree_val["numbers"]["beta.share"]["value"], json!(62));
    let pub_str = psefo_wasm::tree(&texts, true).unwrap();
    assert!(serde_json::from_str::<Value>(&pub_str).is_ok());

    // 2. check
    let check_str = psefo_wasm::check(&texts, &tables).unwrap();
    let check_val: Value = serde_json::from_str(&check_str).unwrap();
    assert_eq!(check_val["beta.share"]["verdict"], "true");

    // 3. put (remove claim -> returns changed file map)
    let changes = json!({ "beta.share": null }).to_string();
    let put_str = psefo_wasm::put(&texts, &changes).unwrap();
    let put_val: Value = serde_json::from_str(&put_str).unwrap();
    assert!(put_val.is_object());

    // 4. day
    assert_eq!(psefo_wasm::day("2026-11-18", "en").unwrap(), "Nov. 18, 2026");
    assert_eq!(psefo_wasm::day("2026-11-18", "pt").unwrap(), "18/11/2026");
    assert_eq!(psefo_wasm::day("2026-11-18", "de").unwrap(), "18.11.2026");
    assert!(psefo_wasm::day("2026-02-30", "en").is_err());

    // 5. schema
    let schema_val: Value = serde_json::from_str(&psefo_wasm::schema()).unwrap();
    assert!(schema_val.get("$schema").is_some());

    // 6. codes (all 28 codes)
    let codes_val: Value = serde_json::from_str(&psefo_wasm::codes()).unwrap();
    assert_eq!(codes_val.as_object().unwrap().len(), 28);
    assert!(codes_val.get("E501").is_some());

    // 7. Error paths
    assert!(psefo_wasm::tree("not-json", false).is_err());
    assert!(psefo_wasm::check(&texts, "{bad").is_err());
    assert!(psefo_wasm::check(&json!({"bad.psefo": "claim x\n  ???"}).to_string(), &tables).is_err());
}
