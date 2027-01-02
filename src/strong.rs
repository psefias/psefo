//! Words that state something no reader can check: "for the first time", "the largest", "year after year". A sentence that
//! has one and no statement behind it is worth a second look. It is a warning: it proves nothing and refuses nothing.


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
    let mut out = vec![];
    let Some(of) = crate::language::find(language) else { return out };
    for sentence in sentences(text) {
        let plain = words(sentence);
        for (list, every_step) in [(of.strong, false), (of.every_step, true)] {
            let found = list.iter().filter(|w| plain.contains(&format!(" {w} ")));
            out.extend(found.map(|word| Strong { word, sentence, every_step }));
        }
    }
    out
}
/// Whether the words of a sentence draw a conclusion: an idea, which stands on other statements.
pub(crate) fn concludes(words: &str, language: &str) -> bool {
    crate::language::find(language).is_some_and(|l| l.concludes.iter().any(|w| words.contains(&format!(" {w} "))))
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
