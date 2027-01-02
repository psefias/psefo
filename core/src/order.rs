//! The entities of a set in the order of a measure, made once. Then a place, a tie or a median is found without going through
//! everyone. It is only for a set where everyone has one exact value: with a value that is missing or a range, the order is open,
//! and who evaluates goes through each.
use crate::eval::{Evaluation, LIST, Member};
use crate::model::Order;
use crate::value::{Exact, Interval, Rat};
use std::cmp::Ordering::{Greater, Less};
use std::collections::{BTreeSet, HashMap};

pub struct Ordered {
    members: Vec<Member>,
    values: Vec<Exact>,
    at: HashMap<String, usize>,
    /// The two orders. In both, who is tied keeps the order of the set.
    up: Vec<usize>,
    down: Vec<usize>,
}
impl Ordered {
    /// None when one of them has no exact value.
    pub(crate) fn new(members: Vec<Member>, value: impl Fn(&Member) -> Option<Interval>) -> Option<Self> {
        let values: Vec<Exact> =
            members.iter().map(|m| value(m).filter(Interval::is_point).map(|i| i.lo)).collect::<Option<_>>()?;
        let at = members.iter().enumerate().map(|(i, m)| (m.key.clone(), i)).collect();
        let mut up: Vec<usize> = (0..members.len()).collect();
        up.sort_by(|a, b| values[*a].cmp(&values[*b]));
        // the same values the other way round, with who is tied in the order of the set
        let mut down = Vec::with_capacity(up.len());
        for tied in up.chunk_by(|a, b| values[*a] == values[*b]).rev() {
            down.extend_from_slice(tied)
        }
        Some(Self { members, values, at, up, down })
    }
    fn is_empty(&self) -> bool {
        self.members.is_empty()
    }
    pub fn count(&self) -> usize {
        self.members.len()
    }
    fn line(&self, order: Order) -> &[usize] {
        if order == Order::Highest { &self.down } else { &self.up }
    }
    /// Who comes before one of them, and who has the same value, the one included.
    fn around(&self, order: Order, who: usize) -> (&[usize], &[usize]) {
        let (line, mine) = (self.line(order), &self.values[who]);
        let first = if order == Order::Highest { Greater } else { Less };
        let (before, rest) = line.split_at(line.partition_point(|i| self.values[*i].cmp(mine) == first));
        (before, &rest[..rest.partition_point(|i| self.values[*i] == *mine)])
    }
    /// The one at a line of the order, from 0.
    pub fn nth(&self, order: Order, i: usize) -> Option<&Member> {
        self.line(order).get(i).map(|i| &self.members[*i])
    }
    /// The line of a key.
    pub fn line_of(&self, order: Order, key: &str) -> Option<usize> {
        let who = *self.at.get(key)?;
        let (before, tied) = self.around(order, who);
        Some(before.len() + tied.iter().position(|i| *i == who)?)
    }
    /// The place of the one at a line, and who is tied with it.
    pub fn place(&self, order: Order, i: usize) -> Option<(u64, Vec<&Member>)> {
        let who = *self.line(order).get(i)?;
        let (before, tied) = self.around(order, who);
        Some((before.len() as u64 + 1, tied.iter().filter(|i| **i != who).map(|i| &self.members[*i]).collect()))
    }
    /// What is so of "KEY is the Nth of them, tied with TIES". None when the key is not here.
    pub(crate) fn rank(&self, order: Order, key: &str, position: u64, ties: &BTreeSet<String>) -> Option<Evaluation> {
        let who = *self.at.get(key)?;
        let (before, tied) = self.around(order, who);
        let tied: Vec<&Member> = tied.iter().filter(|i| **i != who).map(|i| &self.members[*i]).collect();
        let (said, found): (BTreeSet<&str>, BTreeSet<&str>) =
            (ties.iter().map(String::as_str).collect(), tied.iter().map(|m| m.key.as_str()).collect());
        let (at, wrong_tie) = (before.len() as u64 + 1, said != found);
        let span = |i: usize| crate::eval::span(&Interval::point_of(self.values[i].clone()), None);
        let mut evidence = vec![];
        if !before.is_empty() {
            let shown = before.iter().take(LIST).map(|i| format!("{} ({})", self.members[*i].name, span(*i)));
            evidence.push(format!("before it: {}", crate::eval::list_of(&shown.collect::<Vec<_>>(), before.len())))
        }
        if !tied.is_empty() {
            evidence.push(format!("tied with {}", crate::eval::list(&tied.iter().map(|m| &m.name).collect::<Vec<_>>())))
        }
        let reasons = match wrong_tie && at == position {
            true if tied.is_empty() => vec!["the declared tie is not in the data".into()],
            true => vec!["the tie is not the one declared".into()],
            false => vec![],
        };
        let result = format!("position {at} of {}, {} with {}", self.count(), self.members[who].name, span(who));
        Some(Evaluation::new(Some(at == position && !wrong_tie), result, evidence, reasons))
    }
    /// The value with this part of the others under it: 50 is the median.
    pub(crate) fn percentile(&self, p: &Rat) -> Option<Interval> {
        let value = |i: usize| self.values[self.up[i]].clone();
        (!self.is_empty()).then(|| Interval::point_of(crate::eval::quantile(self.count(), p, value)))
    }
    pub(crate) fn end(&self, order: Order) -> Option<Interval> {
        self.line(order).first().map(|i| Interval::point_of(self.values[*i].clone()))
    }
}

#[cfg(test)]
mod tests {
    use crate::model::*;
    use crate::rows::{MemoryRows, Row};
    use crate::{Evaluator, Vocabulary};
    use indexmap::IndexMap;
    use serde_json::{Value, json};

    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % n
        }
    }
    fn words(n: u64, rounded: Option<u32>, lacks: bool) -> Vocabulary {
        let lacks = if lacks { json!([{ "key": "k0", "name": "N0", "because": "x" }]) } else { json!([]) };
        let mut measure = json!({ "data": "t", "column": "v", "unit": "u", "period": "p", "name": {} });
        if let Some(d) = rounded {
            measure["rounded"] = json!(d)
        }
        serde_json::from_value(json!({
            "periods": { "p": { "covers": "2024", "name": {} } },
            "universes": { "s": { "data": "t", "key": "k", "label": "l", "size": n, "lacks": lacks, "name": {} } },
            "measures": { "m": measure }
        }))
        .unwrap()
    }
    /// The short way gives what going through each gives, in every part of the answer, for many sets with ties, gaps and ranges.
    #[test]
    fn an_order_made_once_says_what_going_through_each_says() {
        let mut d = Dice(0x9E37_79B9_7F4A_7C15);
        let (mut short, mut long, mut yes) = (0, 0, 0);
        for _ in 0..4000 {
            let n = 1 + d.roll(30);
            let (spread, gaps) = (1 + d.roll(25), d.roll(5) == 0);
            let rows: Vec<Row> = (0..n)
                .map(|i| {
                    let (whole, part) = (d.roll(spread), d.roll(4) * 25);
                    let v = match d.roll(12) {
                        0 if gaps => Value::Null,
                        1 => json!(format!("{whole}.{part:02}")),
                        2 => json!(-(whole as i64)),
                        _ => json!(whole as f64 + part as f64 / 100.0),
                    };
                    serde_json::from_value(json!({ "k": format!("k{i}"), "l": format!("N{i}"), "v": v })).unwrap()
                })
                .collect();
            let v = words(n, (d.roll(6) == 0).then_some(0), d.roll(20) == 0);
            let store = MemoryRows([("t".to_owned(), rows)].into());
            let none = IndexMap::new();
            let e = Evaluator::new(&v, &none, &store);
            let scalar = Scalar { measure: "m".into(), only: None };
            let by = By::Value(scalar.clone());
            let set: Set = serde_json::from_value(json!({ "over": "s" })).unwrap();
            for _ in 0..4 {
                let order = if d.roll(2) == 0 { Order::Highest } else { Order::Lowest };
                let decimals = [None, Some(0), Some(1), Some(2)][d.roll(4) as usize];
                let who = json!(format!("k{}", d.roll(n)));
                let made = e.in_order(&set, &by, decimals);
                // half of the time what is so, and the other half whatever
                let (mut position, mut ties) = (1 + d.roll(n + 1), vec![]);
                if let Some(o) = made.as_ref().as_ref().filter(|_| d.roll(2) == 0) {
                    let (p, tied) = o.place(order, o.line_of(order, who.as_str().unwrap()).unwrap()).unwrap();
                    (position, ties) = (p, tied.iter().map(|m| json!(m.key)).collect());
                }
                if d.roll(5) == 0 {
                    ties.push(json!(format!("k{}", d.roll(n))))
                }
                let want = e.rank_through(&set, &by, order, &who, position, &ties, decimals);
                let got = e.rank(&set, &by, order, &who, position, &ties, decimals);
                let all = |x: &crate::Evaluation| serde_json::to_value(x).unwrap();
                assert_eq!(all(&got), all(&want));
                if made.is_some() {
                    short += 1
                } else {
                    long += 1
                }
                yes += u32::from(all(&got)["verdict"] == "true");
            }
            for s in [Summary::Median, Summary::Highest, Summary::Lowest, Summary::Percentile(Num(d.roll(101) as f64))] {
                let members = e.members("s", None);
                let want = e.summary(&s, &scalar, "s", &members).range();
                if let (Some(got), None) = (e.summary_in_order(&s, &scalar, &set), &members.problem) {
                    assert_eq!(Some(got), want, "{s:?}");
                }
            }
        }
        assert!(short > 8000 && long > 1000 && yes > 3000, "{short} {long} {yes}");
    }
}
