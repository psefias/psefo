//! What other programs rely on: the JSON Schema of the tree and the codes of the problems.
use psefo::{SCHEMA, book, codes::CODES};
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
}

fn validator() -> jsonschema::Validator {
    jsonschema::validator_for(&serde_json::from_str(SCHEMA).unwrap()).unwrap()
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
    let broken: [fn(&mut Value); 4] = [
        |t| t["version"] = "psefo/2".into(),
        |t| t["numbers"]["beta.first"]["claim"]["position"] = "first".into(),
        |t| t["numbers"]["beta.first"]["record"] = "maybe".into(),
        |t| t["datasets"]["loans"]["sha256"] = Value::Null,
    ];
    for (i, change) in broken.iter().enumerate() {
        let mut tree = library();
        change(&mut tree);
        assert!(!validator().is_valid(&tree), "change {i}")
    }
}
#[test]
fn every_code_is_in_the_list() {
    let mut used = BTreeSet::new();
    for f in
        std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten().filter(|f| f.file_name() != "codes.rs")
    {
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
