//! `spec/grammar.ebnf` is the grammar of the program: each rule is defined and reached from `text`, and every block and
//! every word of the desk is in it.
use std::collections::{BTreeMap, BTreeSet};

/// The rules by name, each with the names it uses and the words it writes between quotes.
fn rules() -> BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> {
    let (mut plain, mut rest) = (String::new(), psefo::GRAMMAR);
    while let Some((before, after)) = rest.split_once("(*") {
        plain.push_str(before);
        rest = after.split_once("*)").expect("a comment closes").1;
    }
    plain.push_str(rest);
    let (mut out, mut name, mut last) = (BTreeMap::new(), None::<String>, String::new());
    let mut chars = plain.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' | '\'' => {
                let word: String = chars.by_ref().take_while(|x| *x != c).collect();
                let (_, words): &mut (BTreeSet<String>, BTreeSet<String>) = out.get_mut(name.as_ref().unwrap()).unwrap();
                words.insert(word);
            }
            '=' => {
                out.insert(last.clone(), Default::default());
                name = Some(last.clone())
            }
            ';' => name = None,
            c if c.is_alphabetic() => {
                last = c.to_string();
                while let Some(c) = chars.next_if(|c| c.is_alphanumeric() || *c == '_') {
                    last.push(c)
                }
                if let Some(n) = &name {
                    out.get_mut(n).unwrap().0.insert(last.clone());
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn every_rule_is_defined_and_reached() {
    let rules = rules();
    // what a sentence of the standard says better than a rule
    let said = ["letter", "digit", "combining_mark", "character", "escape", "any", "line"];
    let (mut seen, mut next) = (BTreeSet::new(), vec!["text".to_owned()]);
    while let Some(n) = next.pop() {
        if said.contains(&n.as_str()) || !seen.insert(n.clone()) {
            continue;
        }
        next.extend(rules.get(&n).unwrap_or_else(|| panic!("the grammar uses {n} and does not define it")).0.iter().cloned());
    }
    let loose: Vec<_> = rules.keys().filter(|n| !seen.contains(*n)).collect();
    assert!(loose.is_empty(), "no block leads to {loose:?}");
}

#[test]
fn every_word_of_the_desk_is_in_its_rule() {
    let rules = rules();
    for sheet in psefo::desk::SHEETS {
        assert!(rules["block"].0.contains(sheet.kind), "{} is a block", sheet.kind);
        let words = &rules[sheet.kind].1;
        for w in sheet.lines.iter().flat_map(|l| std::iter::once(l.word).chain(l.then.iter().map(|t| t.word))) {
            assert!(words.contains(w), "{w} of {} is not in the grammar", sheet.kind);
        }
    }
}
