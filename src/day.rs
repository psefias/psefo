//! A day as each language prints it. What a day is, and when one is wrong, is in the core.
use crate::language::{self, known};
pub use psefo_core::day::{moment_problem, problem};

/// The languages a day is printed in.
pub const LANGUAGES: [&str; language::CODES.len()] = language::CODES;

/// A day, a month or a year in full: "18 de novembro de 2026", "November 2026", "2026".
pub fn long(date: &str, language: &str) -> Result<String, String> {
    let dates = &known(language)?.dates;
    let whole = match date.len() {
        4 => format!("{date}-01-01"),
        7 => format!("{date}-01"),
        _ => date.to_owned(),
    };
    let Some((y, m, d)) = psefo_core::day::parts(&whole).filter(|_| problem(&whole).is_none()) else {
        return Err(format!("there is no {date} in the calendar"));
    };
    let pattern = match date.len() {
        4 => return Ok(date.to_owned()),
        7 => dates.month,
        _ => dates.day,
    };
    let first = if d == 1 { dates.first } else { "" };
    let out = pattern.replace("{d}", &d.to_string()).replace("{first}", first).replace("{y}", &y.to_string());
    Ok(out.replace("{month}", dates.months[m - 1]))
}
/// What a period covers, in full: "2021–2022", "May 2021 to June 2022".
pub fn span(covers: &str, language: &str) -> Result<String, String> {
    let Some((from, to)) = covers.split_once('/') else { return long(covers, language) };
    let (a, b) = (long(from, language)?, long(to, language)?);
    if from.len() == 4 && to.len() == 4 {
        return Ok(format!("{a}–{b}"));
    }
    Ok(known(language)?.dates.span.replace("{a}", &a).replace("{b}", &b))
}
/// The day as a language prints it: 13/11/2026 in pt, es and fr, 13.11.2026 in de, Nov. 13, 2026 in en.
pub fn print(day: &str, language: &str) -> Result<String, String> {
    if let Some(why) = problem(day) {
        return Err(why);
    }
    let (y, m, d) = psefo_core::day::parts(day).unwrap_or_default();
    let dates = &known(language)?.dates;
    let out = dates.figures.replace("{dd}", &format!("{d:02}")).replace("{mm}", &format!("{m:02}"));
    let out = out.replace("{yyyy}", &format!("{y:04}")).replace("{d}", &d.to_string()).replace("{y}", &y.to_string());
    Ok(out.replace("{short}", dates.short_months.map_or("", |s| s[m - 1])))
}
