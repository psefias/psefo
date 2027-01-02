//! The questions about what a package has, about years, and between two amounts, against a count that uses nothing of Psefo. The
//! things, what joins them, the days and the amounts are drawn.
use psefo::book::{self, Frozen, Open};
use psefo::eval::Verdict;
use psefo::rows::{MemoryRows, Row, Rows};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

struct Data(MemoryRows);
impl Rows for Data {
    fn rows(&self, d: &str) -> &[Row] {
        self.0.rows(d)
    }
}
impl Frozen for Data {
    fn sha(&self, _: &str) -> Option<String> {
        None
    }
}
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    fn one<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.roll(all.len() as u64) as usize]
    }
}
/// A question, what answers it, and whether it may be left open when there is an answer: with values that were rounded, Psefo may
/// say that they do not decide, and never what is not so.
struct Asked(String, Option<Value>, bool);

fn run(name: &str, rounds: u64, mut round: impl FnMut(&mut Dice) -> (Vec<(String, String)>, Box<dyn Fn() -> Data>, Vec<Asked>)) {
    let times: u64 = std::env::var("ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(rounds);
    let seed: u64 = std::env::var("SEED").ok().and_then(|n| n.parse().ok()).unwrap_or(0x9E37_79B9_7F4A_7C15);
    let mut d = Dice(seed);
    let (mut answered, mut asked, mut wrong) = (0, 0, vec![]);
    for _ in 0..times {
        let (texts, data, questions) = round(&mut d);
        let with = |more: &str| {
            let mut texts = texts.clone();
            texts[0].1.push_str(more);
            book::book(texts.clone(), Some(&data()), false).unwrap_or_else(|e| panic!("{e}\n{}", texts_of(&texts)))
        };
        let open = Open::new(with(""), data()).unwrap();
        for Asked(q, want, may_be_open) in questions {
            asked += 1;
            let text = format!("ask q\n  {q}\n");
            let got = match open.ask(&text) {
                Ok(a) => a["q"].clone(),
                Err(e) => {
                    wrong.push(format!("{q}\n   refused: {e}"));
                    continue;
                }
            };
            let alone = &book::ask(&with(&text), &data()).unwrap()["q"];
            if *alone != got {
                wrong.push(format!("{q}\n   open {got:?}\n   alone {alone:?}"));
            }
            if got.answer != want && !(may_be_open && got.answer.is_none()) {
                wrong.push(format!(
                    "{q}\n   expected {want:?}\n   got {got:?}\n{}",
                    texts.iter().map(|t| t.1.as_str()).collect::<String>()
                ));
                continue;
            }
            answered += u64::from(got.answer.is_some());
            if let Some(claim) = &got.claim {
                let (e, _) = book::check(&with(claim), &data()).unwrap();
                if e.is_empty() || e.values().any(|e| e.verdict != Verdict::True) {
                    wrong.push(format!("{q}\n   its claim is not proved: {claim} {e:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{name}: {} wrong of {asked}:\n{}", wrong.len(), wrong[..wrong.len().min(8)].join("\n"));
    assert!(answered * 3 > asked, "{name}: {answered} of {asked}");
}
fn texts_of(all: &[(String, String)]) -> String {
    all.iter().map(|t| t.1.as_str()).collect()
}
fn names(all: Vec<&str>) -> Option<Value> {
    match &all[..] {
        [] => None,
        [one] => Some(json!(one)),
        _ => Some(json!(all)),
    }
}
/// Who has each place, the most first. Who is tied keeps the order of the set.
fn place(all: &[i64], i: usize, high: bool) -> usize {
    1 + all.iter().filter(|x| if high { **x > all[i] } else { **x < all[i] }).count()
}

const TOWNS: &[&str] = &["Água Fria", "Bom Jesus", "Águas", "Vila Boa", "BOA VISTA", "Serra", "São Bom", "Foz"];
const PLAIN: &[&str] = &["agua fria", "bom jesus", "aguas", "vila boa", "boa vista", "serra", "sao bom", "foz"];
const DAYS: &[&str] = &["2000-01-01", "2005-06-30", "2010-01-01"];

#[test]
fn what_a_package_has_is_what_a_plain_walk_finds() {
    run("package", 250, |d| {
        let n = 2 + d.roll(7) as usize;
        let names_of: Vec<usize> = (0..n).map(|i| if d.roll(6) == 0 { d.roll(8) as usize } else { i }).collect();
        let region: Vec<u64> = (0..n).map(|_| d.roll(2)).collect();
        // two of one area do not have one name
        let twice = (0..n).any(|i| (0..i).any(|j| (names_of[i], region[i]) == (names_of[j], region[j])));
        let names_of: Vec<usize> = if twice { (0..n).collect() } else { names_of };
        let from: Vec<Option<&str>> =
            (0..n).map(|_| (d.roll(3) == 0).then(|| *d.one(&["2000-01-01", "2005-07-01", "2009-12-31"]))).collect();
        let until: Vec<Option<&str>> = (0..n).map(|_| (d.roll(4) == 0).then(|| *d.one(&["2009-12-31", "2010-01-01"]))).collect();
        let near: Vec<BTreeSet<usize>> =
            (0..n).map(|i| (0..d.roll(4)).map(|_| d.roll(n as u64) as usize).filter(|j| *j != i).collect()).collect();
        let day = (d.roll(2) == 0).then(|| *d.one(DAYS));
        let was = |i: usize| day.is_none_or(|x| from[i].is_none_or(|f| f <= x) && until[i].is_none_or(|u| x <= u));
        let here: Vec<usize> = (0..n).filter(|i| was(*i)).collect();
        // the least steps from one to another, both there on the day
        let steps = |i: usize| -> BTreeMap<usize, u64> {
            let (mut out, mut last, mut k) = (BTreeMap::new(), vec![i], 0);
            while !last.is_empty() {
                k += 1;
                let next: BTreeSet<usize> = last.iter().flat_map(|a| near[*a].iter().copied().filter(|b| was(*b))).collect();
                last = next.into_iter().filter(|b| !out.contains_key(b)).collect();
                out.extend(last.iter().map(|b| (*b, k)));
            }
            out
        };
        let people: Vec<i64> = (0..n).map(|_| d.roll(9) as i64).collect();
        let mut package = "package demo.map\n  version \"1.0.0\"\n\nkind area\n  name en \"area\"\n\nkind town\n  name en \"town\"\n\nrelation near\n  from town to town\n  says en \"is near\"\n\nthing r0 is area \"North\"\n  source \"Gazette\"\n\nthing r1 is area \"South\"\n  source \"Gazette\"\n\n".to_owned();
        for i in 0..n {
            package += &format!(
                "thing t{i} is town \"{}\" of r{}\n  also \"{i}\", \"0{i}\"\n  source \"Gazette\"\n",
                TOWNS[names_of[i]], region[i]
            );
            package += &from[i].map(|f| format!("  from {f}\n")).unwrap_or_default();
            package += &until[i].map(|u| format!("  until {u}\n")).unwrap_or_default();
            if !near[i].is_empty() {
                package += &format!("  near {}\n", near[i].iter().map(|j| format!("t{j}")).collect::<Vec<_>>().join(", "))
            }
            package.push('\n')
        }
        let on = day.map(|d| format!(" on {d}")).unwrap_or_default();
        let sizes = |all: &[usize]| {
            let each: Vec<String> = [0, 1]
                .iter()
                .map(|r| (r, all.iter().filter(|i| region[**i] == *r).count()))
                .filter(|x| x.1 > 0)
                .map(|(r, k)| format!("\"r{r}\" {k}"))
                .collect();
            each.join(", ")
        };
        let everyone: Vec<usize> = (0..n).collect();
        let text = format!(
            "import demo.map.town\n\nperiod y\n  covers 2000 to 2010\n\nuniverse towns\n  from things town{on}\n  key id of town\n  label is\n  size {}\n  sizes of {}\n  key_in relation near{on} `from`\n  key_in paths near{on} `from`\n\nuniverse places\n  from \"people\"\n  join things town on code = also prefix \"town.\"\n  key code of town\n  label town.is\n  size {n}\n  sizes town.of {}\n\nmeasure neighbours\n  from relation near{on}\n  count_rows\n  unit \"towns\"\n  during y\n  absent is 0 because \"none is near\"\n\nmeasure reached\n  from paths near{on}\n  count_rows\n  unit \"towns\"\n  during y\n  absent is 0 because \"none is reached\"\n\nmeasure steps\n  from paths near{on}\n  value steps\n  unit \"steps\"\n  during y\n\nmeasure people\n  from \"people\"\n  value people\n  unit \"people\"\n  during y\n\nmeasure in_area\n  from \"people\"\n  join things town on code = also prefix \"town.\"\n  sum people\n  unit \"people\"\n  during y\n\n",
            here.len().max(1),
            sizes(&here),
            sizes(&everyone),
        );
        // a day when nobody was there has no universe to ask about
        let text = if here.is_empty() { text.replace("  sizes of \n", "") } else { text };
        let mut out = vec![];
        let name = |i: usize| TOWNS[names_of[i]];
        for _ in 0..14 {
            let i = d.roll(n as u64) as usize;
            let scope: Option<u64> = (d.roll(3) == 0).then(|| d.roll(2));
            let piece = (d.roll(3) == 0).then(|| *d.one(&[("bo", "bo"), ("Á", "a"), ("AGUA", "agua"), ("vis", "vis")]));
            let set: Vec<usize> = here
                .iter()
                .copied()
                .filter(|i| scope.is_none_or(|r| region[*i] == r) && piece.is_none_or(|p| PLAIN[names_of[*i]].contains(p.1)))
                .collect();
            // who is there, or there is no set: an area with nobody is not in the sizes
            let declared = scope.is_none_or(|r| here.iter().any(|i| region[*i] == r)) && !here.is_empty();
            let there = declared && !set.is_empty();
            let mut inside = vec![];
            inside.extend(scope.map(|r| format!("of \"r{r}\"")));
            inside.extend(piece.map(|p| format!("is contains \"{}\"", p.0)));
            let inside = if inside.is_empty() { "towns".into() } else { format!("towns in {}", inside.join(", ")) };
            let (high, order) = if d.roll(2) == 0 { (true, "highest") } else { (false, "lowest") };
            let count = |i: usize| steps(i).len() as i64;
            let ties = |i: usize| near[i].iter().filter(|j| was(*j.to_owned())).count() as i64;
            let all: Vec<i64> = set.iter().map(|i| if d.0 % 2 == 0 { count(*i) } else { ties(*i) }).collect();
            let m = if d.0 % 2 == 0 { "reached" } else { "neighbours" };
            let k = d.roll(4) as i64;
            out.push(match d.roll(9) {
                0 => Asked(
                    format!("? is 1st {order} of {inside} by {m}"),
                    names((0..set.len()).filter(|i| there && place(&all, *i, high) == 1).map(|i| name(set[i])).collect()),
                    false,
                ),
                1 => {
                    let yes: Vec<&str> = (0..set.len()).filter(|i| all[*i] > k).map(|i| name(set[i])).collect();
                    Asked(format!("only ? of {inside} have {m} > {k}"), there.then(|| json!(yes)), false)
                }
                2 => Asked(
                    format!("? of {inside} have {m} > {k}"),
                    there.then(|| json!(all.iter().filter(|x| **x > k).count().to_string())),
                    false,
                ),
                3 if was(i) => Asked(format!("reached of t{i} in towns is ?"), Some(json!(count(i).to_string())), false),
                4 if was(i) => {
                    let j = d.roll(n as u64) as usize;
                    let found = steps(i).get(&j).map(|s| json!(s.to_string()));
                    Asked(format!("steps of `from` \"t{i}\", `to` \"t{j}\" is ?"), found, false)
                }
                5 => {
                    // by any of its spellings, and through the area it is a part of
                    let said = d.one(&[format!("t{i}"), format!("key {i}")]).clone();
                    Asked(format!("people of {said} in places is ?"), Some(json!(people[i].to_string())), false)
                }
                6 => {
                    let r = d.roll(2);
                    let own: Vec<i64> = (0..n).filter(|i| region[*i] == r).map(|i| people[i]).collect();
                    Asked(
                        format!("in_area of town.of \"r{r}\" is ?"),
                        (!own.is_empty()).then(|| json!(own.iter().sum::<i64>().to_string())),
                        false,
                    )
                }
                7 => {
                    let own: Vec<usize> = (0..n).filter(|i| PLAIN[names_of[*i]].contains("bo")).collect();
                    let yes: Vec<&str> = own.iter().filter(|i| people[**i] > k).map(|i| name(*i)).collect();
                    Asked(
                        format!("only ? of places in town.is contains \"BÓ\" have people > {k}"),
                        (!own.is_empty()).then(|| json!(yes)),
                        false,
                    )
                }
                _ => {
                    // in any of its other names
                    let own: Vec<&str> = here.iter().filter(|i| **i == d.0 as usize % 8).map(|i| name(*i)).collect();
                    Asked(
                        format!("only ? of towns in also contains \"0{}\" have {m} >= 0 and < 99", d.0 as usize % 8),
                        (!own.is_empty()).then(|| json!(own)),
                        false,
                    )
                }
            });
        }
        if here.is_empty() {
            out.clear()
        }
        let data = move || {
            let rows = people.iter().enumerate().map(|(i, p)| serde_json::from_value(json!({ "code": i, "people": p })).unwrap());
            Data(MemoryRows([("people".to_owned(), rows.collect())].into()))
        };
        (vec![("a.psefo".into(), text), ("map.psefo".into(), package)], Box::new(data), out)
    });
}

/// A fraction with this many places, the half away from zero.
fn with_places(a: i128, b: i128, d: u32) -> String {
    let (a, b) = if b < 0 { (-a, -b) } else { (a, b) };
    let p = 10i128.pow(d);
    let n = (2 * a.abs() * p + b) / (2 * b);
    let sign = if a < 0 && n != 0 { "-" } else { "" };
    if d == 0 { format!("{sign}{n}") } else { format!("{sign}{}.{:0w$}", n / p, n % p, w = d as usize) }
}

#[test]
fn years_and_amounts_are_what_a_plain_count_gives() {
    run("years", 250, |d| {
        let n = 2 + d.roll(6) as usize;
        let spread = 3 + d.roll(40);
        // by place and year, some with nothing
        let holes = d.roll(3) == 0;
        let value: Vec<Vec<Option<i64>>> = (0..n)
            .map(|_| {
                (0..4)
                    .map(|_| {
                        let x = 1 + d.roll(spread) as i64;
                        if holes && d.roll(9) == 0 { None } else { Some(x) }
                    })
                    .collect()
            })
            .collect();
        let print: Vec<i64> = (0..n).map(|_| d.roll(12) as i64).collect();
        let text = format!(
            "period y\n  covers 2020 to 2023\n\nuniverse cities\n  from \"city\"\n  key code\n  label name\n  size {n}\n\nuniverse years\n  from \"years\"\n  key year\n  size 4\n\nmeasure made\n  from \"made\"\n  sum made\n  unit \"tons\"\n  during each year\n\nmeasure two_years\n  is made over 2 year + made over 1 year\n  unit \"tons\"\n\nmeasure print\n  from \"city\"\n  value print\n  unit \"points\"\n  during y\n  rounded 0\n\n"
        );
        let mut out = vec![];
        for _ in 0..14 {
            let (i, j) = (d.roll(n as u64) as usize, d.roll(n as u64) as usize);
            let (a, b) = {
                let a = d.roll(3) as usize;
                (a, a + 1 + d.roll(3 - a as u64) as usize)
            };
            let at = |i: usize, y: usize| format!("made of code {i}, year {}", 2020 + y);
            let in_year: Option<Vec<i64>> = (0..n).map(|i| value[i][a]).collect();
            let (high, order) = if d.roll(2) == 0 { (true, "highest") } else { (false, "lowest") };
            let called = |i: usize| format!("C{i}");
            let k = d.roll(12) as i64;
            let two = value[i][a].zip(value[j][a]);
            out.push(match d.roll(17) {
                0 => Asked(format!("{} is ?", at(i, a)), value[i][a].map(|x| json!(x.to_string())), false),
                1 => Asked(
                    format!("change in percent from {} to {} is ?% decimals 2", at(i, a), at(i, b)),
                    value[i][a].zip(value[i][b]).map(|(x, y)| json!(with_places((y - x) as i128 * 100, x as i128, 2) + "%")),
                    false,
                ),
                2 => Asked(
                    format!("change in points from {} to {} is ?", at(i, a), at(i, b)),
                    value[i][a].zip(value[i][b]).map(|(x, y)| json!((y - x).to_string())),
                    false,
                ),
                3 => Asked(
                    format!("fall in percent from {} to {} is ?% decimals 1", at(i, a), at(i, b)),
                    value[i][a]
                        .zip(value[i][b])
                        .filter(|(x, y)| y < x)
                        .map(|(x, y)| json!(with_places((x - y) as i128 * 100, x as i128, 1) + "%")),
                    false,
                ),
                4 if i != j => Asked(
                    format!("{} is ? times {}", at(i, a), at(j, a)).replace("is ? times", "is ? decimals 3 times"),
                    two.map(|(x, y)| json!(with_places(x as i128, y as i128, 3))),
                    false,
                ),
                5 if i != j => Asked(
                    format!("{} is ? more_than {}", at(i, a), at(j, a)),
                    two.filter(|(x, y)| x > y).map(|(x, y)| json!((x - y).to_string())),
                    false,
                ),
                6 if i != j => Asked(
                    format!("{} is higher_than {}", at(i, a), at(j, a)),
                    value[i][a].zip(value[j][a]).map(|(x, y)| json!(x > y)),
                    false,
                ),
                7 => {
                    let who = in_year
                        .as_ref()
                        .and_then(|v| names_owned((0..n).filter(|i| place(v, *i, high) == 1).map(called).collect()));
                    Asked(format!("? is 1st {order} of {n} cities by made for year {}", 2020 + a), who, false)
                }
                8 => {
                    let yes = in_year.as_ref().map(|v| (0..n).filter(|i| v[*i] > k).map(called).collect::<Vec<_>>());
                    Asked(format!("only ? of {n} cities have made for year {} > {k}", 2020 + a), yes.map(|y| json!(y)), false)
                }
                9 => {
                    let grew: Option<Vec<i64>> = (0..n).map(|i| Some(value[i][b]? - value[i][a]?)).collect();
                    let who = grew.and_then(|v| names_owned((0..n).filter(|i| place(&v, *i, high) == 1).map(called).collect()));
                    Asked(
                        format!(
                            "? is 1st {order} of {n} cities by change from made for year {} to made for year {}",
                            2020 + a,
                            2020 + b
                        ),
                        who,
                        false,
                    )
                }
                10 => {
                    let yes = in_year.as_ref().map(|v| json!(v.iter().sum::<i64>().to_string()));
                    Asked(format!("total made for year {} of all cities is ?", 2020 + a), yes, false)
                }
                15 => {
                    // this year, the one before, and this year again
                    let x = value[i][b].zip(value[i][b - 1]).map(|(x, y)| json!((2 * x + y).to_string()));
                    Asked(format!("two_years of code {i}, year {} is ?", 2020 + b), x, false)
                }
                16 => {
                    let yes = (0..n).map(|i| Some(value[i][b]? > value[i][b - 1]?)).collect::<Option<Vec<bool>>>();
                    let yes = yes.map(|y| json!((0..n).filter(|i| y[*i]).map(called).collect::<Vec<_>>()));
                    Asked(
                        format!(
                            "only ? of {n} cities have change from made for year {} to made for year {} > 0",
                            2020 + b - 1,
                            2020 + b
                        ),
                        yes,
                        false,
                    )
                }
                // what was rounded: never what is not so
                11 => Asked(
                    format!("? is 1st {order} of {n} cities by print"),
                    names_owned((0..n).filter(|i| place(&print, *i, high) == 1).map(called).collect()),
                    true,
                ),
                12 => Asked(
                    format!("? is 1st {order} of {n} cities by print decimals 0"),
                    names_owned((0..n).filter(|i| place(&print, *i, high) == 1).map(called).collect()),
                    false,
                ),
                13 => Asked(
                    format!("? of {n} cities have print > {k}"),
                    Some(json!(print.iter().filter(|x| **x > k).count().to_string())),
                    true,
                ),
                _ => Asked(format!("print of key {i} in cities is ?"), Some(json!(print[i].to_string())), false),
            });
        }
        let data = move || {
            let rows = |all: Vec<Value>| -> Vec<Row> { all.into_iter().map(|v| serde_json::from_value(v).unwrap()).collect() };
            let city = (0..n).map(|i| json!({ "code": i, "name": format!("C{i}"), "print": print[i] })).collect();
            let made = (0..n)
                .flat_map(|i| (0..4).map(move |y| (i, y)))
                .map(|(i, y)| json!({ "code": i, "year": 2020 + y, "made": value[i][y] }))
                .collect();
            let years = (0..4).map(|y| json!({ "year": 2020 + y })).collect();
            Data(MemoryRows([("city".into(), rows(city)), ("made".into(), rows(made)), ("years".into(), rows(years))].into()))
        };
        (vec![("a.psefo".into(), text)], Box::new(data), out)
    });
}
fn names_owned(all: Vec<String>) -> Option<Value> {
    names(all.iter().map(String::as_str).collect())
}
