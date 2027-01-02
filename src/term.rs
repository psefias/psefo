//! What a person sees in a terminal: colors, the line of a problem, and the help by command. A program that reads the output
//! gets it plain, and the same as ever: nothing here is used when the output is not a terminal.
use std::io::IsTerminal;

/// Where a text goes.
#[derive(Clone, Copy)]
pub enum To {
    Out,
    Err,
}
fn asked(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| !v.is_empty() && v != "0")
}
/// Whether a person reads it. `CLICOLOR_FORCE` says so for an output that is not a terminal.
pub fn person(to: To) -> bool {
    let terminal = match to {
        To::Out => std::io::stdout().is_terminal(),
        To::Err => std::io::stderr().is_terminal(),
    };
    terminal || asked("CLICOLOR_FORCE")
}
/// Whether it has colors: <https://no-color.org>.
fn colors(to: To) -> bool {
    person(to) && !asked("NO_COLOR") && std::env::var("TERM").map_or(true, |t| t != "dumb")
}

/// The sixteen colors of the terminal, so that each theme gives its own.
#[derive(Clone, Copy)]
pub enum Ink {
    Word,
    Text,
    Number,
    Name,
    Faint,
    Good,
    Bad,
    Doubt,
}
impl Ink {
    fn code(self) -> &'static str {
        match self {
            Ink::Word => "35",
            Ink::Text => "32",
            Ink::Number => "36",
            Ink::Name => "1",
            Ink::Faint => "2",
            Ink::Good => "1;32",
            Ink::Bad => "1;31",
            Ink::Doubt => "1;33",
        }
    }
}
pub fn paint(to: To, ink: Ink, text: &str) -> String {
    if colors(to) { dye(ink, text) } else { text.to_owned() }
}
fn dye(ink: Ink, text: &str) -> String {
    format!("\u{1b}[{}m{text}\u{1b}[0m", ink.code())
}
/// A character that would move the cursor or change the colors is shown, and not obeyed: a text may come from anyone.
fn safe(text: &str) -> String {
    text.chars().map(|c| if c.is_control() && c != '\t' { '\u{fffd}' } else { c }).collect()
}

/// Each line of a text in Psefo, with its colors when it goes to a terminal that has them.
pub fn lines(to: To, text: &str) -> Vec<String> {
    let mut all: Vec<Vec<(usize, usize, Ink)>> = text.lines().map(|_| vec![]).collect();
    let (mut line, mut start) = (0, 0);
    for t in crate::lsp::semantic_tokens_for(text).as_chunks::<5>().0 {
        if t[0] > 0 {
            start = 0
        }
        line += t[0] as usize;
        start += t[1] as usize;
        let ink = [Ink::Word, Ink::Text, Ink::Number, Ink::Faint][t[3] as usize];
        all[line].push((start, t[2] as usize, ink))
    }
    let paint_line = |(l, tokens): (&str, &Vec<(usize, usize, Ink)>)| {
        if !colors(to) {
            return safe(l);
        }
        // the places of the tokens count as an editor counts, in UTF-16
        let units: Vec<u16> = l.encode_utf16().collect();
        let piece = |a: usize, b: usize| safe(&String::from_utf16_lossy(&units[a.min(units.len())..b.min(units.len())]));
        let (mut out, mut at) = (String::new(), 0);
        for (i, (from, long, ink)) in tokens.iter().enumerate() {
            // what follows the first word of a block is its name
            let plain = piece(at, *from);
            out += &if i == 1 && at > 0 && tokens[0].0 == 0 && !plain.trim().is_empty() { dye(Ink::Name, &plain) } else { plain };
            out += &dye(*ink, &piece(*from, from + long));
            at = from + long
        }
        let rest = piece(at, units.len());
        out + &if tokens.len() == 1 && tokens[0].0 == 0 && !rest.trim().is_empty() { dye(Ink::Name, &rest) } else { rest }
    };
    text.lines().zip(&all).map(paint_line).collect()
}
/// A text with the number of each line.
pub fn show(text: &str) -> String {
    let all = lines(To::Out, text);
    let wide = all.len().to_string().len();
    let number = |i: usize| paint(To::Out, Ink::Faint, &format!("{:>wide$} │", i + 1));
    all.iter().enumerate().map(|(i, l)| format!("{} {l}\n", number(i))).collect()
}

/// `a.psefo:3:12 E203: why`, in its parts.
fn place(line: &str) -> Option<(&str, usize, usize, &str, &str)> {
    let code = line.match_indices(" E").map(|(i, _)| i).find(|i| {
        let c = &line.as_bytes()[i + 2..];
        c.len() > 4 && c[..3].iter().all(u8::is_ascii_digit) && c[3] == b':'
    })?;
    let (place, why) = (&line[..code], line[code + 6..].trim_start());
    let mut parts = place.rsplitn(3, ':');
    let column = parts.next()?.parse().ok()?;
    let row = parts.next()?.parse().ok()?;
    Some((parts.next()?, row, column, &line[code + 1..code + 5], why))
}
/// Why a command stopped, with the line of each problem and a mark under its place.
pub fn refusal(why: &str) -> String {
    const SHOWN: usize = 20;
    if !person(To::Err) {
        return why.to_owned();
    }
    let ink = |i, t: &str| paint(To::Err, i, t);
    let mut read: std::collections::HashMap<&str, (String, Vec<String>)> = Default::default();
    let (mut out, mut shown, mut more) = (vec![], 0, 0);
    for l in why.lines() {
        let Some((file, row, column, code, what)) = place(l) else {
            out.push(safe(l));
            continue;
        };
        if shown == SHOWN {
            more += 1;
            continue;
        }
        shown += 1;
        let head = format!("{} {}", ink(Ink::Bad, &format!("error {code}:")), ink(Ink::Name, &safe(what)));
        let (plain, text) = read.entry(file).or_insert_with(|| {
            let t = std::fs::read_to_string(file).unwrap_or_default();
            let colored = lines(To::Err, &t);
            (t, colored)
        });
        let wide = row.to_string().len();
        let bar = ink(Ink::Faint, &format!("{:wide$} │", ""));
        let mut all = format!("{head}\n{:wide$} {} {}:{row}:{column}", "", ink(Ink::Faint, "at"), safe(file));
        if let (Some(line), Some(own)) = (text.get(row.wrapping_sub(1)), plain.lines().nth(row.wrapping_sub(1))) {
            let before: String = own.chars().take(column.saturating_sub(1)).map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
            let long = word(own, column);
            let number = ink(Ink::Faint, &format!("{row:>wide$} │"));
            all += &format!("\n{number} {line}\n{bar} {before}{}", ink(Ink::Bad, &"^".repeat(long)))
        }
        out.push(all + "\n")
    }
    if more > 0 {
        out.push(format!("and {more} more"))
    }
    out.join("\n")
}
/// How long is what starts at this column: a text between quotes, or a word.
fn word(line: &str, column: usize) -> usize {
    let mut rest = line.chars().skip(column.saturating_sub(1));
    match rest.next() {
        Some('"') => rest.position(|c| c == '"').map_or(1, |n| n + 2),
        Some(c) if c.is_alphanumeric() || c == '_' => 1 + rest.take_while(|c| c.is_alphanumeric() || "_.-".contains(*c)).count(),
        _ => 1,
    }
}

/// A command, for who asks: what it is for, how it is written, and one to try.
struct Command {
    name: &'static str,
    what: &'static str,
    how: &'static str,
    example: &'static str,
}
const fn command(name: &'static str, what: &'static str, how: &'static str, example: &'static str) -> Command {
    Command { name, what, how, example }
}
const COMMANDS: [(&str, &[Command]); 7] = [
    (
        "Prove",
        &[
            command(
                "check",
                "the verdict of every claim",
                "FILE... --data DIR [--json]              DIR holds one <name>.parquet or .jsonl a dataset
FILE... --host NAME [--json]             over rows read now from the `source` each dataset declares
FILE... --source NAME=DIR... [--json]    over rival folders: true, false, unproven, or both
FILE... --data DIR --files DIR           also the pictures and source files the book names, by their print
FILE... --data DIR --shelf DIR           also the volumes the book names, and the claims it takes from them
FILE... --data DIR --brief [--kind KIND] [--page N] [--json]
                                         counts, what is wrong, then the warnings by kind",
                "psefo check book.psefo chapter.psefo --data data",
            ),
            command(
                "ask",
                "the answer of every `ask`, each as a claim proved over the rows",
                "FILE... --data DIR [--json]",
                "psefo ask questions.psefo --data data",
            ),
            command(
                "build",
                "whether the folder of a book compiles, with every error at once",
                "DIR [--shelf DIR] [--strict] [--json]    writes nothing
                                         --strict: a sentence that states something with nothing behind it is an error",
                "psefo build books/mine --strict",
            ),
            command(
                "world",
                "every book of a folder as one context",
                "DIR [--strict] [--json]                  each is built, and what one says of another, or two of one thing, is compared",
                "psefo world books",
            ),
            command(
                "why",
                "what the proof of a claim rests on, and what it takes on trust",
                "CLAIM FILE... [--data DIR] [--json]",
                "psefo why population book.psefo --data data",
            ),
            command("trust", "all that the book takes on trust", "FILE... [--json]", "psefo trust book.psefo"),
            command(
                "coverage",
                "which sentences have a proof, a source, or nothing behind them",
                "FILE... --data DIR [--json]",
                "psefo coverage book.psefo --data data",
            ),
        ],
    ),
    (
        "Write",
        &[
            command("show", "a text with its colors and the number of each line", "FILE...", "psefo show book.psefo"),
            command("fmt", "the canonical text", "FILE... [--data DIR] [--write]", "psefo fmt book.psefo --write"),
            command(
                "draft",
                "a .psefo drafted from a CSV or JSON file of the web, with a ? where a person writes",
                "ADDRESS --host NAME",
                "psefo draft https://api.example.org/list.csv --host api.example.org",
            ),
        ],
    ),
    (
        "Packages",
        &[
            command(
                "packages",
                "the packages that are here or are published, and what they have",
                "[WORDS]                                  the ones that are here, or the import of what has these words
find WORDS [--from PLACE] [--json]       the published packages that have these words
info NAME [--from PLACE] [--json]        the versions of one, what it has and what it needs
tree                                     who needs whom
outdated [--json]                        what is published and is newer
check                                    whether what is here is what psefo.lock says; opens no connection",
                "psefo packages find laws",
            ),
            command(
                "add",
                "brings a package and what it needs to packages/, and keeps the print of each in psefo.lock",
                "[NAME [VERSION]] [--from PLACE]          with no name, brings what the lock has",
                "psefo add library.acts",
            ),
            command("remove", "takes a package away, and what came only for it", "NAME...", "psefo remove library.acts"),
            command(
                "update",
                "the newest version of each package that breaks nothing",
                "[NAME]...                                with no name, all of them",
                "psefo update",
            ),
            command("new", "starts the text of a package, in packages/", "NAME", "psefo new library.acts"),
            command(
                "publish",
                "puts a version of a package in a folder that others read; a version does not change",
                "FILE --to DIR [--from PLACE]             --from: where the packages that it needs are, when not in DIR",
                "psefo publish packages/library/acts.psefo --to registry",
            ),
            command(
                "withdraw",
                "says that nobody is to take a version any more; who has it keeps it",
                "NAME VERSION --to DIR --because WHY",
                "psefo withdraw library.acts 1.0.0 --to registry --because \"a wrong date\"",
            ),
        ],
    ),
    (
        "Keep",
        &[
            command(
                "record",
                "writes the answers and their prints into the files",
                "FILE... --data DIR [--at MOMENT]",
                "psefo record book.psefo --data data",
            ),
            command(
                "recheck",
                "compares the recorded answers with the ones of now, and says what changed",
                "FILE... --data DIR [--json]",
                "psefo recheck book.psefo --data data",
            ),
            command(
                "refresh",
                "new rows: what changed, what is computed from them, the statements that moved",
                "FILE... --data DIR --new DIR... [--database NAME] [--run COMMAND] [--skip DATASET]... [--write] [--json]",
                "psefo refresh book.psefo --data data --new rows",
            ),
            command(
                "pack",
                "moves every dataset to Zstd Parquet and removes old JSONL files",
                "FILE... --data DIR [--write]",
                "psefo pack book.psefo --data data",
            ),
            command(
                "missing",
                "what is not translated, or was before its words changed",
                "FILE... [--into LANGUAGE]... [--like FILE]... [--words N] [--page N]",
                "psefo missing book.psefo --into en",
            ),
            command(
                "merge",
                "puts translations in their places",
                "FILE... --data DIR --answer FILE|-... [--into LANGUAGE]... [--by NAME] [--write]",
                "psefo merge book.psefo --data data --answer en.json --write",
            ),
            command(
                "translated",
                "writes what each translation was made from",
                "FILE... --data DIR [--by NAME] [--again TEXT]...",
                "psefo translated book.psefo --data data",
            ),
        ],
    ),
    (
        "Read, as JSON",
        &[
            command(
                "tree",
                "all that the texts say",
                "FILE... [--data DIR]                     without --data, values and verdicts come from the records
FILE... --published                      without who wrote and who checked: what a reader of the package gets
--batch                                  many books: {\"book\": {\"file\": \"text\"}} in, {\"book\": tree} out",
                "psefo tree book.psefo --published",
            ),
            command("tables", "the rows of each table", "FILE... --data DIR", "psefo tables book.psefo --data data"),
            command("figures", "the points of each figure", "FILE... --data DIR", "psefo figures book.psefo --data data"),
            command("dossiers", "the profile of each entity", "FILE... --data DIR", "psefo dossiers book.psefo --data data"),
            command(
                "narration",
                "what to record of a video: each name as its `pronunciation` says it",
                "FILE... LANGUAGE [--json]",
                "psefo narration video.psefo pt",
            ),
            command(
                "schema",
                "the JSON Schema of the tree",
                "[--check]                                --check: of the answer of check --json",
                "psefo schema",
            ),
        ],
    ),
    (
        "Rows kept elsewhere",
        &[
            command("sources", "the datasets kept outside the files: source and query", "FILE...", "psefo sources book.psefo"),
            command(
                "sql",
                "the query of a dataset, ready to run",
                "NAME FILE... [--set REGION=NORTH]...     --setup: what the database runs before it",
                "psefo sql loans book.psefo",
            ),
            command(
                "compare",
                "the declared print of each dataset beside the one its source gives now",
                "FILE... --host NAME",
                "psefo compare book.psefo --host api.example.org",
            ),
            command(
                "fetch",
                "the rows, one JSON object a line, for `psefo check FILE... --rows -`",
                "FILE... --host NAME",
                "psefo fetch book.psefo --host api.example.org",
            ),
        ],
    ),
    (
        "Around it",
        &[
            command("lsp", "the language in an editor, over the standard input and output", "", "psefo lsp"),
            command(
                "mcp",
                "the tools for an agent",
                "[--host NAME] [--allow DATASET]          with a source, also psefo_query",
                "psefo mcp",
            ),
            command(
                "ledger",
                "a signed record of what was checked, and its receipts",
                "...                                      its own commands: psefo ledger --help",
                "psefo ledger --help",
            ),
            command(
                "neural",
                "finds claims in prose and scores what a model writes",
                "...                                      its own commands: psefo neural --help",
                "psefo neural --help",
            ),
        ],
    ),
];
const ROWS: &str = "Any command with --data also takes --rows FILE|-, or these, which read each source now:

  --host NAME      a host of the web, or a PostgreSQL server, that may be read; may be repeated. Without it, none is
  --allow DATASET  a BigQuery dataset that may be read, as data or project.data; may be repeated
  --project NAME   the BigQuery project that pays; or GOOGLE_CLOUD_PROJECT
  --max-bytes N    refuse a source that gives more: 1000000000 when nobody says
  --max-rows N     100000
  --max-pages N    100

Who reads is GOOGLE_ACCESS_TOKEN or the service account of the machine; PGUSER, PGPASSWORD and PGSSLROOTCERT.";
const EXIT: &str = "Exit code: 0 all true, 1 something is not, 2 the text or the data cannot be read.";

fn commands() -> impl Iterator<Item = &'static Command> {
    COMMANDS.iter().flat_map(|(_, all)| *all)
}
/// Every command in one line, by what it is for.
pub fn help(to: To) -> String {
    let ink = |i, t: &str| paint(to, i, t);
    let mut out = format!("{}: claims checked against frozen data\n", ink(Ink::Name, "psefo"));
    for (group, all) in &COMMANDS {
        out += &format!("\n{}\n", ink(Ink::Doubt, group));
        for c in *all {
            out += &format!("  psefo {} {}\n", ink(Ink::Word, &format!("{:<10}", c.name)), c.what)
        }
    }
    let more = [
        ("psefo help COMMAND", "how it is written, and one to try"),
        ("psefo help rows", "the rows that are read from a source"),
        ("psefo help all", "everything"),
        ("psefo --version", ""),
    ];
    out += &format!("\n{}\n", ink(Ink::Doubt, "More"));
    for (c, what) in more {
        out += format!("  {} {what}", ink(Ink::Word, &format!("{c:<20}"))).trim_end();
        out.push('\n')
    }
    out + "\nThe definitions of all the files are read together. " + EXIT
}
fn about(to: To, c: &Command) -> String {
    let ink = |i, t: &str| paint(to, i, t);
    let mut out = format!("{}: {}\n\n", ink(Ink::Name, &format!("psefo {}", c.name)), c.what);
    for l in c.how.split('\n') {
        // a line that goes on with the one above
        let start = if l.starts_with(' ') { " ".repeat(6 + c.name.len()) } else { format!("psefo {}", ink(Ink::Word, c.name)) };
        out += format!("  {start} {l}").trim_end();
        out.push('\n')
    }
    out + &format!("\n{}\n  {}", ink(Ink::Doubt, "Try"), c.example)
}
/// The help of one command, of the rows, or of all; why not, when there is none of that name.
pub fn help_of(to: To, name: &str) -> Result<String, String> {
    match name {
        "rows" => return Ok(ROWS.into()),
        "all" => {
            let each: Vec<String> = commands().map(|c| about(to, c)).collect();
            return Ok(format!("{}\n\n{ROWS}\n\n{EXIT}", each.join("\n\n")));
        }
        _ => {}
    }
    let Some(c) = commands().find(|c| c.name == name) else { return Err(unknown(name)) };
    let rows =
        if c.how.contains("--data") || c.how.contains("--host") { "\n\nRows from a source: psefo help rows. " } else { "\n\n" };
    Ok(about(to, c) + rows + EXIT)
}
pub fn is_command(name: &str) -> bool {
    commands().any(|c| c.name == name)
}
pub fn unknown(name: &str) -> String {
    let near = psefo::parse::nearest(name, commands().map(|c| c.name));
    let near = near.map(|n| format!(": did you mean psefo {n}?")).unwrap_or_default();
    format!("there is no command \"{}\"{near}\npsefo help has all of them", safe(name))
}
