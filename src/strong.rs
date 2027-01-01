//! Words that state something no reader can check: "for the first time", "the largest", "year after year". A sentence that
//! has one and no statement behind it is worth a second look. It is a warning: it proves nothing and refuses nothing.

/// Superlatives, firsts, always and never, and causes, by language.
const STRONG: [(&str, &[&str]); 5] = [
    (
        "pt",
        &[
            "recorde",
            "recordes",
            "sempre",
            "nunca",
            "jamais",
            "pela primeira vez",
            "o maior",
            "a maior",
            "os maiores",
            "as maiores",
            "o menor",
            "a menor",
            "os menores",
            "as menores",
            "o melhor",
            "a melhor",
            "o pior",
            "a pior",
            "único",
            "única",
            "únicos",
            "únicas",
            "mais de uma década",
            "lidera",
            "lideram",
            "inédito",
            "inédita",
            "por causa de",
            "por causa do",
            "por causa da",
            "por causa dos",
            "por causa das",
            "graças a",
            "graças ao",
            "graças à",
            "devido a",
            "devido ao",
            "devido à",
        ],
    ),
    (
        "en",
        &[
            "a record",
            "record high",
            "record low",
            "always",
            "never",
            "for the first time",
            "the largest",
            "the biggest",
            "the highest",
            "the lowest",
            "the smallest",
            "the best",
            "the worst",
            "the only",
            "more than a decade",
            "leads",
            "unprecedented",
            "because of",
            "due to",
            "thanks to",
        ],
    ),
    (
        "es",
        &[
            "récord",
            "siempre",
            "nunca",
            "jamás",
            "por primera vez",
            "el mayor",
            "la mayor",
            "los mayores",
            "las mayores",
            "el menor",
            "la menor",
            "los menores",
            "las menores",
            "el mejor",
            "la mejor",
            "el peor",
            "la peor",
            "único",
            "única",
            "únicos",
            "únicas",
            "más de una década",
            "lidera",
            "lideran",
            "inédito",
            "inédita",
            "a causa de",
            "a causa del",
            "debido a",
            "debido al",
            "gracias a",
            "gracias al",
        ],
    ),
    (
        "fr",
        &[
            "record",
            "records",
            "toujours",
            "jamais",
            "pour la première fois",
            "le plus",
            "la plus",
            "les plus",
            "le seul",
            "la seule",
            "les seuls",
            "les seules",
            "plus d'une décennie",
            "inédit",
            "inédite",
            "sans précédent",
            "à cause de",
            "à cause du",
            "à cause des",
            "en raison de",
            "en raison du",
            "en raison des",
            "grâce à",
            "grâce au",
            "grâce aux",
        ],
    ),
    (
        "de",
        &[
            "rekord",
            "immer",
            "nie",
            "niemals",
            "zum ersten mal",
            "erstmals",
            "der größte",
            "die größte",
            "das größte",
            "den größten",
            "die größten",
            "der höchste",
            "die höchste",
            "das höchste",
            "die höchsten",
            "der niedrigste",
            "die niedrigste",
            "das niedrigste",
            "der kleinste",
            "die kleinste",
            "das kleinste",
            "der einzige",
            "die einzige",
            "das einzige",
            "seit mehr als einem jahrzehnt",
            "beispiellos",
            "wegen",
            "aufgrund",
            "dank",
        ],
    ),
];
/// Words that say every step of a series, by language. Its first and last points do not show what is in the middle.
const EVERY_STEP: [(&str, &[&str]); 5] = [
    (
        "pt",
        &[
            "ano após ano",
            "ano a ano",
            "a cada ano",
            "todos os anos",
            "de forma contínua",
            "continuamente",
            "sem interrupção",
            "ininterruptamente",
            "ininterrupto",
            "ininterrupta",
            "ininterruptos",
            "ininterruptas",
            "cada vez mais",
            "cada vez menos",
        ],
    ),
    (
        "en",
        &[
            "year after year",
            "every year",
            "each year",
            "continuously",
            "steadily",
            "without interruption",
            "uninterrupted",
            "unbroken",
            "more and more",
            "less and less",
        ],
    ),
    (
        "es",
        &[
            "año tras año",
            "cada año",
            "todos los años",
            "de forma continua",
            "continuamente",
            "sin interrupción",
            "ininterrumpido",
            "ininterrumpida",
            "cada vez más",
            "cada vez menos",
        ],
    ),
    (
        "fr",
        &[
            "année après année",
            "chaque année",
            "tous les ans",
            "de façon continue",
            "sans interruption",
            "ininterrompu",
            "ininterrompue",
            "de plus en plus",
            "de moins en moins",
        ],
    ),
    (
        "de",
        &[
            "jahr für jahr",
            "jedes jahr",
            "kontinuierlich",
            "stetig",
            "ununterbrochen",
            "ununterbrochene",
            "ununterbrochener",
            "immer mehr",
            "immer weniger",
        ],
    ),
];

/// The sizes said in words, each with its sentence: "more than a third", "almost double".
pub fn sizes<'a>(text: &'a str, language: &str) -> Vec<(crate::size::Size, &'a str)> {
    sentences(text).into_iter().flat_map(|s| crate::size::find(&words(s), language).into_iter().map(move |x| (x, s))).collect()
}

/// A sentence with a strong word, and whether the word says every step of a series.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strong<'a> {
    pub word: &'static str,
    pub sentence: &'a str,
    pub every_step: bool,
}

/// The sentences of a text. A stop ends one when a blank follows it and a small letter or a digit does not: "art. 5". The
/// claims marked right after the stop, `{=id}`, are of the sentence it ends.
pub fn sentences(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut from = 0;
    for (i, c) in text.char_indices() {
        if i < from {
            continue;
        }
        let mut end = i + c.len_utf8();
        let ends = match c {
            '.' | '!' | '?' | '…' => {
                while let Some(close) = text[end..].strip_prefix("{=").and_then(|r| r.find('}')) {
                    end += close + "{=}".len()
                }
                let rest = &text[end..];
                rest.starts_with(char::is_whitespace)
                    && !rest.trim_start().starts_with(|n: char| n.is_lowercase() || n.is_ascii_digit())
            }
            '\n' => text[end..].starts_with('\n'),
            _ => false,
        };
        if ends {
            out.push(text[from..end].trim());
            from = end
        }
    }
    out.push(text[from..].trim());
    out.retain(|s| !s.is_empty());
    out
}

/// The strong words of a text in a language, sentence by sentence. What is between braces is not a word.
pub fn find<'a>(text: &'a str, language: &str) -> Vec<Strong<'a>> {
    let of = |list: &'static [(&str, &[&str]); 5]| list.iter().find(|(l, _)| *l == language).map_or(&[][..], |(_, w)| *w);
    let mut out = vec![];
    for sentence in sentences(text) {
        let plain = words(sentence);
        for (list, every_step) in [(of(&STRONG), false), (of(&EVERY_STEP), true)] {
            let found = list.iter().filter(|w| plain.contains(&format!(" {w} ")));
            out.extend(found.map(|word| Strong { word, sentence, every_step }));
        }
    }
    out
}
/// Words that draw a conclusion, by language.
const CONCLUDES: [(&str, &[&str]); 5] = [
    ("pt", &["portanto", "logo |", "conclui-se", "conclusão", "isso prova", "isso mostra", "isso significa"]),
    ("en", &["therefore", "hence", "it follows", "conclusion", "this proves", "this shows", "this means"]),
    ("es", &["por lo tanto", "por tanto", "se concluye", "conclusión", "esto prueba", "esto demuestra", "esto significa"]),
    ("fr", &["par conséquent", "on en conclut", "conclusion", "cela prouve", "cela montre", "cela signifie"]),
    ("de", &["folglich", "daraus folgt", "schlussfolgerung", "das beweist", "das zeigt", "das bedeutet"]),
];
/// Whether the words of a sentence draw a conclusion: an idea, which stands on other statements.
pub(crate) fn concludes(words: &str, language: &str) -> bool {
    CONCLUDES.iter().filter(|(l, _)| *l == language).flat_map(|(_, w)| *w).any(|w| words.contains(&format!(" {w} ")))
}
/// Whether a sentence has the words of somebody between quotation marks: a title has fewer, or none that ends a sentence.
pub(crate) fn speech(sentence: &str) -> bool {
    let pairs = [('“', '”'), ('"', '"'), ('«', '»'), ('„', '“')];
    pairs.iter().any(|(open, close)| {
        let mut rest = sentence;
        while let Some((_, after)) = rest.split_once(*open) {
            let Some((inside, next)) = after.split_once(*close) else { return false };
            if !inside.contains('{') && inside.split_whitespace().count() >= 6 {
                return true;
            }
            rest = next
        }
        false
    })
}
/// The words of a sentence in small letters, one blank around each. A claim in the middle separates what is around it;
/// words bound to one are words of the sentence.
pub(crate) fn words(sentence: &str) -> String {
    let mut out = String::from(" ");
    let (mut inside, mut named) = (false, false);
    for (i, c) in sentence.char_indices() {
        match c {
            '{' if sentence[i + 1..].split('}').next().and_then(crate::bound::bound).is_some() => {
                // up to the colon is the name of the claim
                named = true;
                if !out.ends_with(' ') {
                    out.push(' ')
                }
            }
            ':' if named => named = false,
            _ if named => {}
            '}' if !inside => {
                if !out.ends_with(' ') {
                    out.push(' ')
                }
            }
            '{' => {
                inside = true;
                out.push_str("| ")
            }
            '}' => inside = false,
            _ if inside => {}
            '’' | '\'' => out.push('\''),
            c if c.is_alphanumeric() || c == '-' => out.extend(c.to_lowercase()),
            c if c.is_whitespace() => {
                if !out.ends_with(' ') {
                    out.push(' ')
                }
            }
            _ => out.push_str(" | "),
        }
    }
    out.push(' ');
    out
}
