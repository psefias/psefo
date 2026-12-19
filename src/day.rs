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
