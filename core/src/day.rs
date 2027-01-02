//! A day of the calendar: written 2026-11-18 in the text and in the data, and as each language prints it.

/// The languages a day is printed in.
pub const LANGUAGES: [&str; 5] = ["pt", "en", "es", "fr", "de"];
/// Short months as English prints them before a day.
const MONTHS: [&str; 12] = ["Jan.", "Feb.", "March", "April", "May", "June", "July", "Aug.", "Sept.", "Oct.", "Nov.", "Dec."];

/// Year, month and day, when the text is written 2026-11-18. The day may still not exist.
fn parts(s: &str) -> Option<(u32, usize, u32)> {
    let p: Vec<&str> = s.split('-').collect();
    let &[y, m, d] = p.as_slice() else { return None };
    let digits = |x: &str, n: usize| x.len() == n && x.bytes().all(|b| b.is_ascii_digit());
    (digits(y, 4) && digits(m, 2) && digits(d, 2)).then(|| Some((y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)))?
}
/// Why a text is not a day: it shows what was found and how a day is written. Nothing is guessed: 04/10/2026 is two days.
pub fn problem(s: &str) -> Option<String> {
    let Some((year, month, day)) = parts(s) else {
        return Some(format!("\"{s}\" is not written as a day: year-month-day, as 2026-11-18"));
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    (year == 0 || day == 0 || day > last).then(|| format!("there is no day {s} in the calendar"))
}
/// Validate a UTC moment (`2026-12-16T13:58:19Z` or `2026-12-16T13:58:19.026Z`) and its calendar date.
pub fn moment_problem(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let two = |at: usize, mark: u8, most: u8| -> bool {
        b.get(at) == Some(&mark)
            && b.get(at + 1).is_some_and(u8::is_ascii_digit)
            && b.get(at + 2).is_some_and(u8::is_ascii_digit)
            && (b[at + 1] - b'0') * 10 + (b[at + 2] - b'0') <= most
    };
    let ok_len = (b.len() == 20 && b[19] == b'Z')
        || (b.len() == 24 && b[19] == b'.' && b[20..23].iter().all(u8::is_ascii_digit) && b[23] == b'Z');
    if !ok_len
        || !b[0..4].iter().all(u8::is_ascii_digit)
        || !two(4, b'-', 12)
        || !two(7, b'-', 31)
        || !two(10, b'T', 23)
        || !two(13, b':', 59)
        || !two(16, b':', 59)
    {
        return Some(format!("\"{s}\" is not a valid UTC moment (expected 2026-12-16T13:58:19Z)"));
    }
    problem(&s[..10])
}
/// The months as each language of `LANGUAGES` writes them in full.
const LONG: [[&str; 12]; 5] = [
    ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"],
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
];
/// A day, a month or a year in full: "18 de novembro de 2026", "November 2026", "2026".
pub fn long(date: &str, language: &str) -> Result<String, String> {
    let Some(at) = LANGUAGES.iter().position(|l| *l == language) else {
        return Err(format!("\"{language}\" is not a language of the text: {}", LANGUAGES.join(", ")));
    };
    let whole = match date.len() {
        4 => format!("{date}-01-01"),
        7 => format!("{date}-01"),
        _ => date.to_owned(),
    };
    if problem(&whole).is_some() {
        return Err(format!("there is no {date} in the calendar"));
    }
    let (y, m, d) = parts(&whole).unwrap_or_default();
    let month = LONG[at][m - 1];
    Ok(match (date.len(), language) {
        (4, _) => date.to_owned(),
        (7, "pt" | "es") => format!("{month} de {y}"),
        (7, _) => format!("{month} {y}"),
        (_, "pt") => format!("{d}{} de {month} de {y}", if d == 1 { "º" } else { "" }),
        (_, "es") => format!("{d} de {month} de {y}"),
        (_, "fr") => format!("{d}{} {month} {y}", if d == 1 { "er" } else { "" }),
        (_, "de") => format!("{d}. {month} {y}"),
        _ => format!("{month} {d}, {y}"),
    })
}
/// What a period covers, in full: "2021–2022", "May 2021 to June 2022".
pub fn span(covers: &str, language: &str) -> Result<String, String> {
    let Some((from, to)) = covers.split_once('/') else { return long(covers, language) };
    let (a, b) = (long(from, language)?, long(to, language)?);
    Ok(match language {
        _ if from.len() == 4 && to.len() == 4 => format!("{a}–{b}"),
        "pt" | "es" => format!("{a} a {b}"),
        "fr" => format!("{a} à {b}"),
        "de" => format!("{a} bis {b}"),
        _ => format!("{a} to {b}"),
    })
}
/// The day as a language prints it: 13/11/2026 in pt, es and fr, 13.11.2026 in de, Nov. 13, 2026 in en.
pub fn print(day: &str, language: &str) -> Result<String, String> {
    if let Some(why) = problem(day) {
        return Err(why);
    }
    let (y, m, d) = parts(day).unwrap_or_default();
    match language {
        "pt" | "es" | "fr" => Ok(format!("{d:02}/{m:02}/{y:04}")),
        "de" => Ok(format!("{d:02}.{m:02}.{y:04}")),
        "en" => Ok(format!("{} {d}, {y}", MONTHS[m - 1])),
        _ => Err(format!("\"{language}\" is not a language of the text: {}", LANGUAGES.join(", "))),
    }
}
