//! The tokens of Psefo. A block starts at column 1 and its other lines are indented; inside a block a line break is white
//! space. A comment runs from # to the end of the line. "sql" alone on a line opens a raw text: the lines below it
//! indented by four, kept as they are.
use serde::Serialize;

/// One problem of a text: a stable code, where it is, what is wrong and what to write.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Problem {
    pub code: &'static str,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Name,
    Quoted,
    String,
    Number,
    Ordinal,
    Date,
    Moment,
    Mark,
    /// The cells of a row written in a dataset, as written: the rest of a line that begins `row` at column 3.
    Row,
    End,
}
#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
    pub column: usize,
    pub width: usize,
}
pub struct Comment {
    pub text: String,
    pub line: usize,
    pub column: usize,
}

fn name_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || ('\u{300}'..='\u{36f}').contains(&c)
}
fn name_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}
/// How many characters of a name start here: letters first, then parts between dots.
fn name_length(s: &[char]) -> usize {
    if !s.first().is_some_and(|c| name_start(*c)) {
        return 0;
    }
    let mut n = s.iter().take_while(|c| name_part(**c)).count();
    while s.get(n) == Some(&'.') && s.get(n + 1).is_some_and(|c| name_part(*c)) {
        n += 1 + s[n + 1..].iter().take_while(|c| name_part(**c)).count()
    }
    n
}
/// Whether a name can be written without backquotes (keywords apart).
pub fn is_plain_name(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    !c.is_empty() && name_length(&c) == c.len()
}

fn digits(s: &[char]) -> usize {
    s.iter().take_while(|c| c.is_ascii_digit()).count()
}
fn date_length(s: &[char]) -> usize {
    if digits(s) != 4 || s.get(4) != Some(&'-') || digits(&s[5..]) != 2 {
        return 0;
    }
    let n = if s.get(7) == Some(&'-') && digits(&s[8..]) == 2 { 10 } else { 7 };
    if s.get(n).is_some_and(|c| name_part(*c)) { 0 } else { n }
}
/// 2026-12-16T13:58:19Z or 2026-12-16T13:58:19.026Z, always UTC.
fn moment_length(s: &[char]) -> usize {
    let two = |at: usize, mark: char, most: u32| {
        s.get(at) == Some(&mark)
            && digits(&s[at + 1..]) == 2
            && s[at + 1].to_digit(10).unwrap_or(9) * 10 + s[at + 2].to_digit(10).unwrap_or(9) <= most
    };
    if digits(s) != 4 || !two(4, '-', 12) || !two(7, '-', 31) || !two(10, 'T', 23) || !two(13, ':', 59) || !two(16, ':', 59) {
        return 0;
    }
    let n = if s.get(19) == Some(&'.') && digits(&s[20..]) == 3 { 23 } else { 19 };
    if s.get(n) == Some(&'Z') && !s.get(n + 1).is_some_and(|c| name_part(*c)) { n + 1 } else { 0 }
}
fn ordinal_length(s: &[char]) -> usize {
    let n = digits(s);
    let end: String = s.iter().skip(n).take_while(|c| name_part(**c)).collect();
    if n > 0 && ["st", "nd", "rd", "th"].contains(&end.as_str()) { n + 2 } else { 0 }
}
fn number_length(s: &[char]) -> usize {
    let mut n = usize::from(s.first() == Some(&'-'));
    if !s.get(n).is_some_and(char::is_ascii_digit) {
        return 0;
    }
    n += s[n..].iter().take_while(|c| c.is_ascii_digit() || **c == '_').count();
    if s.get(n) == Some(&'.') && digits(&s[n + 1..]) > 0 {
        n += 1 + digits(&s[n + 1..])
    }
    if matches!(s.get(n), Some('e')) {
        let k = n + 1 + usize::from(matches!(s.get(n + 1), Some('+' | '-')));
        if s.len() > k && digits(&s[k..]) > 0 {
            n = k + digits(&s[k..])
        }
    }
    if s.get(n).is_some_and(|c| c.is_alphanumeric() || *c == '_' || *c == '.') { 0 } else { n }
}

pub fn tokens(source: &str) -> Result<(Vec<Token>, Vec<Comment>), Problem> {
    let s: Vec<char> = source.chars().collect();
    let (mut out, mut comments) = (vec![], vec![]);
    let (mut at, mut line, mut start) = (0, 1, 0);
    while at < s.len() {
        let (c, column, rest) = (s[at], at - start + 1, &s[at..]);
        let fail = |message: String| Problem { code: "E001", line, column, message };
        if c.is_whitespace() {
            at += 1;
            if c == '\n' {
                line += 1;
                start = at
            }
            continue;
        }
        if c == '#' {
            let n = rest.iter().take_while(|c| **c != '\n').count();
            comments.push(Comment { text: rest[1..n].iter().collect::<String>().trim().to_owned(), line, column });
            at += n;
            continue;
        }
        let (kind, n, text) = if c == '"' {
            let mut n = 1;
            while n < rest.len() && rest[n] != '"' && rest[n] != '\n' {
                n += if rest[n] == '\\' { 2 } else { 1 }
            }
            if rest.get(n) != Some(&'"') {
                return Err(fail("a text between quotes does not close on its line".into()));
            }
            let raw: String = rest[..=n].iter().collect();
            let text: String = serde_json::from_str(&raw)
                .map_err(|_| fail("bad escape in a text: use \\\" for a quote and \\\\ for a backslash".into()))?;
            (Kind::String, n + 1, text)
        } else if c == '`' {
            let n = rest[1..].iter().take_while(|c| **c != '`' && **c != '\n').count();
            if n == 0 || rest.get(n + 1) != Some(&'`') {
                return Err(fail("unexpected \"`\"".into()));
            }
            (Kind::Quoted, n + 2, rest[1..=n].iter().collect())
        } else {
            let two: String = rest.iter().take(2).collect();
            let mark = if two == "<=" || two == ">=" { 2 } else { usize::from("<>=%/+-(),?".contains(c)) };
            if digits(rest) == 4 && rest.get(4) == Some(&'-') && rest.get(10) == Some(&'T') && moment_length(rest) == 0 {
                return Err(fail("a moment is written 2026-12-16T13:58:19Z, in UTC".into()));
            }
            let (kind, n) = [
                (Kind::Moment, moment_length(rest)),
                (Kind::Date, date_length(rest)),
                (Kind::Ordinal, ordinal_length(rest)),
                (Kind::Number, number_length(rest)),
                (Kind::Name, name_length(rest)),
                (Kind::Mark, mark),
            ]
            .into_iter()
            .find(|(_, n)| *n > 0)
            .ok_or_else(|| fail(format!("unexpected \"{c}\"")))?;
            (kind, n, rest[..n].iter().collect())
        };
        let is_lang = matches!(text.as_str(), "pt" | "en" | "es" | "fr" | "de");
        let opens = kind == Kind::Name
            && ((matches!(text.as_str(), "sql" | "query" | "rows") && column == 3) || (is_lang && (column == 3 || column == 5)))
            && rest[n..].iter().take_while(|c| **c != '\n').all(|c| c.is_whitespace());
        let opener: String = text.clone();
        let row = kind == Kind::Name && column == 3 && text == "row";
        out.push(Token { kind, text, line, column, width: n });
        at += n;
        // a row of a dataset is read whole, and its cells later: a book may write many thousands of them
        if row {
            let n = s[at..].iter().take_while(|c| **c != '\n').count();
            let text: String = s[at..at + n].iter().collect();
            out.push(Token { kind: Kind::Row, text: text.trim().to_owned(), line, column: column + 4, width: n });
            at += n;
            continue;
        }
        if opens {
            let pad = if column == 5 { "      " } else { "    " };
            let body_col = if column == 5 { 7 } else { 5 };
            at += s[at..].iter().take_while(|c| **c != '\n').count();
            let (first, mut raw) = (line + 1, vec![]);
            while at < s.len() {
                let next: String = s[at + 1..].iter().take_while(|c| **c != '\n').collect();
                if !next.trim().is_empty() && !next.starts_with(pad) {
                    break;
                }
                at += 1 + next.chars().count();
                line += 1;
                start = at - next.chars().count();
                raw.push(next.strip_prefix(pad).unwrap_or("").to_owned());
            }
            while raw.last().is_some_and(|l| l.trim().is_empty()) {
                raw.pop();
            }
            if raw.is_empty() {
                return Err(Problem {
                    code: "E001",
                    line: first - 1,
                    column,
                    message: format!(
                        "\"{opener}\" opens a text: write it below, indented by {} spaces",
                        if column == 5 { "six" } else { "four" }
                    ),
                });
            }
            out.push(Token { kind: Kind::String, text: raw.join("\n"), line: first, column: body_col, width: 0 });
        }
    }
    Ok((out, comments))
}
