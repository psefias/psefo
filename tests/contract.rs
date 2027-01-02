//! What other programs rely on: the JSON Schema of the tree and the codes of the problems.
use psefo::{CHECK_SCHEMA, SCHEMA, book, codes::CODES};
use serde_json::Value;
use std::collections::BTreeSet;

#[cfg(feature = "schema")]
#[test]
fn the_schema_is_the_one_of_the_types() {
    let now = psefo::schema::generate();
    if now != SCHEMA {
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/spec/psefo-1.schema.json"), now).unwrap();
        panic!("spec/psefo-1.schema.json was old and is written again: look at the difference and commit it");
    }
    let check_now = psefo::schema::generate_check();
    if check_now != CHECK_SCHEMA {
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/spec/psefo-check-1.schema.json"), check_now).unwrap();
        panic!("spec/psefo-check-1.schema.json was old and is written again: look at the difference and commit it");
    }
}

fn validator() -> jsonschema::Validator {
    jsonschema::validator_for(&serde_json::from_str(SCHEMA).unwrap()).unwrap()
}
fn check_validator() -> jsonschema::Validator {
    jsonschema::validator_for(&serde_json::from_str(CHECK_SCHEMA).unwrap()).unwrap()
}
fn library() -> Value {
    let read = |f: &str| {
        let path = format!("{}/examples/library/{f}", env!("CARGO_MANIFEST_DIR"));
        (f.to_string(), std::fs::read_to_string(path).unwrap())
    };
    book::tree(&book::book(vec![read("book.psefo"), read("chapter.psefo")], None, true).unwrap()).unwrap()
}

#[test]
fn a_tree_follows_the_schema() {
    let tree = library();
    let errors: Vec<_> = validator().iter_errors(&tree).map(|e| format!("{}: {e}", e.instance_path)).collect();
    assert_eq!(errors, Vec::<String>::new());
    assert!(validator().is_valid(&book::published(tree)));
}
#[test]
fn another_shape_is_refused() {
    let broken: [fn(&mut Value); 5] = [
        |t| t["version"] = "psefo/2".into(),
        |t| t["numbers"]["beta.first"]["claim"]["position"] = "first".into(),
        |t| t["numbers"]["beta.first"]["record"] = "maybe".into(),
        |t| t["datasets"]["loans"]["sha256"] = Value::Null,
        |t| drop(t["datasets"]["loans"].as_object_mut().unwrap().remove("sha256")),
    ];
    for (i, change) in broken.iter().enumerate() {
        let mut tree = library();
        change(&mut tree);
        assert!(!validator().is_valid(&tree), "change {i}")
    }
}
#[test]
fn check_output_follows_the_check_schema() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/library");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_psefo"))
        .args(["check", "book.psefo", "chapter.psefo", "--data", "data", "--json"])
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let out: Value = serde_json::from_slice(&o.stdout).unwrap();
    let errors: Vec<_> = check_validator().iter_errors(&out).map(|e| format!("{}: {e}", e.instance_path)).collect();
    assert_eq!(errors, Vec::<String>::new());
}
#[test]
fn every_code_is_in_the_list() {
    let mut used = BTreeSet::new();
    let dir = |d: &str| std::fs::read_dir(format!("{}/{d}", env!("CARGO_MANIFEST_DIR"))).unwrap().flatten();
    let all =
        ["core/src", "src", "src/parse", "src/language", "src/source", "src/ledger", "src/neural"].into_iter().flat_map(dir);
    for f in all.filter(|f| f.path().is_file() && f.file_name() != "codes.rs") {
        let text = std::fs::read_to_string(f.path()).unwrap();
        used.extend(
            text.match_indices('E')
                .filter_map(|(i, _)| text.get(i..i + 4))
                .filter(|c| c[1..].bytes().all(|b| b.is_ascii_digit()))
                .map(str::to_owned),
        );
    }
    assert_eq!(used, CODES.iter().map(|(c, _)| c.to_string()).collect());
}
