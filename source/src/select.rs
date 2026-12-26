//! The small part of SQL that a file needs: which columns, and which rows. `select a, b as c from … where d = 'x' and e = 1`.
use psefo::Row;
use serde_json::Value;
use std::collections::HashSet;

const KNOWN: &str = "over a file only this is known: select a, b as c from {{source}} where d = 'x' and e = 1";

#[derive(Clone, Debug, PartialEq)]
enum Word {
    /// A word as it is, or the name of a column.
    Plain(String),
    /// The name of a column between quotes, which is never a word of the language.
    Quoted(String),
    Text(String),
    Mark(char),
}
use Word::{Mark, Plain, Quoted, Text};

fn words(sql: &str) -> Result<Vec<Word>, String> {
    let mut out = vec![];
    let mut rest = sql.chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            c if c.is_whitespace() => {}
            '-' if rest.peek() == Some(&'-') => while rest.next().is_some_and(|c| c != '\n') {},
            '\'' | '"' | '`' => {
                let mut s = String::new();
                loop {
                    match rest.next() {
                        // the mark twice is the mark itself
                        Some(n) if n == c && rest.peek() == Some(&c) => s.extend(rest.next()),
                        Some(n) if n == c => break,
                        Some(n) => s.push(n),
                        None => return Err(format!("a {c} is not closed: {KNOWN}")),
                    }
                }
                out.push(if c == '\'' { Text(s) } else { Quoted(s) })
            }
            ',' | '=' | '*' | ';' => out.push(Mark(c)),
            c if c.is_alphanumeric() || matches!(c, '_' | '-' | '.') => {
                let mut s = String::from(c);
                while let Some(n) = rest.next_if(|n| n.is_alphanumeric() || matches!(n, '_' | '.')) {
                    s.push(n)
                }
                out.push(Plain(s))
            }
            _ => return Err(format!("\"{c}\" is not understood: {KNOWN}")),
        }
    }
    Ok(out)
}

/// A query over the rows of a file.
#[derive(Debug, Default, PartialEq)]
pub struct Select {
    /// Each column with the name it takes. Empty: all of them, as they are.
    columns: Vec<(String, String)>,
    /// The columns with the text each has to have.
    only: Vec<(String, String)>,
}

fn is(w: Option<&Word>, word: &str) -> bool {
    matches!(w, Some(Plain(p)) if p.eq_ignore_ascii_case(word))
}
fn name(w: Option<&Word>) -> Result<String, String> {
    match w {
        Some(Plain(n)) if ["select", "from", "where", "and", "or", "as", "not"].iter().any(|k| n.eq_ignore_ascii_case(k)) => {
            Err(format!("\"{n}\" is where a column is expected: {KNOWN}"))
        }
        Some(Plain(n) | Quoted(n)) => Ok(n.clone()),
        _ => Err(format!("a column is expected: {KNOWN}")),
    }
}

impl Select {
    /// Reads a query that names the address of its source after `from`.
    pub fn read(sql: &str, address: &str) -> Result<Self, String> {
        let (before, after) = sql.split_once(address).ok_or_else(|| format!("the query is not over its source: {KNOWN}"))?;
        // the address may be between quotes, as other sources ask
        let quote = before.chars().last().filter(|c| matches!(c, '`' | '"'));
        let (before, after) = match quote {
            Some(q) => (&before[..before.len() - 1], after.strip_prefix(q).ok_or("the quotes of the address do not close")?),
            None => (before, after),
        };
        let mut out = Self::default();
        let (all, mut i) = (words(before)?, 1);
        if !is(all.first(), "select") {
            return Err(KNOWN.into());
        }
        if all.get(1) == Some(&Mark('*')) {
            i = 2
        } else {
            loop {
                let column = name(all.get(i))?;
                let renamed = is(all.get(i + 1), "as");
                let to = if renamed { name(all.get(i + 2))? } else { column.clone() };
                out.columns.push((column, to));
                i += if renamed { 3 } else { 1 };
                if all.get(i) != Some(&Mark(',')) {
                    break;
                }
                i += 1
            }
        }
        if !is(all.get(i), "from") || all.len() != i + 1 {
            return Err(KNOWN.into());
        }
        let mut seen = HashSet::new();
        if let Some((_, to)) = out.columns.iter().find(|(_, to)| !seen.insert(to)) {
            return Err(format!("two columns are named \"{to}\""));
        }
        let mut rest = words(after)?;
        if rest.last() == Some(&Mark(';')) {
            rest.pop();
        }
        for (n, part) in rest.chunks(4).enumerate() {
            let (Some(Mark('=')), Some(Text(v) | Plain(v))) = (part.get(2), part.get(3)) else { return Err(KNOWN.into()) };
            let number = matches!(part.get(3), Some(Plain(p)) if p.parse::<f64>().is_err());
            if !is(part.first(), if n == 0 { "where" } else { "and" }) || number {
                return Err(KNOWN.into());
            }
            out.only.push((name(part.get(1))?, v.clone()))
        }
        Ok(out)
    }

    /// The rows that are asked, with the columns that are asked. A column that a row does not have is refused.
    pub fn of(&self, rows: Vec<Row>) -> Result<Vec<Row>, String> {
        // a server may leave out a column of a row that has no value there
        let known: HashSet<String> = rows.iter().flat_map(Row::keys).cloned().collect();
        let has = |r: &Row, c: &str| {
            r.get(c).cloned().or_else(|| known.contains(c).then_some(Value::Null)).ok_or_else(|| {
                let names: Vec<&str> = r.keys().map(String::as_str).collect();
                format!("the file has no column \"{c}\": it has {}", names.join(", "))
            })
        };
        let mut out = vec![];
        for r in rows {
            let mut asked = true;
            for (column, text) in &self.only {
                asked &= match has(&r, column)? {
                    Value::String(s) => s == *text,
                    Value::Null => false,
                    Value::Bool(b) => text == if b { "true" } else { "false" },
                    // a number is equal as it is written, not as it is near
                    Value::Number(n) => serde_json::from_str::<Value>(text).is_ok_and(|v| v == Value::Number(n)),
                    _ => false,
                }
            }
            if !asked {
                continue;
            }
            out.push(if self.columns.is_empty() {
                r
            } else {
                self.columns.iter().map(|(c, to)| Ok((to.clone(), has(&r, c)?))).collect::<Result<_, String>>()?
            })
        }
        Ok(out)
    }
}
