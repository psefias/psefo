//! Blocks → the one canonical text. Reading that text gives the same blocks back.
use crate::eval::Verdict;
use crate::lexer::is_plain_name;
use crate::model::*;
use crate::rows::{Rows, keys_of, name_of, text};
use crate::typed;
use indexmap::IndexMap;
use serde_json::Value;

const KEYWORDS: &str = " defaults import section contains psefo figure shows over period universe measure each term less_than claim cited unchecked gap issue ran_at columns fills prelude covers data_as_of name from key label only size sizes key_in lacks because value ratio sum count_rows count_distinct leader_of by unit base during rounded absent partial top_by means wording computed_in source written_by of in for have and or not is to all some no most number percent points times more_than share_of higher_than lower_than equal_to change rise fall previous the lowest highest without_ties tied_with tied among one_of row meets decimals exact printed prints value_of as true false link accessed note database frozen_on table snapshot dataset rows sha256 sql storage record at engine result print signed pair unproven queried editorial book written_in after entity simple mean median percentile weighted_by total top bottom except where ";
fn keyword(s: &str) -> bool {
    !s.contains(' ') && KEYWORDS.contains(&format!(" {s} "))
}
/// The name of some data: of a dataset, or a table of things.
fn table(data: &str) -> String {
    if crate::catalogue::read(data).is_some() { data.to_owned() } else { quote(data) }
}
fn quote(s: &str) -> String {
    Value::from(s).to_string()
}
/// The day of an entry, claimed or cited.
fn day(e: &Entry) -> Option<&str> {
    e.value.as_ref().and_then(Value::as_str)
}
fn relation(r: Relation) -> &'static str {
    match r {
        Relation::Greater => "higher_than",
        Relation::Less => "lower_than",
        Relation::Equal => "equal_to",
        Relation::Different => "different_from",
    }
}
fn quotes(list: &[String]) -> String {
    list.iter().map(|s| quote(s)).collect::<Vec<_>>().join(", ")
}
fn word(s: &str) -> String {
    if is_plain_name(s) && !keyword(s) { s.into() } else { format!("`{s}`") }
}
/// A column of the data where nothing else can stand: a keyword needs no backquotes there.
fn column(s: &str) -> String {
    if is_plain_name(s) { s.into() } else { format!("`{s}`") }
}
fn cell(v: &Value) -> String {
    if let Some(x) = v.as_f64() { Num(x).to_string() } else { v.to_string() }
}
/// Digits in threes, from five digits on: 157_646_356.
fn digits(s: &str) -> String {
    let (sign, rest) = s.strip_prefix('-').map_or(("", s), |r| ("-", r));
    let (whole, tail) = rest.split_at(rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len()));
    if whole.len() < 5 || !(tail.is_empty() || tail.starts_with('.')) {
        return s.into();
    }
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push('_')
        }
        out.push(c)
    }
    format!("{sign}{out}{tail}")
}
pub(crate) fn filter(f: &Filter) -> String {
    f.iter()
        .map(|(k, v)| {
            format!(
                "{} {}",
                word(k),
                match v {
                    Value::Array(vs) => format!("one_of {}", vs.iter().map(cell).collect::<Vec<_>>().join(", ")),
                    Value::Object(o) if o.contains_key("from") && o.contains_key("to") => {
                        format!("{} to {}", cell(&o["from"]), cell(&o["to"]))
                    }
                    Value::Object(o) if o.contains_key("contains") => format!("contains {}", cell(&o["contains"])),
                    v => cell(v),
                }
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}
fn direction(d: Direction) -> &'static str {
    match d {
        Direction::Rise => "rise",
        Direction::Fall => "fall",
        Direction::Change => "change",
    }
}
fn scope(f: Option<&Filter>) -> String {
    f.map(|f| format!(" in {}", filter(f))).unwrap_or_default()
}
pub(crate) fn ordinal(n: u64) -> String {
    format!(
        "{n}{}",
        match (n % 100, n % 10) {
            (11..=13, _) => "th",
            (_, 1) => "st",
            (_, 2) => "nd",
            (_, 3) => "rd",
            _ => "th",
        }
    )
}
fn scalar(s: &Scalar) -> String {
    format!("{}{}", word(&s.measure), s.only.as_ref().map(|f| format!(" for {}", filter(f))).unwrap_or_default())
}
fn decimals(d: Option<u32>) -> String {
    d.map(|d| format!(" decimals {d}")).unwrap_or_default()
}
fn percent(unit: &str) -> &'static str {
    if unit == "%" { "%" } else { "" }
}

fn given(w: &str, s: &Option<String>) -> Option<String> {
    s.as_ref().map(|s| format!("{w} {}", quote(s)))
}
fn notes(list: &[String]) -> Vec<String> {
    list.iter().map(|n| format!("note {}", quote(n))).collect()
}
fn origin(o: &Origin) -> Vec<String> {
    let link = o
        .link
        .as_ref()
        .map(|l| format!("link {}{}", quote(l), o.accessed.as_ref().map(|d| format!(" accessed {d}")).unwrap_or_default()));
    given("source", &o.source).into_iter().chain(link).collect()
}
/// A query, kept as it is: "sql" alone and its lines below, indented by four.
fn raw_named(tag: &str, text: &Option<String>) -> Option<String> {
    text.as_ref().map(|s| {
        format!(
            "{tag}\n{}",
            s.lines().map(|l| if l.is_empty() { String::new() } else { format!("    {l}") }).collect::<Vec<_>>().join("\n")
        )
    })
}
/// The words of each language on one line: ` pt "…" en "…"`.
fn said(n: &Names) -> String {
    n.iter().map(|(lang, w)| format!(" {lang} {}", quote(w))).collect()
}
/// What a book says of itself, in the order of its first pages.
fn front_lines(f: &Front) -> Vec<String> {
    let one = |word: &str, n: &Names| (!n.is_empty()).then(|| format!("{word}{}", said(n)));
    let given = |word: &str, x: &Option<String>| x.as_ref().map(|x| format!("{word} {}", quote(x)));
    let volume = f.volume.map(|v| format!(" volume {v}")).unwrap_or_default();
    let mut out: Vec<Option<String>> = vec![one("title", &f.title), one("subtitle", &f.subtitle)];
    out.extend(f.authors.iter().map(|n| one("author", n)));
    out.extend([given("publisher", &f.publisher), one("series", &f.series).map(|s| s + &volume), one("edition", &f.edition)]);
    out.extend([f.published.as_ref().map(|d| format!("published {d}")), given("isbn", &f.isbn), one("license", &f.license)]);
    out.extend(f.credits.iter().map(|c| {
        Some(format!("credit{} names {}", said(&c.role), c.names.iter().map(|n| quote(n)).collect::<Vec<_>>().join(", ")))
    }));
    out.extend(f.colophon.iter().map(|n| one("colophon", n)));
    out.extend([one("hook", &f.hook), one("blurb", &f.blurb)]);
    out.extend(f.highlights.iter().map(|n| one("highlight", n)));
    out.extend(f.facts.iter().map(|x| Some(format!("fact{} label{}", said(&x.value), said(&x.label)))));
    out.extend([
        one("audience", &f.audience),
        one("cover", &f.cover),
        one("cover_alt", &f.cover_alt),
        given("cover_art", &f.cover_art),
        given("kind", &f.kind),
        (!f.outputs.is_empty()).then(|| format!("outputs {}", quotes(&f.outputs))),
        given("format", &f.format),
        given("style", &f.style),
        given("accent", &f.accent),
    ]);
    out.into_iter().flatten().collect()
}
fn contains(list: &[String]) -> String {
    format!("contains {}", list.iter().map(|n| word(n)).collect::<Vec<_>>().join(", "))
}
fn raw(sql: &Option<String>) -> Option<String> {
    raw_named("sql", sql)
}

/// The lines of a block of the desk, in the order of its table.
fn desk(d: &crate::desk::Desk) -> Vec<String> {
    use crate::desk::Takes;
    let value = |v: &Value, takes: Takes| match (takes, v) {
        (Takes::Text | Takes::Print, v) => format!(" {v}"),
        (Takes::Name, Value::String(s)) => format!(" {}", word(s)),
        (Takes::Day | Takes::OneOf(_), Value::String(s)) => format!(" {s}"),
        (Takes::Integer, v) => format!(" {}", digits(&v.to_string())),
        (Takes::Texts, Value::Array(a)) => format!(" {}", a.iter().map(Value::to_string).collect::<Vec<_>>().join(", ")),
        (Takes::Said, Value::Object(o)) => o.iter().map(|(l, w)| format!(" {l} {w}")).collect(),
        (Takes::Forms, Value::Object(o)) => o
            .iter()
            .map(|(l, w)| {
                let all: Vec<_> = w.as_array().into_iter().flatten().map(Value::to_string).collect();
                format!(" {l} {}", all.join(", "))
            })
            .collect(),
        _ => String::new(),
    };
    let mut out = vec![];
    for line in crate::desk::sheet(d.kind).map_or(&[][..], |s| s.lines) {
        for x in d.all(line.word) {
            let own = x.get("value").unwrap_or(&Value::Null);
            if line.takes == Takes::Code {
                out.extend(raw_named(line.word, &own.as_str().map(str::to_owned)));
                continue;
            }
            let then = line.then.iter().filter_map(|t| Some(format!(" {}{}", t.word, value(x.get(t.word)?, t.takes))));
            out.push(format!("{}{}{}", line.word, value(own, line.takes), then.collect::<String>()))
        }
    }
    out
}

struct Writer<'a> {
    v: Vocabulary,
    rows: Option<&'a dyn Rows>,
}
impl Writer<'_> {
    /// The name of an entity between quotes, when it leads back to the same key.
    fn named(&self, universe: &str, key: &Value, within: Option<&Filter>) -> Option<String> {
        let u = self.v.universes.get(universe)?;
        if let Some(id) = self.thing(u, key) {
            return Some(word(id));
        }
        let rows = self.rows?;
        let name = name_of(rows, u, key)?;
        (keys_of(rows, u, &name, within) == [key.clone()]).then(|| quote(&name))
    }
    /// The thing that a key is, when its name leads back to the same key.
    fn thing<'b>(&'b self, u: &'b Universe, key: &Value) -> Option<&'b str> {
        if u.kinds.is_empty() {
            return None;
        }
        // read without the rows, it is the name that the text has
        if let Some(name) = key.get("name").and_then(Value::as_str) {
            return typed::thing(&self.v, &u.kinds, name).map(|(id, _)| id);
        }
        let rows = self.rows?;
        let [(id, t)] = typed::named(&self.v, &u.kinds, &text(key))[..] else { return None };
        (typed::keys(rows, u, id, t) == [key.clone()]).then_some(id)
    }
    fn entity(&self, set: &Set, key: &Value) -> String {
        if key.as_str().is_some_and(|k| k.starts_with('?')) {
            return cell(key);
        }
        if let Some(u) = self.v.universes.get(&set.over) {
            if let Some(id) = self.thing(u, key) {
                return word(id);
            }
            if u.label.is_none() {
                return if key.is_number() { format!("{} {}", column(&u.key), cell(key)) } else { cell(key) };
            }
            return self.named(&set.over, key, set.scope.as_ref()).unwrap_or_else(|| format!("key {}", cell(key)));
        }
        cell(key)
    }
    fn entities(&self, set: &Set, keys: &[Value]) -> String {
        keys.iter().map(|k| self.entity(set, k)).collect::<Vec<_>>().join(", ")
    }
    fn qualifiers(&self, over: &str, scope_f: Option<&Filter>, except: &[Value], subset: &[Condition]) -> String {
        let mut out = String::new();
        if !except.is_empty() {
            let tmp = Set { over: over.to_owned(), scope: scope_f.cloned(), except: vec![], subset: vec![] };
            out += &format!(" except {}", self.entities(&tmp, except));
        }
        if !subset.is_empty() {
            let wrap = subset.len() > 1;
            out += &format!(
                " where {}",
                subset
                    .iter()
                    .map(|c| match c {
                        Condition::Or { .. } if wrap => format!("({})", self.condition(c)),
                        _ => self.condition(c),
                    })
                    .collect::<Vec<_>>()
                    .join(" and ")
            );
        }
        out
    }
    fn plain_set(&self, set: &Set) -> String {
        format!(
            "{}{}{}",
            word(&set.over),
            scope(set.scope.as_ref()),
            self.qualifiers(&set.over, set.scope.as_ref(), &set.except, &set.subset)
        )
    }
    fn set(&self, set: &Set) -> String {
        let size = if set.subset.is_empty() {
            self.v
                .universes
                .get(&set.over)
                .and_then(|u| u.expected(set.scope.as_ref()))
                .map(|n| n.saturating_sub(set.except.len() as u64))
        } else {
            None
        };
        format!("{}{}", size.map(|n| format!("{n} ")).unwrap_or_default(), self.plain_set(set))
    }
    fn written(t: &Table, w: &Written) -> String {
        let mut lines = vec![format!("  table of {}", if w.words { "words" } else { "claims" })];
        lines.extend(t.titles.iter().map(|(lang, w)| format!("    {lang} {}", quote(w))));
        if !w.labels.is_empty() {
            lines.push(format!("    labels{}", said(&w.labels)));
        }
        lines.push(format!("    columns{}", w.columns.iter().map(said).collect::<String>()));
        lines.extend(w.rows.iter().map(|r| {
            let cells = r.cells.iter().map(|c| match c {
                WrittenCell::Claim(id) => format!(" {}", word(id)),
                WrittenCell::Said(n) => said(n),
            });
            format!("    row{} {}{}", said(&r.titles), if w.words { "says" } else { "shows" }, cells.collect::<String>())
        }));
        if !t.note.is_empty() {
            lines.push(format!("    note{}", said(&t.note)))
        }
        lines.join("\n")
    }
    fn table(&self, t: &Table) -> String {
        if let Some(w) = &t.written {
            return Self::written(t, w);
        }
        let (which, by) = t.top.as_ref().map_or(("all".into(), String::new()), |t| {
            (format!("{} {}", if t.bottom { "bottom" } else { "top" }, t.n), format!(" by {}", scalar(&t.by)))
        });
        let quals = self.qualifiers(&t.over, t.scope.as_ref(), &t.except, &t.subset);
        let order =
            t.order.as_ref().map_or(String::new(), |o| format!(" order by {}{}", scalar(&o.by), if o.asc { " asc" } else { "" }));
        let set = Set { over: t.over.clone(), scope: t.scope.clone(), except: vec![], subset: vec![] };
        let form = if let Some(first) = &t.lookup {
            let first = if first.is_empty() { String::new() } else { format!(" first {}", self.entities(&set, first)) };
            format!(" as lookup{first}")
        } else if t.ranking {
            " as ranking".into()
        } else {
            String::new()
        };
        let mut lines = vec![format!("  table of {which} {}{}{quals}{by}{order}{form}", word(&t.over), scope(t.scope.as_ref()))];
        lines.extend(t.titles.iter().map(|(lang, w)| format!("    {lang} {}", quote(w))));
        lines.extend(t.columns.iter().map(|c| match &c.shows {
            Shown::Measure(s) => format!("    column {}{}{}", scalar(s), decimals(c.decimals), said(&c.titles)),
            Shown::Words(w) => format!("    words {}{}", column(w), said(&c.titles)),
        }));
        if !t.highlight.is_empty() {
            lines.push(format!("    highlight {}", self.entities(&set, &t.highlight)));
        }
        lines.extend(t.totals.iter().map(|x| {
            let quals = self.qualifiers(&t.over, x.scope.as_ref(), &x.except, &x.subset);
            format!("    with total of all {}{}{quals}{}", word(&t.over), scope(x.scope.as_ref()), said(&x.titles))
        }));
        if !t.total.is_empty() {
            lines.push(format!("    with total{}", said(&t.total)));
        }
        lines.extend(t.says.iter().map(|(w, n)| format!("    says {}{}", quote(w), said(n))));
        if !t.note.is_empty() {
            lines.push(format!("    note{}", said(&t.note)))
        }
        lines.join("\n")
    }
    fn figure(&self, f: &Figure, indent: &str) -> String {
        let over = f.over.as_ref().map(|o| format!(" over {}", column(o))).unwrap_or_default();
        let range = match (&f.from, &f.to) {
            (Some(a), Some(b)) => format!(" from {} to {}", cell(a), cell(b)),
            _ => String::new(),
        } + &match &f.drawn {
            Some(Drawn::Line) => " as line".to_owned(),
            Some(Drawn::Area) => " as area".to_owned(),
            Some(Drawn::StackedBars { normalized }) => {
                if *normalized {
                    " as stacked_bars normalized".to_owned()
                } else {
                    " as stacked_bars".to_owned()
                }
            }
            Some(Drawn::Diverging) => " as diverging".to_owned(),
            Some(Drawn::Slope) => " as slope".to_owned(),
            Some(Drawn::Box) => " as box".to_owned(),
            Some(Drawn::Waffle { columns }) => match columns {
                Some(n) => format!(" as waffle columns {n}"),
                None => " as waffle".to_owned(),
            },
            Some(Drawn::Treemap) => " as treemap".to_owned(),
            Some(Drawn::Map(name)) => format!(" as map {}", quote(name)),
            Some(Drawn::SymbolMap(name)) => format!(" as symbol_map {}", quote(name)),
            Some(Drawn::Race) => " as race".to_owned(),
            Some(Drawn::Beeswarm) => " as beeswarm".to_owned(),
            Some(Drawn::Histogram { bins }) => match bins {
                Some(n) => format!(" as histogram bins {n}"),
                None => " as histogram".to_owned(),
            },
            Some(Drawn::DotPlot) => " as dot_plot".to_owned(),
            Some(Drawn::Donut) => " as donut".to_owned(),
            Some(Drawn::Pie) => " as pie".to_owned(),
            Some(Drawn::Marimekko) => " as marimekko".to_owned(),
            Some(Drawn::Sankey) => " as sankey".to_owned(),
            Some(Drawn::BubbleMap(name)) => format!(" as bubble_map {}", quote(name)),
            Some(Drawn::SpikeMap(name)) => format!(" as spike_map {}", quote(name)),
            Some(Drawn::Horizon) => " as horizon".to_owned(),
            Some(Drawn::CalendarHeatmap) => " as calendar_heatmap".to_owned(),
            Some(Drawn::Scatter) => " as scatter".to_owned(),
            Some(Drawn::Difference) => " as difference".to_owned(),
            Some(Drawn::Ridgeline) => " as ridgeline".to_owned(),
            Some(Drawn::Pyramid) => " as pyramid".to_owned(),
            Some(Drawn::Pack) => " as pack".to_owned(),
            Some(Drawn::Partition) => " as partition".to_owned(),
            Some(Drawn::ParallelSets) => " as parallel_sets".to_owned(),
            Some(Drawn::Cartogram(name)) => format!(" as cartogram {}", quote(name)),
            Some(Drawn::Hexbin) => " as hexbin".to_owned(),
            Some(Drawn::Choropleth(name)) => format!(" as choropleth {}", quote(name)),
            None => String::new(),
        } + &if f.classes.is_empty() {
            String::new()
        } else {
            format!(" classes {}", f.classes.iter().map(|n| digits(&n.to_string())).collect::<Vec<_>>().join(", "))
        };
        let sub = format!("{indent}  ");
        let mut body: String = f.titles.iter().map(|(lang, t)| format!("\n{sub}{lang} {}", quote(t))).collect();
        if !f.highlight.is_empty() {
            body += &format!("\n{sub}highlight {}", quotes(&f.highlight));
        }
        body.extend(f.words.iter().map(|(c, n)| format!("\n{sub}words {}{}", column(c), said(n))));
        body.extend(f.says.iter().map(|(w, n)| format!("\n{sub}says {}{}", quote(w), said(n))));
        if !f.note.is_empty() {
            body += &format!("\n{sub}note{}", said(&f.note))
        }
        let shown = f.scalars().map(scalar).collect::<Vec<_>>().join(" and ");
        format!("{indent}figure shows {shown} by {}{over}{range}{body}", column(&f.by))
    }
    fn dossier(&self, d: &Dossier) -> String {
        let (which, by) = d.top.as_ref().map_or(("all".into(), String::new()), |t| {
            (format!("{} {}", if t.bottom { "bottom" } else { "top" }, t.n), format!(" by {}", scalar(&t.by)))
        });
        let quals = self.qualifiers(&d.over, d.scope.as_ref(), &d.except, &d.subset);
        let order =
            d.order.as_ref().map_or(String::new(), |o| format!(" order by {}{}", scalar(&o.by), if o.asc { " asc" } else { "" }));
        let set = Set { over: d.over.clone(), scope: d.scope.clone(), except: vec![], subset: vec![] };
        let mut lines = vec![format!("  dossier of {which} {}{}{quals}{by}{order}", word(&d.over), scope(d.scope.as_ref()))];
        lines.extend(d.titles.iter().map(|(lang, w)| format!("    {lang} {}", quote(w))));
        if !d.first.is_empty() {
            lines.push(format!("    first {}", self.entities(&set, &d.first)));
        }
        lines.extend(d.fields.iter().map(|c| match &c.shows {
            Shown::Measure(s) => format!(
                "    field {}{}{}{}",
                scalar(s),
                decimals(c.decimals),
                if c.beside.is_some() { " beside median" } else { "" },
                said(&c.titles)
            ),
            Shown::Words(w) => format!("    words {}{}", column(w), said(&c.titles)),
        }));
        lines.extend(d.figures.iter().map(|f| self.figure(f, "    ")));
        lines.extend(d.says.iter().map(|(w, n)| format!("    says {}{}", quote(w), said(n))));
        if !d.note.is_empty() {
            lines.push(format!("    note{}", said(&d.note)))
        }
        lines.join("\n")
    }
    fn quantity(&self, q: &Quantity) -> String {
        if let Some(o) = &q.over {
            let how = match &q.summary {
                None => String::new(),
                Some(Summary::Mean) => "simple mean ".into(),
                Some(Summary::Median) => "median ".into(),
                Some(Summary::Percentile(p)) => format!("percentile {p} "),
                Some(Summary::WeightedMean(w)) => format!("mean weighted_by {} of ", scalar(w)),
                Some(Summary::Highest) => "highest ".into(),
                Some(Summary::Lowest) => "lowest ".into(),
            };
            let (which, by) = q.top.as_ref().map_or(("all".into(), String::new()), |t| {
                (format!("{} {}", if t.bottom { "bottom" } else { "top" }, t.n), format!(" by {}", scalar(&t.by)))
            });
            let quals = self.qualifiers(o, q.scope.as_ref(), &q.except, &q.subset);
            return format!("{how}{} of {which} {}{}{quals}{by}", scalar(&q.scalar), word(o), scope(q.scope.as_ref()));
        }
        let at = q.at.clone().unwrap_or_default();
        // two universes may have keys with one name: the one the measure reads gives the name, not the first in the vocabulary
        let data = self.v.measures.get(&q.scalar.measure).map(|m| m.data.as_str());
        let mut universes: Vec<_> = self.v.universes.iter().collect();
        universes.sort_by_key(|(_, u)| !data.is_some_and(|d| u.data == d || u.key_in.contains_key(d)));
        for (id, u) in universes {
            let column = u.key_in(data.unwrap_or_default());
            let Some(key) = at.get(column).filter(|k| !k.is_array()) else { continue };
            let mut rest = at.clone();
            rest.shift_remove(column);
            let within: Filter = rest
                .iter()
                .filter(|(c, _)| self.rows.is_some_and(|r| r.rows(&u.data).first().is_some_and(|x| x.contains_key(*c))))
                .map(|(c, v)| (c.clone(), v.clone()))
                .collect();
            let Some(name) = self.named(id, key, Some(&within)) else { continue };
            let place = if *id == q.scalar.measure && self.v.series.contains_key(id) {
                String::new()
            } else {
                format!(" in {}", word(id))
            };
            return format!(
                "{} of {name}{place}{}",
                scalar(&q.scalar),
                if rest.is_empty() { String::new() } else { format!(", {}", filter(&rest)) }
            );
        }
        format!("{} of {}", scalar(&q.scalar), filter(&at))
    }
    fn unit(&self, measure: &str) -> &str {
        self.v.measures.get(measure).map_or("", |m| &m.unit)
    }
    fn operand(&self, o: &Operand, unit: &str) -> String {
        match o {
            Operand::Number(n) => format!("{}{}", digits(&n.to_string()), percent(unit)),
            Operand::Exact { exact } => format!("{}{}", digits(exact), percent(unit)),
            Operand::Ratio { ratio: (a, b) } => format!("{}/{}", digits(&a.to_string()), digits(&b.to_string())),
            Operand::ValueOf { number } => format!("value_of {}", word(number)),
            Operand::Quantity(q) => format!("({})", self.quantity(q)),
        }
    }
    /// Limits inside a condition always carry their sign.
    fn signed(&self, b: &Bounds, unit: &str) -> String {
        b.given().map(|(s, o)| format!("{} {}", s.mark(), self.operand(o, unit))).collect::<Vec<_>>().join(" and ")
    }
    fn bounds(&self, b: &Bounds, unit: &str) -> String {
        if let (
            Some(low @ (Operand::Number(_) | Operand::Ratio { .. })),
            Some(high @ (Operand::Number(_) | Operand::Ratio { .. })),
            2,
        ) = (&b.gte, &b.lte, b.given().count())
        {
            return format!("{} to {}", self.operand(low, unit), self.operand(high, unit));
        }
        self.signed(b, unit)
    }
    fn measured(&self, m: &Measured) -> String {
        let mut out = scalar(&m.scalar);
        if !m.bounds.is_empty() {
            out += &format!(" {}", self.signed(&m.bounds, self.unit(&m.scalar.measure)))
        }
        match &m.is {
            Some(OneOrMore::One(s)) => out += &format!(" is {}", quote(s)),
            Some(OneOrMore::More(v)) => out += &format!(" is one_of {}", quotes(v)),
            None => {}
        }
        if let Some(a) = &m.against {
            out += &format!(" is {} {}", relation(a.is), scalar(&a.scalar))
        }
        if let Some(a) = &m.among {
            out += &format!(" among {}", quote(a))
        }
        if m.tied {
            out += " tied"
        }
        out + &decimals(m.decimals)
    }
    fn condition(&self, c: &Condition) -> String {
        match c {
            Condition::Not { not } => match not.as_ref() {
                Condition::And { .. } | Condition::Or { .. } => format!("not ({})", self.condition(not)),
                _ => format!("not {}", self.condition(not)),
            },
            Condition::And { and } => {
                format!(
                    "({})",
                    and.iter()
                        .map(|c| match c {
                            Condition::Or { .. } => format!("({})", self.condition(c)),
                            _ => self.condition(c),
                        })
                        .collect::<Vec<_>>()
                        .join(" and ")
                )
            }
            Condition::Or { or } => or.iter().map(|c| self.condition(c)).collect::<Vec<_>>().join(" or "),
            Condition::Term { term } => format!("meets {}", word(term)),
            Condition::Row { row } => {
                format!("some row ({})", row.iter().map(|m| self.measured(m)).collect::<Vec<_>>().join(" and "))
            }
            Condition::Previous { direction: dir, scalar: s, previous, bounds, percent: pct, decimals: d } => {
                format!(
                    "{} in {} from the previous {} {}{}",
                    direction(*dir),
                    scalar(s),
                    column(previous),
                    self.signed(bounds, if *pct { "%" } else { "" }),
                    decimals(*d)
                )
            }
            Condition::Change { from, to, bounds, decimals: d } => {
                format!("change from {} to {} {}{}", scalar(from), scalar(to), self.signed(bounds, ""), decimals(*d))
            }
            Condition::Measured(m) => self.measured(m),
        }
    }
    fn lines_of(&self, first: &str, conditions: &[Condition]) -> Vec<String> {
        let wrap = conditions.len() > 1;
        conditions
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let body = match c {
                    Condition::Or { .. } if wrap => format!("({})", self.condition(c)),
                    _ => self.condition(c),
                };
                format!("{} {body}", if i == 0 { first } else { "  and" })
            })
            .collect()
    }

    fn printed(e: &Entry, unit: &str) -> Option<String> {
        if let (Some(_), Some(name)) = (&e.query, e.value.as_ref().and_then(|v| v.as_str())) {
            return Some(quote(name));
        }
        let u = percent(unit);
        if let Some(ex) = &e.exact {
            let Some(d) = e.decimals else { return Some(format!("{}{u} exact", digits(ex))) };
            let frac_digits = ex.split_once('.').map_or(0, |(_, f)| f.len() as u32);
            return Some(if frac_digits == d { format!("{}{u}", digits(ex)) } else { format!("{}{u} decimals {d}", digits(ex)) });
        }
        if e.claim.is_some() && crate::ask::open(e) == Some(crate::ask::Open::Value) {
            return Some(format!("?{u}{}", decimals(e.decimals)));
        }
        let v = e.number()?;
        let Some(d) = e.decimals else { return Some(format!("{}{u} exact", digits(&Num(v).to_string()))) };
        let fixed = format!("{v:.*}", d as usize);
        Some(if fixed.parse() == Ok(v) {
            format!("{}{u}", digits(&fixed))
        } else {
            format!("{}{u} decimals {d}", digits(&Num(v).to_string()))
        })
    }
    /// The printed number, the limits, or both: "381_076 and > 380_000".
    fn stated(&self, e: &Entry, is: Option<&Bounds>, unit: &str) -> String {
        Self::printed(e, unit).into_iter().chain(is.map(|b| self.bounds(b, unit))).collect::<Vec<_>>().join(" and ")
    }
    /// The lines of a statement, and whether they hold the printed number.
    fn statement(&self, e: &Entry, claim: &Claim) -> (Vec<String>, bool) {
        let have = |c: &[Condition]| self.lines_of("have", c);
        match claim {
            Claim::Value { of, .. } if e.kind == Kind::Date => {
                (vec![self.quantity(of), format!("is {}", day(e).unwrap_or_default())], true)
            }
            Claim::Value { of, text: Some(t), .. } => (
                vec![
                    self.quantity(of),
                    match t {
                        OneOrMore::One(s) => format!("is {}", quote(s)),
                        OneOrMore::More(v) => format!("is tied {}", quotes(v)),
                    },
                ],
                false,
            ),
            Claim::Value { of, is, .. } => {
                (vec![self.quantity(of), format!("is {}", self.stated(e, is.as_ref(), self.unit(&of.scalar.measure)))], true)
            }
            Claim::Count { set, conditions, unit, is } => {
                let part = *unit == Some(CountAs::Percent);
                let sign = if part { "%" } else { "" };
                let mut out = vec![match Self::printed(e, sign) {
                    Some(p) if conditions.is_empty() && !part => format!("{p} {}", self.plain_set(set)),
                    Some(p) => format!("{p} of {}", self.set(set)),
                    None => format!("{} of {}", if part { "percent" } else { "number" }, self.set(set)),
                }];
                out.extend(have(conditions));
                if let Some(b) = is {
                    out.push(format!("is {}", self.bounds(b, sign)))
                }
                if *unit == Some(CountAs::Number) {
                    out.push("as number".into())
                }
                (out, true)
            }
            Claim::Every { set, conditions } => ([vec![format!("all {}", self.set(set))], have(conditions)].concat(), false),
            Claim::Some { set, conditions } => {
                ([vec![format!("some {}", self.plain_set(set))], have(conditions)].concat(), false)
            }
            Claim::None { set, conditions } => ([vec![format!("no {}", self.plain_set(set))], have(conditions)].concat(), false),
            Claim::Most { set, conditions } => {
                ([vec![format!("most {}", self.plain_set(set))], have(conditions)].concat(), false)
            }
            Claim::Only { set, conditions, who } => (
                [
                    vec![
                        format!("only {}", if who.is_empty() { "?".into() } else { self.entities(set, who) }),
                        format!("of {}", self.set(set)),
                    ],
                    have(conditions),
                ]
                .concat(),
                false,
            ),
            Claim::Rank { set, by, order, who, position, ties, decimals: d } => {
                let by = match by {
                    By::Change { from, to } => format!("change from {} to {}", scalar(from), scalar(to)),
                    By::Value(s) => scalar(s),
                };
                let ties = if who.is_null() || *position == 0 {
                    None
                } else if ties.is_empty() {
                    Some("without_ties".into())
                } else {
                    Some(format!("tied_with {}", self.entities(set, ties)))
                };
                let lines = [
                    format!(
                        "{} is {} {}",
                        if who.is_null() { "?".into() } else { self.entity(set, who) },
                        if *position == 0 { "?".into() } else { ordinal(*position) },
                        if *order == Order::Highest { "highest" } else { "lowest" }
                    ),
                    format!("of {}", self.set(set)),
                    format!("by {by}{}", decimals(*d)),
                ];
                (lines.into_iter().chain(ties).collect(), false)
            }
            Claim::Compare { left, right, is, decimals: d } => (
                vec![self.quantity(left), format!("is {}", relation(*is)), self.quantity(right)]
                    .into_iter()
                    .chain(d.map(|d| format!("decimals {d}")))
                    .collect(),
                false,
            ),
            Claim::Change { from, to, unit, direction: d, is } => {
                let (name, sign) = match unit {
                    ChangeAs::Points => ("points", ""),
                    ChangeAs::Percent => ("percent", "%"),
                    ChangeAs::Times => ("times", ""),
                };
                (
                    vec![
                        format!("{} in {name}", direction(d.unwrap_or(Direction::Change))),
                        format!("from {}", self.quantity(from)),
                        format!("to {}", self.quantity(to)),
                        format!("is {}", self.stated(e, is.as_ref(), sign)),
                    ],
                    true,
                )
            }
            Claim::Times { left, right, is } => {
                (vec![self.quantity(left), format!("is {} times", self.stated(e, is.as_ref(), "")), self.quantity(right)], true)
            }
            Claim::Difference { left, right, less, unit, is } => (
                vec![
                    self.quantity(left),
                    format!(
                        "is {} {}",
                        self.stated(e, is.as_ref(), if *unit == Some(CountAs::Percent) { "%" } else { "" }),
                        if *less { "less_than" } else { "more_than" }
                    ),
                    self.quantity(right),
                ],
                true,
            ),
            Claim::Share { part, whole, is } => (
                vec![self.quantity(part), format!("is {} share_of", self.stated(e, is.as_ref(), "%")), self.quantity(whole)],
                true,
            ),
            Claim::Movement { movement: m, unit, is } => {
                let (sign, tail) = match unit {
                    MoveUnit::Percent => ("%", ""),
                    MoveUnit::Points => ("", " points"),
                    MoveUnit::Units => ("", ""),
                };
                (
                    vec![
                        format!("{} in {}", direction(m.direction), scalar(&m.scalar)),
                        format!("from {} to {}", filter(&m.from), filter(&m.to)),
                        format!("is {}{tail}", self.stated(e, is.as_ref(), sign)),
                    ],
                    true,
                )
            }
            Claim::CompareMovements { left, right, is, decimals: d } => (
                vec![
                    format!("{} in {}", direction(left.direction), scalar(&left.scalar)),
                    format!("from {} to {}", filter(&left.from), filter(&left.to)),
                    format!("is {}", relation(*is)),
                    format!("{} in {}", direction(right.direction), scalar(&right.scalar)),
                    format!("from {} to {}", filter(&right.from), filter(&right.to)),
                ]
                .into_iter()
                .chain(d.map(|d| format!("decimals {d}")))
                .collect(),
                false,
            ),
            Claim::Quote { text, doc, text_sha256, normalize, offset, said_by, on, translated } => {
                let mut out = vec![
                    format!("quote {}", quote(text)),
                    format!("in {}", quote(doc)),
                    format!("text_sha256 {}", quote(text_sha256)),
                ];
                if *normalize {
                    out.push("normalize".into());
                }
                if let Some(o) = offset {
                    out.push(format!("offset {o}"));
                }
                out.extend(said_by.as_ref().map(|s| format!("said_by {}", quote(s))));
                out.extend(on.as_ref().map(|d| format!("on {d}")));
                if !translated.is_empty() {
                    out.push(format!("translated{}", said(translated)))
                }
                (out, false)
            }
            Claim::Absence { target, searches, reason } => {
                let mut out = vec![format!("absence {}", quote(target))];
                for s in searches {
                    let in_part = s.doc.as_ref().map(|d| format!(" in {}", quote(d))).unwrap_or_default();
                    out.push(format!(
                        "searched {} url {} sha256 {} at {}{in_part}",
                        quote(&s.query),
                        quote(&s.url),
                        quote(&s.sha256),
                        s.at
                    ));
                }
                if let Some(r) = reason {
                    out.push(format!("reason {}", quote(r)));
                }
                (out, false)
            }
            Claim::Reference { citation, doi, url, snapshot_sha256, accessed, doc } => {
                let mut out = vec![format!("reference {}", quote(citation))];
                if let Some(d) = doi {
                    out.push(format!("doi {}", quote(d)));
                }
                if let Some(u) = url {
                    out.push(format!("url {}", quote(u)));
                }
                out.push(format!("snapshot_sha256 {}", quote(snapshot_sha256)));
                if let Some(a) = accessed {
                    out.push(format!("accessed {a}"));
                }
                if let Some(d) = doc {
                    out.push(format!("in {}", quote(d)));
                }
                (out, false)
            }
            Claim::Adjudication { subject, coders, verdicts, decision, adjudicator, at, agreed, total, min_agreement } => {
                let mut out = vec![format!("adjudication {}", quote(subject)), format!("coders {}", quotes(coders))];
                if !verdicts.is_empty() {
                    out.push(format!("verdicts {}", quotes(verdicts)));
                }
                out.push(format!("decision {}", quote(decision)));
                if let Some(b) = adjudicator {
                    out.push(format!("by {}", quote(b)));
                }
                if let Some(a) = at {
                    out.push(format!("at {a}"));
                }
                if let (Some(a), Some(t)) = (agreed, total) {
                    out.push(format!("agreed {a} of {t}"));
                }
                if let Some(m) = min_agreement {
                    out.push(format!("min_agreement {m}%"));
                }
                (out, false)
            }
        }
    }

    fn body(&self, body: &Body) -> Vec<String> {
        let labels = |n: &Names| n.iter().map(|(l, s)| format!("name {} {}", word(l), quote(s))).collect::<Vec<_>>();
        let rows = |data: &str, joins: &[Join], only: &Option<Filter>| {
            std::iter::once(format!("from {}", table(data)))
                .chain(joins.iter().map(|j| {
                    let p = if j.prefix.is_empty() { String::new() } else { format!(" prefix {}", quote(&j.prefix)) };
                    format!("join {} on {} = {}{p}", table(&j.table), column(&j.on_left), column(&j.on_right))
                }))
                .chain(only.as_ref().map(|f| format!("only {}", filter(f))))
                .collect::<Vec<_>>()
        };
        match body {
            Body::Defaults { source, by } => given("source", source).into_iter().chain(given("written_by", by)).collect(),
            Body::Named(n) => vec![quotes(n)],
            Body::Import { .. } | Body::Package(_) => vec![],
            Body::Index(all) => {
                let why =
                    |r: &Release| r.withdrawn.as_ref().map(|w| format!(" withdrawn because {}", quote(w))).unwrap_or_default();
                all.iter().map(|(v, r)| format!("version {} sha256 {}{}", quote(v), quote(&r.sha256), why(r))).collect()
            }
            Body::Manifest(m) => {
                let mut out = vec![format!("version {}", quote(&m.version))];
                if !m.about.is_empty() {
                    out.push(format!("about{}", said(&m.about)))
                }
                out.extend(m.needs.iter().map(|(name, v)| format!("needs {} {}", word(name), quote(v))));
                out
            }
            Body::Kind(k) => {
                let mut out = vec![format!("name{}", said(&k.name))];
                out.extend(k.short.as_ref().map(|s| match s {
                    Short::One(s) => format!("short {}", quote(s)),
                    Short::Each(n) => format!("short{}", said(n)),
                }));
                if !k.number.is_empty() {
                    out.push(format!("number{}", said(&k.number)))
                }
                if !k.of.is_empty() {
                    out.push(format!("of{}", said(&k.of)))
                }
                if !k.also.is_empty() {
                    out.push(format!("also {}", quotes(&k.also)))
                }
                out
            }
            Body::Pronunciation(p) => {
                let mut out = vec![format!("say{}", said(&p.say))];
                if !p.also.is_empty() {
                    out.push(format!("also {}", quotes(&p.also)))
                }
                out.push(p.by.as_ref().map_or("proposed".into(), |b| format!("by {}", word(b))));
                out.push(format!("because {}", quote(&p.because)));
                out
            }
            Body::Relation(r) => {
                let list = |k: &[String]| k.iter().map(|k| word(k)).collect::<Vec<_>>().join(", ");
                let mut out = vec![format!("from {} to {}", list(&r.from), list(&r.to)), format!("says{}", said(&r.says))];
                out.extend(r.inverse.as_ref().map(|i| format!("inverse {}{}", word(&i.name), said(&i.says))));
                let rules = [(r.symmetric, "symmetric"), (r.one_at_a_time, "one_at_a_time"), (r.no_cycle, "no_cycle")];
                out.extend(rules.into_iter().filter(|(is, _)| *is).map(|(_, w)| w.to_owned()));
                out
            }
            Body::Rule(r) => {
                let mut out: Vec<String> = vec![];
                for n in &r.when {
                    let e = match n {
                        Needed::Concluded { by, with } => {
                            let with = with.iter().map(|(k, x)| format!("{} {}", column(k), cell(x))).collect::<Vec<_>>();
                            out.push(format!("when by {} {}", word(by), with.join(", ")));
                            continue;
                        }
                        Needed::Claim(e) => e,
                    };
                    let Some(c) = &e.claim else { continue };
                    let mut lines = self.statement(e, c).0.into_iter();
                    out.extend(lines.next().map(|l| format!("when {l}")));
                    out.extend(lines.map(|l| format!("  {l}")))
                }
                out.push(format!("says{}", said(&r.says)));
                out.push(format!("because {}", quote(&r.because)));
                out
            }
            Body::Thing(t) => {
                let also = (!t.also.is_empty()).then(|| format!("also {}", quotes(&t.also)));
                let end = |e: &String| if is_plain_name(e) { word(e) } else { quote(e) };
                // the things of which one thing is said are in one line
                let ties = t.relations.iter().flat_map(|(r, ends)| {
                    ends.chunk_by(|a, b| a.tie == b.tie).flat_map(move |all| {
                        let mut line = format!("{} {}", word(r), all.iter().map(|e| end(&e.to)).collect::<Vec<_>>().join(", "));
                        let mut below = vec![];
                        if let Some(tie) = &all[0].tie {
                            line.extend(tie.role.iter().map(|x| format!(" as {}", quote(x))));
                            line.extend(tie.from.iter().map(|d| format!(" from {d}")));
                            line.extend(tie.until.iter().map(|d| format!(" until {d}")));
                            below.extend(origin(&tie.origin).into_iter().chain(notes(&tie.notes)).map(|l| format!("  {l}")))
                        }
                        std::iter::once(line).chain(below)
                    })
                });
                let book = t.book.as_ref().map(|b| format!("book {}", word(b)));
                // one time is two lines, as it always was; of many, each has its line
                let days = |(from, until): (Option<&str>, Option<&str>)| {
                    [from.map(|d| format!("from {d}")), until.map(|d| format!("until {d}"))].into_iter().flatten()
                };
                let lives: Vec<String> = match &t.again[..] {
                    [] => t.lives().flat_map(days).collect(),
                    _ => t.lives().map(|l| days(l).collect::<Vec<_>>().join(" ")).collect(),
                };
                let deprecated = t.deprecated.as_ref().map(|d| {
                    let instead = d.instead.as_ref().map(|i| format!("use {} ", word(i))).unwrap_or_default();
                    format!("deprecated {instead}because {}", quote(&d.because))
                });
                let full = (!t.full.is_empty()).then(|| format!("full{}", said(&t.full)));
                let before = (!t.before.is_empty()).then(|| format!("of{}", said(&t.before)));
                let lines = full
                    .into_iter()
                    .chain(before)
                    .chain(also)
                    .chain(origin(&t.origin))
                    .chain(book)
                    .chain(lives)
                    .chain(deprecated);
                let images = t.images.iter().map(|i| {
                    let shows = if i.shows.is_empty() { String::new() } else { format!(" shows{}", said(&i.shows)) };
                    let (credit, license) = (quote(&i.credit), quote(&i.license));
                    format!("image {} credit {credit} license {license} sha256 {}{shows}", quote(&i.address), quote(&i.sha256))
                });
                lines.chain(notes(&t.notes)).chain(images).chain(ties).collect()
            }
            Body::Series(s) => {
                let unit = match s.unit_names.values().next() {
                    Some(first) if *first == s.unit => format!("unit{}", said(&s.unit_names)),
                    _ => format!("unit {}{}", quote(&s.unit), said(&s.unit_names)),
                };
                let mut out = vec![unit];
                out.extend(given("base", &s.base));
                out.push(format!("each {}", s.each));
                out.extend(origin(&s.origin));
                out.extend(notes(&s.notes));
                out.extend((!s.name.is_empty()).then(|| format!("name{}", said(&s.name))));
                for (thing, all) in &s.points {
                    out.push(String::new());
                    out.push(word(thing));
                    for (date, p) in all {
                        let n = Entry {
                            value: Some(serde_json::json!(p.value)),
                            exact: p.exact.clone(),
                            decimals: p.decimals,
                            ..Entry::default()
                        };
                        out.push(format!("  {date} {}", Self::printed(&n, "").unwrap_or_default()));
                        out.extend(origin(&p.origin).into_iter().chain(notes(&p.notes)).map(|l| format!("    {l}")))
                    }
                }
                out
            }
            Body::Video(v) => {
                let mut out = vec![format!("written_in {}", word(&v.written_in)), format!("format {}", quote(&v.format))];
                if v.fps != 30 {
                    out.push(format!("fps {}", v.fps));
                }
                if !v.title.is_empty() {
                    out.push(format!("title{}", said(&v.title)));
                }
                if let Some(st) = &v.style {
                    out.push(format!("style {}", quote(st)));
                }
                if let Some(ac) = &v.accent {
                    out.push(format!("accent {}", quote(ac)));
                }
                if let Some(bk) = &v.book {
                    let mut line = format!("book {}", word(&bk.book));
                    if let Some(c) = &bk.cover {
                        line += &format!(" cover {}", quote(c));
                    }
                    if let Some(r) = &bk.ratio {
                        line += &format!(" ratio {r}");
                    }
                    out.push(line);
                }
                if let Some(nar) = &v.narration {
                    let line = match nar {
                        VideoNarration::None { wpm, min } => {
                            let mut s = "narration none".to_owned();
                            if let Some(w) = wpm {
                                s += &format!(" wpm {w}");
                            }
                            if let Some(m) = min {
                                s += &format!(" min {m}");
                            }
                            s
                        }
                        VideoNarration::Voice { provider, model, voice, pace, style } => {
                            let mut s = format!(
                                "narration voice provider {} model {} voice {} pace {pace}",
                                quote(provider),
                                quote(model),
                                quote(voice)
                            );
                            if let Some(st) = style {
                                s += &format!(" style {}", quote(st));
                            }
                            s
                        }
                    };
                    out.push(line);
                }
                if !v.contains.is_empty() {
                    out.push(format!("contains {}", v.contains.iter().map(|s| word(s)).collect::<Vec<_>>().join(", ")));
                }
                out
            }
            Body::Scene(_) => vec![],
            Body::Section(s) => {
                let mut out: Vec<_> = s.titles.iter().map(|(l, t)| format!("{l} {}", quote(t))).collect();
                if !s.question.is_empty() {
                    out.push(format!(
                        "question{}",
                        s.question.iter().map(|(l, t)| format!(" {l} {}", quote(t))).collect::<String>()
                    ))
                }
                out.push(contains(&s.contains));
                out
            }
            Body::Part(p) => p.titles.iter().map(|(l, t)| format!("{l} {}", quote(t))).chain([contains(&p.contains)]).collect(),
            Body::Psefo(_) => vec![],
            Body::Period(p) => std::iter::once(format!("covers {}", p.covers.replace('/', " to ")))
                .chain(p.data_as_of.as_ref().map(|d| format!("data_as_of {d}")))
                .chain(labels(&p.name))
                .collect(),
            Body::Universe(u) => {
                let mut out = rows(&u.data, &u.joins, &u.only);
                let kinds = if u.kinds.is_empty() {
                    String::new()
                } else {
                    format!(" of {}", u.kinds.iter().map(|k| word(k)).collect::<Vec<_>>().join(", "))
                };
                out.push(format!("key {}{kinds}", column(&u.key)));
                out.extend(u.label.as_ref().map(|l| format!("label {}", column(l))));
                out.push(format!("size {}", u.size));
                out.extend(u.sizes.iter().map(|(c, s)| {
                    format!(
                        "sizes {} {}",
                        word(c),
                        s.iter().map(|(v, n)| format!("{} {n}", quote(v))).collect::<Vec<_>>().join(", ")
                    )
                }));
                out.extend(u.key_in.iter().map(|(d, c)| format!("key_in {} {}", table(d), column(c))));
                out.extend(u.lacks.iter().map(|l| {
                    format!("lacks {} {}{} because {}", cell(&l.key), quote(&l.name), scope(l.scope.as_ref()), quote(&l.because))
                }));
                out.extend(labels(&u.name));
                out
            }
            Body::Measure(m) => {
                if let Some(d) = &m.derived {
                    let part = |p: &DerivedPart| {
                        let over = p.over.as_ref().map(|(n, c)| format!(" over {n} {}", column(c))).unwrap_or_default();
                        format!("{}{over}", scalar(&p.scalar))
                    };
                    let op = match d.op {
                        DerivedOp::ShareOf => "share_of",
                        DerivedOp::Ratio => "/",
                        DerivedOp::Minus => "-",
                        DerivedOp::Plus => "+",
                    };
                    let mut out = vec![
                        format!("is {} {op} {}", part(&d.left), part(&d.right)),
                        format!("unit {}{}", quote(&m.unit), said(&m.unit_names)),
                    ];
                    out.extend(given("base", &m.base));
                    out.extend(labels(&m.name));
                    return out;
                }
                let columns = |c: &Columns| match c {
                    Columns::One(c) => column(c),
                    Columns::Sum(cs) => format!("({})", cs.iter().map(|c| column(c)).collect::<Vec<_>>().join(" + ")),
                };
                let mut out = rows(&m.data, &m.joins, &m.only);
                out.push(if let Some(c) = &m.column {
                    format!("value {}", column(c))
                } else if let Some((a, b)) = &m.ratio {
                    format!("ratio {} / {}", columns(a), columns(b))
                } else if let Some(c) = &m.sum {
                    format!("sum {}", column(c))
                } else if let Some(c) = &m.distinct {
                    format!("count_distinct {}", column(c))
                } else if let Some(l) = &m.leader {
                    format!("leader_of {} by {}", column(&l.of), column(&l.by))
                } else {
                    "count_rows".into()
                });
                out.push(format!("unit {}{}", quote(&m.unit), said(&m.unit_names)));
                out.extend(given("base", &m.base));
                out.push(match &m.period {
                    When::Named(p) => format!("during {}", word(p)),
                    When::Each { each } => format!("during each {}", column(each)),
                });
                out.extend(m.rounded.map(|d| format!("rounded {d}")));
                out.extend(m.absent.as_ref().map(|a| format!("absent is 0 because {}", quote(&a.because))));
                out.extend(m.partial.as_ref().map(|p| {
                    format!(
                        "partial because {}{}",
                        quote(&p.because),
                        p.top_by.as_ref().map(|c| format!(" top_by {}", column(c))).unwrap_or_default()
                    )
                }));
                out.extend(labels(&m.name));
                out
            }
            Body::Term(t) => {
                let mut out = self.lines_of("means", &t.conditions);
                out.extend(labels(&t.name));
                out.extend(t.wording.iter().map(|(l, w)| format!("wording {} {}", word(l), quotes(w))));
                out.extend(given("computed_in", &t.computed_in));
                out
            }
            Body::Database(l) => std::iter::once(format!("frozen_on {}", l.frozen_on))
                .chain(l.tables.iter().map(|(t, s)| format!("table {} snapshot {}", word(t), quote(s))))
                .chain(raw(&l.sql))
                .collect(),
            Body::Source(s) => {
                vec![format!("kind {}", word(&s.kind)), format!("address {}", quote(&s.address))]
            }
            Body::Dataset(d) => {
                let mut out = origin(&d.origin);
                out.extend(given("storage", &d.storage));
                out.extend(given("database", &d.database));
                out.extend(d.from.iter().map(|s| format!("from {}", word(s))));
                out.push(format!("rows {}", d.rows));
                out.extend(given("sha256", &d.sha256));
                out.extend(given("rows_sha256", &d.rows_sha256));
                out.extend(d.made_by.iter().map(|s| format!("made_by {}", word(s))));
                out.extend(d.reads.iter().map(|r| {
                    format!(
                        "reads {}{}",
                        quote(&r.name),
                        r.print.as_ref().map(|p| format!(" print {}", quote(p))).unwrap_or_default()
                    )
                }));
                out.extend(d.reach.iter().map(|r| match r {
                    Reach::Latest(c) => format!("latest {}", column(c)),
                    Reach::Fixed(why) => format!("fixed because {}", quote(why)),
                }));
                out.extend(d.controls.iter().map(|c| {
                    let only = c.only.as_ref().map(|f| format!(" for {}", filter(f))).unwrap_or_default();
                    let (kind, states) = match &c.states {
                        Published::Total { is, within } => {
                            let within = within.as_ref().map(|t| {
                                let sign = if t.percent { "%" } else { "" };
                                format!(" within {}{sign} because {}", digits(&t.value.to_string()), quote(&t.because))
                            });
                            ("total", format!("is {}{}", digits(&is.to_string()), within.unwrap_or_default()))
                        }
                        Published::Every { every, .. } => ("every", self.signed(every, "")),
                    };
                    let per = match &c.states {
                        Published::Every { per: Some(p), .. } => format!(" / {}", column(p)),
                        _ => String::new(),
                    };
                    format!("control {kind} {}{per}{only} {states}\n    {}", column(&c.column), origin(&c.origin).join(" "))
                }));
                out.extend(d.public.iter().map(|p| {
                    let table = p.table.as_ref().map(|t| format!("\n    table {}", quote(t))).unwrap_or_default();
                    format!(
                        "public\n    institution{}\n    survey{}\n    covers {}{table}",
                        said(&p.institution),
                        said(&p.survey),
                        p.covers.replace('/', " to ")
                    )
                }));
                out.extend(notes(&d.notes));
                out.extend(given("collection", &d.collection));
                out.extend(given("rule", &d.rule));
                if let Some(q) = &d.query {
                    if q.contains('\n')
                        && !q.trim().is_empty()
                        && !q.ends_with('\n')
                        && !q.lines().last().is_some_and(|l| l.trim().is_empty())
                    {
                        out.extend(raw_named("query", &d.query));
                    } else {
                        out.push(format!("query {}", quote(q)));
                    }
                }
                out.extend(raw(&d.sql));
                out
            }
            Body::Desk(d) => desk(d),
            Body::Record(r) => {
                let verdict = match r.verdict {
                    Verdict::True => "true",
                    Verdict::False => "false",
                    Verdict::Unproven => "unproven",
                };
                let mut out = vec![format!("{verdict} at {} engine {}", r.at, quote(&r.engine))];
                out.extend(given("result", &r.result));
                out.extend(given("note", &r.note));
                out.extend(given("database", &r.database));
                out.extend(r.prints.iter().map(|(k, p)| format!("print {k} {}", quote(p))));
                out.extend(r.entities.iter().flat_map(|(u, names)| {
                    names.iter().map(move |(n, k)| format!("entity {} in {} key {}", quote(n), word(u), cell(k)))
                }));
                out.extend(
                    r.signatures
                        .iter()
                        .map(|(l, s)| format!("signed {} by {} at {} pair {}", word(l), quote(&s.by), s.at, quote(&s.pair))),
                );
                out
            }
            Body::Book { original, front, contains: list } => {
                let mut out = vec![format!("written_in {}", word(original))];
                out.extend((!list.is_empty()).then(|| contains(list)));
                out.extend(front_lines(front));
                out
            }
            Body::Prelude { sql } => raw(&Some(sql.clone())).into_iter().collect(),
            Body::Entry(e) if e.query.is_some() || e.editorial => {
                let mut out: Vec<String> = given("label", &e.label)
                    .into_iter()
                    .chain(given("unit", &e.unit))
                    .chain(given("base", &e.base))
                    .chain(given("during", &e.period))
                    .chain(origin(&e.origin))
                    .chain(given("written_by", &e.by))
                    .chain(e.ran_at.as_ref().map(|t| format!("ran_at {t}")))
                    .chain(notes(&e.notes))
                    .chain((!e.columns.is_empty()).then(|| format!("columns {}", quotes(&e.columns))))
                    .chain((!e.fills.is_empty()).then(|| format!("fills {}", quotes(&e.fills))))
                    .chain(given("after", &e.prelude))
                    .collect();
                out.extend(raw(&e.query));
                out.extend(e.rows.as_ref().map(|rows| {
                    let lines: Vec<String> = rows.iter().map(|r| format!("    {}", Value::from(r.clone()))).collect();
                    format!("rows\n{}", lines.join("\n"))
                }));
                out
            }
            Body::Entry(e) if e.kind == Kind::Gap => {
                given("issue", &e.issue).into_iter().chain(given("written_by", &e.by)).chain(notes(&e.notes)).collect()
            }
            Body::Ask(Question::Places { set, by, order, from, to, decimals, with }) => {
                let who = Claim::Rank {
                    set: set.clone(),
                    by: by.clone(),
                    order: *order,
                    who: Value::Null,
                    position: *from,
                    ties: vec![],
                    decimals: *decimals,
                };
                let mut out = self.statement(&Entry::default(), &who).0;
                let order = if *order == Order::Lowest { "lowest" } else { "highest" };
                out[0] = format!("? are {} to {} {order}", ordinal(*from), ordinal(*to));
                if !with.is_empty() {
                    out.push(format!("with {}", with.iter().map(scalar).collect::<Vec<_>>().join(" and ")))
                }
                out
            }
            Body::Ask(Question::Each { scalars, set, decimals: d }) => vec![
                format!("{} of each {}", scalars.iter().map(scalar).collect::<Vec<_>>().join(" and "), self.plain_set(set)),
                format!("is ?{}{}", if let [s] = &scalars[..] { percent(self.unit(&s.measure)) } else { "" }, decimals(*d)),
            ],
            Body::Entry(e) | Body::Ask(Question::One(e)) => {
                let Some(claim) = &e.claim else {
                    let names = |w: &str, l: &[String]| {
                        (!l.is_empty()).then(|| format!("{w} {}", l.iter().map(|x| word(x)).collect::<Vec<_>>().join(", ")))
                    };
                    return origin(&e.origin)
                        .into_iter()
                        .chain(e.rule.iter().map(|r| format!("by {}", word(r))))
                        .chain(names("from", &e.premises))
                        .chain(names("unless", &e.unless))
                        .chain(e.proved_in.iter().map(|p| format!("proved_in {} claim {}", word(&p.book), word(&p.claim))))
                        .chain(given("because", &e.reason))
                        .chain(notes(&e.notes))
                        .collect();
                };
                let (mut out, shown) = self.statement(e, claim);
                if !shown {
                    out.extend(Self::printed(e, "").map(|p| format!("printed {p}")))
                }
                if e.kind != Kind::Date {
                    out.extend(e.value.as_ref().and_then(Value::as_str).map(|s| format!("prints {}", quote(s))))
                }
                out.extend(origin(&e.origin));
                out.extend(given("written_by", &e.by));
                out.extend(notes(&e.notes));
                out
            }
        }
    }
    fn block(&self, b: &Block) -> String {
        if let Body::Psefo(p) = &b.body {
            let mut parts = vec![format!("psefo {}", word(&b.id))];
            if !p.titles.is_empty() {
                parts.push(format!("  title{}", said(&p.titles)))
            }
            for (id, e) in &p.entries {
                let mut sub = Block {
                    id: id.clone(),
                    body: Body::Entry(e.clone()),
                    comments: vec![],
                    line: 0,
                    written: None,
                    entities: IndexMap::new(),
                    inside: IndexMap::new(),
                };
                // Keep concise movement claims inside passages on one clean indented line.
                let rendered = if let Some(Claim::Movement { .. }) = &e.claim
                    && e.origin.source.is_none()
                    && e.by.is_none()
                    && e.notes.is_empty()
                {
                    let (lines, _) = self.statement(e, e.claim.as_ref().unwrap());
                    format!("  claim {}\n    {}", word(id), lines.join(" "))
                } else {
                    sub.comments.clear();
                    self.block(&sub)
                        .lines()
                        .map(|l| if l.is_empty() { String::new() } else { format!("  {l}") })
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                parts.push(rendered);
            }
            for f in &p.figures {
                parts.push(self.figure(f, "  "));
            }
            for t in &p.tables {
                parts.push(self.table(t));
            }
            for p in &p.panels {
                let titles = p.titles.iter().map(|(lang, t)| format!("\n    {lang} {}", quote(t)));
                let shows = p.shows.iter().map(|(id, n)| format!("\n    shows {}{}", word(id), said(n)));
                let note = (!p.note.is_empty()).then(|| format!("\n    note{}", said(&p.note)));
                parts.push(format!("  panel{}", titles.chain(shows).chain(note).collect::<String>()));
            }
            for pr in &p.promises {
                let mut lines = vec![
                    "  promise".to_owned(),
                    format!("    norm{}", said(&pr.norm)),
                    format!("    text{}", said(&pr.text)),
                    format!("    scope{}", said(&pr.scope)),
                ];
                if let Some(urn) = &pr.urn {
                    lines.push(format!("    urn {}", quote(urn)));
                }
                parts.push(lines.join("\n"));
            }
            for v in &p.verdicts {
                let mut lines = vec![
                    "  verdict".to_owned(),
                    format!("    statement{}", said(&v.statement)),
                    format!("    of {}", word(&v.of)),
                    format!("    state {}", v.state.word()),
                ];
                if !v.detail.is_empty() {
                    lines.push(format!("    detail{}", said(&v.detail)));
                }
                if !v.rule.is_empty() {
                    lines.push(format!("    rule{}", said(&v.rule)));
                }
                if let Some(d) = &v.delta {
                    lines.push(format!("    delta {}", word(d)));
                }
                parts.push(lines.join("\n"));
            }
            for l in &p.limits {
                let mut lines = vec![format!("  limits{}", if l.steps { " as steps" } else { "" })];
                lines.extend(l.titles.iter().map(|(lang, t)| format!("    {lang} {}", quote(t))));
                if !l.badge.is_empty() {
                    lines.push(format!("    badge{}", said(&l.badge)));
                }
                for it in &l.items {
                    let mut line = format!("    item{}\n      because{}", said(&it.claim), said(&it.reason));
                    if !it.cue.is_empty() {
                        line += &format!("\n      cue{}", said(&it.cue));
                    }
                    lines.push(line);
                }
                parts.push(lines.join("\n"));
            }
            for d in &p.dossiers {
                parts.push(self.dossier(d));
            }
            for (lang, text) in &p.texts {
                let body = text
                    .lines()
                    .map(|l| if l.is_empty() { String::new() } else { format!("    {l}") })
                    .collect::<Vec<_>>()
                    .join("\n");
                parts.push(format!("  {lang}\n{body}"));
            }
            return comments(&b.comments).chain(std::iter::once(parts.join("\n\n"))).collect::<Vec<_>>().join("\n");
        }
        if let Body::Scene(s) = &b.body {
            let mut lines = vec![format!("scene {} as {}", word(&b.id), s.kind.word())];
            if let Some(d) = &s.duration {
                lines.push(format!("  duration {d}"));
            }
            if !s.kicker.is_empty() {
                lines.push(format!("  kicker{}", said(&s.kicker)));
            }
            if !s.title.is_empty() {
                lines.push(format!("  title{}", said(&s.title)));
            }
            if !s.lead.is_empty() {
                lines.push(format!("  lead{}", said(&s.lead)));
            }
            if !s.note.is_empty() {
                lines.push(format!("  note{}", said(&s.note)));
            }
            for (id, e) in &s.entries {
                let sub = Block {
                    id: id.clone(),
                    body: Body::Entry(e.clone()),
                    comments: vec![],
                    line: 0,
                    written: None,
                    entities: IndexMap::new(),
                    inside: IndexMap::new(),
                };
                let rendered = self
                    .block(&sub)
                    .lines()
                    .map(|l| if l.is_empty() { String::new() } else { format!("  {l}") })
                    .collect::<Vec<_>>()
                    .join("\n");
                lines.push(rendered);
            }
            for f in &s.figures {
                lines.push(self.figure(f, "  "));
            }
            for p in &s.panels {
                let titles = p.titles.iter().map(|(lang, t)| format!("\n    {lang} {}", quote(t)));
                let shows = p.shows.iter().map(|(id, n)| format!("\n    shows {}{}", word(id), said(n)));
                let note = (!p.note.is_empty()).then(|| format!("\n    note{}", said(&p.note)));
                lines.push(format!("  panel{}", titles.chain(shows).chain(note).collect::<String>()));
            }
            if let Some(pr) = &s.promise {
                if !pr.norm.is_empty() {
                    lines.push(format!("  norm{}", said(&pr.norm)));
                }
                if !pr.text.is_empty() {
                    lines.push(format!("  promise{}", said(&pr.text)));
                }
                if !pr.scope.is_empty() {
                    lines.push(format!("  scope{}", said(&pr.scope)));
                }
                if let Some(u) = &pr.urn {
                    lines.push(format!("  urn {}", quote(u)));
                }
            }
            if let Some(v) = &s.verdict {
                lines.push(format!("  statement{}", said(&v.statement)));
                lines.push(format!("  of {}", word(&v.of)));
                lines.push(format!("  state {}", v.state.word()));
                if !v.detail.is_empty() {
                    lines.push(format!("  detail{}", said(&v.detail)));
                }
                if !v.rule.is_empty() {
                    lines.push(format!("  rule{}", said(&v.rule)));
                }
                if let Some(d) = &v.delta {
                    lines.push(format!("  delta {}", word(d)));
                }
            }
            if let Some(lim) = &s.limits {
                if !lim.badge.is_empty() {
                    lines.push(format!("  badge{}", said(&lim.badge)));
                }
                if let Some(fm) = &s.form {
                    lines.push(format!("  form {}", quote(fm)));
                }
                for it in &lim.items {
                    let mut line = format!("  item{} because{}", said(&it.claim), said(&it.reason));
                    if !it.cue.is_empty() {
                        line += &format!(" cue{}", said(&it.cue));
                    }
                    lines.push(line);
                }
            }
            if let Some(v) = &s.value {
                lines.push(format!("  value {}", word(v)));
            }
            if !s.highlight.is_empty() {
                lines.push(format!("  highlight{}", said(&s.highlight)));
            }
            if !s.label.is_empty() {
                lines.push(format!("  label{}", said(&s.label)));
            }
            if let Some(c) = &s.comparison {
                lines.push(format!("  comparison {}", word(c)));
            }
            if !s.comparison_text.is_empty() {
                lines.push(format!("  comparison{}", said(&s.comparison_text)));
            }
            if !s.comparison_label.is_empty() {
                lines.push(format!("  comparison_label{}", said(&s.comparison_label)));
            }
            if let Some(d) = &s.delta {
                lines.push(format!("  delta {}", word(d)));
            }
            if let Some(u) = &s.uf {
                lines.push(format!("  uf {}", quote(u)));
            }
            if let Some(t) = &s.threshold {
                lines.push(format!("  threshold {t}"));
            }
            if let Some(z) = &s.zoom {
                lines.push(format!("  zoom {z}"));
            }
            if let Some(m) = s.marks_count {
                lines.push(format!("  marks {m}"));
            }
            if let Some(ms) = &s.map_style {
                lines.push(format!("  map_style {}", quote(ms)));
            }
            for mk in &s.marks {
                let mut line = format!("  mark {}{}", quote(&mk.code), said(&mk.label));
                if mk.emphasis {
                    line += " emphasis";
                }
                if let Some((x, y)) = &mk.offset {
                    line += &format!(" offset {x} {y}");
                }
                lines.push(line);
            }
            if let (Some(k), Some(u)) = (&s.entity_key, &s.entity_in) {
                lines.push(format!("  entity key {} in {}", quote(k), word(u)));
            }
            if !s.example.is_empty() {
                lines.push(format!("  example{}", said(&s.example)));
            }
            if let Some(b_id) = &s.before {
                lines.push(format!("  before {}", word(b_id)));
            }
            if !s.before_label.is_empty() {
                lines.push(format!("  before_label{}", said(&s.before_label)));
            }
            if let Some(a_id) = &s.after {
                lines.push(format!("  after {}", word(a_id)));
            }
            if !s.after_label.is_empty() {
                lines.push(format!("  after_label{}", said(&s.after_label)));
            }
            if let Some(c_id) = &s.change {
                lines.push(format!("  change {}", word(c_id)));
            }
            if let Some(cnt) = s.count {
                lines.push(format!("  count {cnt}"));
            }
            for (k, v) in &s.options {
                lines.push(format!("  option {} {}", word(k), quote(v)));
            }
            if let Some(p_id) = &s.part {
                lines.push(format!("  part {}", word(p_id)));
            }
            if !s.whole.is_empty() {
                lines.push(format!("  whole {}", s.whole.iter().map(|w| word(w)).collect::<Vec<_>>().join(", ")));
            }
            if !s.part_name.is_empty() && !s.rest_name.is_empty() {
                lines.push(format!("  names part{} rest{}", said(&s.part_name), said(&s.rest_name)));
            }
            if s.limits.is_none()
                && let Some(fm) = &s.form
            {
                lines.push(format!("  form {}", quote(fm)));
            }
            for co in &s.callouts {
                lines.push(format!("  callout{} cue{}", said(&co.text), said(&co.cue)));
            }
            for st in &s.trace_steps {
                let mut line = format!("  step {}{}", quote(st.kind.word()), said(&st.label));
                if let Some(id) = &st.from {
                    line += &format!(" from {}", word(id));
                } else if let Some(ds) = &st.from_dataset {
                    line += &format!(" from_dataset {}", quote(ds));
                } else if !st.text.is_empty() {
                    line += &format!(" text{}", said(&st.text));
                }
                if !st.note.is_empty() {
                    line += &format!(" note{}", said(&st.note));
                }
                lines.push(line);
            }
            for w in &s.windows {
                lines.push(format!("  window{}", said(w)));
            }
            if !s.header.is_empty() {
                lines.push(format!("  header{}", said(&s.header)));
            }
            if !s.question.is_empty() {
                lines.push(format!("  question{}", said(&s.question)));
            }
            for l in &s.lines {
                lines.push(format!("  line {}", quote(l)));
            }
            if let Some(cta) = &s.cta {
                if cta.from_book {
                    lines.push("  from_book".to_owned());
                }
                if !cta.book_title.is_empty() {
                    lines.push(format!("  book_title{}", said(&cta.book_title)));
                }
                if !cta.book_subtitle.is_empty() {
                    lines.push(format!("  book_subtitle{}", said(&cta.book_subtitle)));
                }
                if let Some(c) = &cta.cover {
                    lines.push(format!("  cover {}", quote(c)));
                }
                if let Some(r) = &cta.ratio {
                    lines.push(format!("  ratio {r}"));
                }
                if !cta.offer.is_empty() {
                    lines.push(format!("  offer{}", said(&cta.offer)));
                }
                if !cta.button.is_empty() {
                    lines.push(format!("  button{}", said(&cta.button)));
                }
                if !cta.hint.is_empty() {
                    lines.push(format!("  hint{}", said(&cta.hint)));
                }
            }
            if !s.closing_cta.is_empty() {
                lines.push(format!("  cta{}", said(&s.closing_cta)));
            }
            if !s.prompt.is_empty() {
                lines.push(format!("  prompt{}", said(&s.prompt)));
            }
            if !s.signature.is_empty() {
                lines.push(format!("  signature{}", said(&s.signature)));
            }
            if !s.captions.is_empty() {
                let mut cap = vec!["  caption".to_owned()];
                for (lang, text) in &s.captions {
                    let body = text
                        .lines()
                        .map(|l| if l.is_empty() { String::new() } else { format!("      {l}") })
                        .collect::<Vec<_>>()
                        .join("\n");
                    cap.push(format!("    {lang}\n{body}"));
                }
                lines.push(cap.join("\n"));
            }
            return comments(&b.comments).chain(std::iter::once(lines.join("\n"))).collect::<Vec<_>>().join("\n");
        }
        let kind = match &b.body {
            Body::Defaults { .. } => "defaults",
            Body::Named(_) => "named",
            Body::Import { .. } | Body::Package(_) => "import",
            Body::Manifest(_) => "package",
            Body::Index(_) => "index",
            Body::Section(_) => "section",
            Body::Part(_) => "part",
            Body::Psefo(_) => "psefo",
            Body::Video(_) => "video",
            Body::Scene(_) => "scene",
            Body::Period(_) => "period",
            Body::Universe(_) => "universe",
            Body::Measure(_) => "measure",
            Body::Term(_) => "term",
            Body::Kind(_) => "kind",
            Body::Relation(_) => "relation",
            Body::Pronunciation(_) => "pronunciation",
            Body::Thing(_) => "thing",
            Body::Series(_) => "series",
            Body::Rule(_) => "rule",
            Body::Ask(_) => "ask",
            Body::Entry(e) => match e.kind {
                Kind::Cited => "cited",
                Kind::Unchecked => "unchecked",
                Kind::Gap => "gap",
                Kind::Concluded => "concluded",
                _ if e.query.is_some() => "queried",
                _ if e.editorial => "editorial",
                _ => "claim",
            },
            Body::Database(_) => "database",
            Body::Dataset(_) => "dataset",
            Body::Source(_) => "source",
            Body::Record(_) => "record",
            Body::Book { .. } => "book",
            Body::Prelude { .. } => "prelude",
            Body::Desk(d) => d.kind,
        };
        let head = if b.id.is_empty() {
            kind.to_owned()
        } else if matches!(b.body, Body::Database(_) | Body::Dataset(_) | Body::Prelude { .. } | Body::Import { .. })
            || matches!(&b.body, Body::Desk(d) if crate::desk::sheet(d.kind).is_some_and(|s| s.quoted))
        {
            format!("{kind} {}", quote(&b.id))
        } else {
            match &b.body {
                Body::Entry(e) if e.query.is_some() || e.editorial => format!(
                    "{kind} {} {}{}",
                    word(&b.id),
                    Self::printed(e, "").unwrap_or_default(),
                    e.printed.as_ref().map_or(String::new(), |p| format!(" as {}", quote(p)))
                ),
                Body::Entry(e) if e.kind == Kind::Gap => {
                    format!("{kind} {} {}", word(&b.id), quote(e.reason.as_deref().unwrap_or_default()))
                }
                Body::Entry(e) if e.kind == Kind::Cited => {
                    let cited =
                        day(e).map(|d| if crate::day::problem(d).is_none() { format!(" {d}") } else { format!(" {}", quote(d)) });
                    let cited = cited.or_else(|| Self::printed(e, "").map(|n| format!(" {n}")));
                    format!("{kind} {}{}", word(&b.id), cited.unwrap_or_default())
                }
                Body::Thing(t) => {
                    let of = t.of.as_ref().map(|o| format!(" of {}", word(o))).unwrap_or_default();
                    format!("{kind} {} is {} {}{of}", word(&b.id), word(&t.kind), quote(&t.is))
                }
                Body::Series(s) => format!("{kind} {} of {}", word(&b.id), word(&s.of)),
                Body::Section(Section { role: Some(role), .. }) => format!("{kind} {} as {}", word(&b.id), role.word()),
                _ => format!("{kind} {}", word(&b.id)),
            }
        };
        comments(&b.comments)
            .chain([head])
            .chain(self.body(&b.body).into_iter().map(|l| if l.is_empty() { l } else { format!("  {l}") }))
            .collect::<Vec<_>>()
            .join("\n")
    }
}
fn comments(list: &[String]) -> impl Iterator<Item = String> {
    list.iter().map(|c| format!("# {c}").trim_end().to_owned())
}

/// The canonical text of a document. `outer`: definitions from other texts, for the totals and the units.
pub fn format(doc: &Document, outer: &Vocabulary, rows: Option<&dyn Rows>) -> String {
    let mut v = outer.clone();
    v.extend(&doc.vocabulary());
    let brought = rows.is_some_and(Rows::has_things);
    let catalogue = if brought { Default::default() } else { crate::catalogue::Catalogue::of(&v) };
    let over = rows.map(|r| catalogue.over(r));
    let w = Writer { v, rows: over.as_ref().map(|o| o as &dyn Rows) };
    let mut out: Vec<String> = doc.blocks.iter().map(|b| w.block(b)).collect();
    if !doc.trailing.is_empty() {
        out.push(comments(&doc.trailing).collect::<Vec<_>>().join("\n"))
    }
    out.join("\n\n") + "\n"
}
