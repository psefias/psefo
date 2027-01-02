//! What a book proves, and what it asks its reader to take on trust: which sentences have a proof, a source or nothing
//! behind them, and what the proof of a claim rests on.
use crate::{
    Evaluation, Verdict,
    book::Book,
    bound,
    model::{Body, Claim, Document, Entry, Kind, VerdictState, Vocabulary},
    prints,
    rules::Use,
    strong,
};
use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use std::fmt;

/// What is behind a sentence, the strongest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Behind {
    /// What the writer concludes from statements that hold.
    Concluded,
    /// A claim that the data prove.
    Proved,
    /// A claim that the data refute or do not decide.
    Unproven,
    /// A source, and nobody computed it.
    Cited,
    /// The writer says that nothing proves it: unchecked, a gap, a number of the editors.
    Declared,
    /// It states a fact and nothing is behind it.
    Bare,
    /// It states nothing that the program knows how to ask about.
    Prose,
}
impl Behind {
    pub const ALL: [(Self, &str); 7] = [
        (Self::Proved, "proved"),
        (Self::Concluded, "concluded from what holds"),
        (Self::Unproven, "unproven"),
        (Self::Cited, "cited"),
        (Self::Declared, "declared without proof"),
        (Self::Bare, "stated with nothing behind"),
        (Self::Prose, "prose"),
    ];
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sentence {
    pub psefo: String,
    pub behind: Behind,
    pub text: String,
}
/// Every sentence of the texts of a book, in the language it was written in.
#[derive(Clone, Debug, Serialize)]
pub struct Coverage {
    pub counts: IndexMap<Behind, usize>,
    pub sentences: Vec<Sentence>,
}
impl Coverage {
    /// The sentences that state something with a proof, a source or a declaration behind them, and all that state something.
    pub fn backed(&self) -> (usize, usize) {
        let n = |b: &Behind| self.counts.get(b).copied().unwrap_or_default();
        let backed = n(&Behind::Proved) + n(&Behind::Concluded) + n(&Behind::Cited) + n(&Behind::Declared);
        (backed, backed + n(&Behind::Unproven) + n(&Behind::Bare))
    }
    /// What somebody has to look at.
    pub fn open(&self) -> impl Iterator<Item = &Sentence> {
        self.sentences.iter().filter(|s| matches!(s.behind, Behind::Unproven | Behind::Bare))
    }
}
impl fmt::Display for Coverage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (behind, said) in Behind::ALL {
            if let Some(n) = self.counts.get(&behind) {
                writeln!(f, "{n:>6} {said}")?
            }
        }
        let (backed, all) = self.backed();
        writeln!(f, "{backed} of the {all} sentences that state a fact have a proof, a source or a declaration")?;
        let mut last = "";
        for s in self.open() {
            if s.psefo != last {
                writeln!(f, "\n{}", s.psefo)?;
                last = &s.psefo
            }
            let why = if s.behind == Behind::Bare { "nothing behind" } else { "unproven" };
            writeln!(f, "  {why}: {}", s.text.replace('\n', " "))?
        }
        Ok(())
    }
}

/// A size, a movement, a place or a number: what a sentence states that data could prove.
fn states(sentence: &str, language: &str) -> bool {
    let words = strong::words(sentence);
    words.contains(|c: char| c.is_ascii_digit())
        || !strong::find(sentence, language).is_empty()
        || bound::states(&words, language)
        || strong::speech(sentence)
        || strong::concludes(&words, language)
}
/// What is behind each sentence of the texts. `answers`: the verdicts of `check`.
pub fn coverage(b: &Book, answers: &IndexMap<String, Evaluation>) -> Coverage {
    let (original, entries) = (b.all.original(), b.all.entries());
    let mut sentences = vec![];
    for (name, p) in b.all.psefos() {
        let text = match original {
            Some(l) => p.texts.get_key_value(l),
            None => p.texts.first(),
        };
        let Some((language, text)) = text else { continue };
        let body: Vec<&str> = text.split("\n\n").filter(|t| !t.trim_start().starts_with('#')).collect();
        for text in body.into_iter().flat_map(strong::sentences) {
            let ids = crate::parse::statements(text);
            let of = |id: &String| match entries.get(id) {
                Some(e) if e.claim.is_some() => match answers.get(id).map(|a| a.verdict) {
                    Some(Verdict::True) => Some(Behind::Proved),
                    _ => Some(Behind::Unproven),
                },
                Some(e) if e.kind == Kind::Concluded => {
                    Some(if crate::reason::holds(id, &entries, answers).is_ok() { Behind::Concluded } else { Behind::Unproven })
                }
                Some(e) if matches!(e.kind, Kind::Unchecked | Kind::Gap) || e.editorial => Some(Behind::Declared),
                Some(_) => Some(Behind::Cited),
                // a thing is only a name; how it relates to another is a fact with a source
                None => crate::thing::relates(&b.vocabulary, id).then_some(Behind::Cited),
            };
            let found: Vec<Behind> = ids.iter().filter_map(of).collect();
            // one claim that is not proved is enough to look at the sentence again
            let order = [Behind::Unproven, Behind::Concluded, Behind::Proved, Behind::Cited, Behind::Declared];
            let behind = order.into_iter().find(|b| found.contains(b)).unwrap_or(if states(text, language) {
                Behind::Bare
            } else {
                Behind::Prose
            });
            sentences.push(Sentence { psefo: name.to_owned(), behind, text: text.to_owned() })
        }
    }
    let mut counts = IndexMap::new();
    for (behind, _) in Behind::ALL {
        let n = sentences.iter().filter(|s| s.behind == behind).count();
        if n > 0 {
            counts.insert(behind, n);
        }
    }
    Coverage { counts, sentences }
}

/// What a claim rests on.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Rests {
    /// The claim as the program writes it.
    pub statement: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub measures: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub terms: Vec<String>,
    /// Each dataset with the print of its rows.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub data: IndexMap<String, String>,
    /// What the program did not prove and the proof needs.
    pub trusts: Vec<String>,
}
impl fmt::Display for Rests {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.statement.trim_end())?;
        if let Some(a) = &self.answer {
            writeln!(f, "\nanswer: {a}")?
        }
        for (what, names) in [("measures", &self.measures), ("terms", &self.terms)] {
            if !names.is_empty() {
                writeln!(f, "{what}: {}", names.join(", "))?
            }
        }
        for (d, print) in &self.data {
            writeln!(f, "data: {d} {print}")?
        }
        if !self.trusts.is_empty() {
            writeln!(f, "takes on trust:")?;
            for t in &self.trusts {
                writeln!(f, "  {t}")?
            }
        }
        Ok(())
    }
}
/// An entry as the program writes it, alone.
pub fn statement(id: &str, e: &Entry, v: &Vocabulary) -> String {
    let block = crate::model::Block {
        id: id.to_owned(),
        body: Body::Entry(e.clone()),
        comments: vec![],
        line: 1,
        written: None,
        entities: IndexMap::new(),
        inside: IndexMap::new(),
    };
    crate::format(&Document { blocks: vec![block], trailing: vec![] }, v, None)
}
/// What an entry without a proof says of itself.
fn unproved(id: &str, e: &Entry) -> Option<String> {
    let of = |s: &Option<String>| s.as_ref().map(|s| format!(": {s}")).unwrap_or_default();
    Some(match (&e.claim, e.kind) {
        (Some(Claim::Adjudication { .. }), _) => format!("{id}: people decided it, and the program counted how many agreed"),
        (Some(Claim::Reference { .. }), _) => format!("{id}: the source is the archived one; nobody computed what it says"),
        (Some(Claim::Quote { said_by, translated, .. }), _) => {
            let who = said_by.as_ref().map(|s| format!("that {s} said it, as the archived text has the words and the name"));
            let other = (!translated.is_empty())
                .then(|| format!("its translation ({})", translated.keys().cloned().collect::<Vec<_>>().join(", ")));
            let all: Vec<String> = who.into_iter().chain(other).collect();
            if all.is_empty() {
                return None;
            }
            format!("{id}: {}", all.join("; "))
        }
        (Some(_), _) => return None,
        // the rule is what is taken on trust: the program checked the step
        (None, Kind::Concluded) if e.rule.is_some() => return None,
        (None, Kind::Concluded) => {
            format!("{id} follows from {}: the step is of who wrote it{}", e.premises.join(", "), of(&e.reason))
        }
        (None, Kind::Unchecked) => format!("{id} is not checked{}", of(&e.reason)),
        (None, Kind::Gap) => format!("{id} is missing{}", of(&e.reason)),
        (None, _) if e.editorial => format!("{id} is a number of the editors{}", of(&e.reason)),
        (None, _) if e.query.is_some() => format!("{id} has a query of its own, and the program did not run it"),
        (None, _) => match &e.proved_in {
            Some(p) => format!("{id} is proved in another book: claim {} of {}", p.claim, p.book),
            None => format!("{id} is cited{}", of(&e.origin.source)),
        },
    })
}
/// What the rows of these datasets and the definitions of these measures take on trust.
fn taken(b: &Book, measures: &IndexSet<String>, data: &[String]) -> Vec<String> {
    let (known, mut out) = (b.all.datasets(), vec![]);
    for name in data {
        if let Some((crate::catalogue::Of::Series(s), _)) = crate::catalogue::read(name) {
            let all = b.vocabulary.series.get(&s).map(|s| s.sources().join("; ")).unwrap_or_default();
            out.push(format!("the values of series {s} are what their sources say ({all})"));
            continue;
        }
        let Some(d) = known.get(name.as_str()) else {
            out.push(format!("the rows of {name}: no dataset declares their print, so they may change unseen"));
            continue;
        };
        let source = d
            .origin
            .source
            .clone()
            .or_else(|| d.public.iter().find_map(|s| crate::language::cited(s, b.all.original().unwrap_or("en"))));
        let source = source.map(|s| format!(" ({s})")).unwrap_or_default();
        out.push(if d.controls.is_empty() {
            format!("the rows of {name} are right{source}: no total published elsewhere controls them")
        } else {
            format!("the rows of {name}{source}, beyond the {} control(s) that they pass", d.controls.len())
        });
        if let Some(script) = &d.made_by {
            out.push(format!("{name} was made by the script {script}, which the program does not run"))
        }
    }
    for m in measures {
        let Some(def) = b.vocabulary.measures.get(m) else { continue };
        if let Some(n) = def.rounded {
            out.push(format!("{m} was rounded to {n} decimals before it was frozen"))
        }
        if let Some(a) = &def.absent {
            out.push(format!("where {m} is missing it is {}: {}", a.value, a.because))
        }
        if let Some(p) = &def.partial {
            out.push(format!("{m} does not have every row: {}", p.because))
        }
    }
    out
}
/// The rule a conclusion follows by.
fn rule(b: &Book, e: &Entry) -> Option<String> {
    let id = e.rule.as_ref()?;
    let r = b.vocabulary.rules.get(id)?;
    Some(format!("rule {id} is taken as true: {}", r.because))
}
/// What the proof of one statement rests on; none when there is no such statement.
pub fn rests(b: &Book, id: &str, answers: &IndexMap<String, Evaluation>) -> Option<Rests> {
    let entries = b.all.entries();
    let e = entries.get(id)?;
    let known = b.all.datasets();
    // a conclusion rests on all that its premises rest on
    let all = crate::reason::under(id, &entries);
    let mut used = Use::default();
    let (mut data, mut trusts): (IndexSet<String>, Vec<String>) = (IndexSet::new(), vec![]);
    for (id, e) in all.iter().filter_map(|id| entries.get_key_value(id)) {
        trusts.extend(unproved(id, e));
        trusts.extend(rule(b, e));
        if let Some(c) = &e.claim {
            used.add(Use::of(c, &b.vocabulary.terms));
            data.extend(prints::tables(&b.vocabulary, c))
        }
    }
    used.expand_derived(&b.vocabulary.measures);
    let data: Vec<String> = data.into_iter().collect();
    let print = |d: &String| known.get(d.as_str()).and_then(|d| d.print()).unwrap_or_else(|| "without a print".into());
    let recorded = || b.all.records().get(id).and_then(|r| r.result.clone()).map(|r| format!("{r} (recorded)"));
    trusts.extend(taken(b, &used.measures, &data));
    Some(Rests {
        statement: statement(id, e, &b.vocabulary),
        answer: answers.get(id).map(|a| format!("{}, {}", format!("{:?}", a.verdict).to_lowercase(), a.result)).or_else(recorded),
        measures: used.measures.into_iter().collect(),
        terms: used.terms.into_iter().collect(),
        data: data.iter().map(|d| (d.clone(), print(d))).collect(),
        trusts,
    })
}
/// All that a book takes on trust: its statements without proof, its rows, and what its measures assume.
pub fn trusts(b: &Book) -> Vec<String> {
    let entries = b.all.entries();
    let mut out: Vec<String> = entries.iter().filter_map(|(id, e)| unproved(id, e)).collect();
    out.extend(entries.values().filter_map(|e| rule(b, e)).collect::<IndexSet<_>>());
    let data: Vec<String> = b.all.datasets().keys().map(|d| (*d).to_owned()).collect();
    out.extend(taken(b, &b.vocabulary.measures.keys().cloned().collect(), &data));
    out
}
/// The claims that a book says are refuted or still open: `check` holds each to its state, so they are no error of the book.
pub fn told_open(b: &Book) -> IndexSet<String> {
    let (psefos, scenes) = (b.all.psefos(), b.all.scenes());
    let all = psefos.values().flat_map(|p| &p.verdicts).chain(scenes.values().filter_map(|s| s.verdict.as_ref()));
    all.filter(|v| matches!(v.state, VerdictState::Refuted | VerdictState::Pending)).map(|v| v.of.clone()).collect()
}
