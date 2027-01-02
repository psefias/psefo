//! Layer 3: Semantic alignment checker (Prose sentence <-> Formal Psefo claim) in pure Rust.
//! Synthesizes unambiguous canonical readings from `psefo/1` trees, generates semantic-drift
//! hard negatives, runs structural verification, and supports a trainable pure-Rust neural pair classifier.
use crate::neural::nn::{BinaryMlp, TrainConfig, TrainMetrics, featurize_pair};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HardNegative {
    pub mutation: String,
    pub psefo: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AlignmentReport {
    pub aligned: bool,
    pub score: f64,
    pub canonical_reading: String,
    pub structural_issues: Vec<String>,
    pub neural_score: Option<f64>,
}

fn fmt_filter(f: &Value) -> String {
    if let Some(obj) = f.as_object() {
        obj.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", ")
    } else {
        f.to_string()
    }
}

fn fmt_place(of: &Value) -> String {
    if let Some(at) = of.get("at").and_then(Value::as_object) {
        let parts: Vec<String> = at.iter().map(|(k, v)| format!("{k}={v}")).collect();
        return format!("entity ({})", parts.join(", "));
    }
    if let Some(over) = of.get("over").and_then(Value::as_str) {
        let head = if let Some(top) = of.get("top").and_then(Value::as_object) {
            let n = top.get("n").map(Value::to_string).unwrap_or_default();
            let dir = if top.get("bottom").and_then(Value::as_bool).unwrap_or(false) { "bottom" } else { "top" };
            let by = top.get("by").and_then(|b| b.get("measure")).and_then(Value::as_str).unwrap_or("measure");
            format!("{dir} {n} {over} by {by}")
        } else {
            format!("all {over}")
        };
        return match of.get("in").or_else(|| of.get("scope")).filter(|s| !s.is_null()) {
            Some(s) => format!("{head} in ({})", fmt_filter(s)),
            None => head,
        };
    }
    of.to_string()
}

fn fmt_summary(s: &Value) -> Option<String> {
    if let Some(name) = s.as_str() {
        return Some(name.to_owned());
    }
    if let Some(obj) = s.as_object() {
        if let Some(w) = obj.get("weightedMean").and_then(|v| v.get("measure")).and_then(Value::as_str) {
            return Some(format!("weighted mean (by {w})"));
        }
        if let Some(p) = obj.get("percentile") {
            return Some(format!("percentile {p}"));
        }
    }
    None
}

fn fmt_scalar(q: &Value) -> String {
    let measure = q.get("measure").and_then(Value::as_str).unwrap_or("measure");
    let summary = q.get("summary").and_then(fmt_summary);
    let place = fmt_place(q);
    match summary {
        Some(s) => format!("{s} of {measure} of {place}"),
        None => format!("{measure} of {place}"),
    }
}

fn fmt_bounds(b: &Value) -> String {
    let Some(obj) = b.as_object() else { return b.to_string() };
    let mut parts = Vec::new();
    for (k, sym) in [("gt", ">"), ("gte", ">="), ("lt", "<"), ("lte", "<="), ("equals", "=")] {
        if let Some(v) = obj.get(k) {
            parts.push(format!("{sym} {v}"));
        }
    }
    if parts.is_empty() { b.to_string() } else { parts.join(" and ") }
}

fn fmt_val(v: &Value) -> String {
    v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string())
}

fn fmt_set(claim: &Value) -> String {
    let over = claim.get("over").and_then(Value::as_str).unwrap_or("");
    match claim.get("in").filter(|s| !s.is_null()) {
        Some(s) => format!("{over} in ({})", fmt_filter(s)),
        None => over.to_owned(),
    }
}

fn fmt_by(by: &Value) -> String {
    if let Some(m) = by.get("measure").and_then(Value::as_str) {
        return m.to_owned();
    }
    if let (Some(from), Some(to)) = (by.get("from"), by.get("to")) {
        let fm = from.get("measure").and_then(Value::as_str).unwrap_or("measure");
        let tm = to.get("measure").and_then(Value::as_str).unwrap_or("measure");
        return format!("change from {fm} to {tm}");
    }
    fmt_val(by)
}

fn fmt_movement(m: &Value) -> String {
    let dir = m.get("direction").and_then(Value::as_str).unwrap_or("change");
    let measure = m.get("measure").and_then(Value::as_str).unwrap_or("measure");
    let from = m.get("from").map(fmt_filter).unwrap_or_default();
    let to = m.get("to").map(fmt_filter).unwrap_or_default();
    format!("{dir} in {measure} from ({from}) to ({to})")
}

fn fmt_stated(entry: &Value, claim: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(ex) = entry.get("exact").and_then(Value::as_str) {
        parts.push(ex.to_owned());
    } else if let Some(val) = entry.get("value").filter(|v| !v.is_null()) {
        parts.push(fmt_val(val));
    }
    if let Some(is) = claim.get("is").filter(|v| !v.is_null()) {
        parts.push(fmt_bounds(is));
    }
    if parts.is_empty() { "stated value".into() } else { parts.join(" and ") }
}

/// Synthesize a deterministic, unambiguous English reading of a `psefo/1` claim entry.
pub fn canonical_reading(entry: &Value) -> String {
    let Some(claim) = entry.get("claim").filter(|c| c.is_object()) else {
        let val = entry.get("value").map(fmt_val).unwrap_or_default();
        let unit = entry.get("unit").and_then(Value::as_str).unwrap_or("");
        let label = entry.get("label").or_else(|| entry.get("kind")).and_then(Value::as_str).unwrap_or("value");
        return format!("{label} equals {val}{unit}");
    };
    let op = claim.get("op").or_else(|| claim.get("kind")).and_then(Value::as_str).unwrap_or("");
    match op {
        "rank" => {
            let entity = claim.get("who").map(fmt_val).unwrap_or_default();
            let pos = claim.get("position").map(Value::to_string).unwrap_or_default();
            let dir = claim.get("order").and_then(Value::as_str).unwrap_or("");
            let set = fmt_set(claim);
            let by = claim.get("by").map(fmt_by).unwrap_or_default();
            let ties_list: Vec<String> =
                claim.get("ties").and_then(Value::as_array).map(|a| a.iter().map(fmt_val).collect()).unwrap_or_default();
            let ties =
                if ties_list.is_empty() { "without ties".to_owned() } else { format!("tied with {}", ties_list.join(", ")) };
            format!("\"{entity}\" is #{pos} {dir} among {set} by {by} ({ties}).")
        }
        "count" => {
            let set = fmt_set(claim);
            let stated = fmt_stated(entry, claim);
            let suffix = if claim.get("as").and_then(Value::as_str) == Some("percent") { "%" } else { "" };
            let conds = claim.get("where").map(Value::to_string).unwrap_or_else(|| "[]".into());
            format!("{stated}{suffix} of {set} satisfy {conds}.")
        }
        "value" => {
            let left = claim.get("of").map(fmt_scalar).unwrap_or_default();
            if entry.get("kind").and_then(Value::as_str) == Some("date") {
                let day = entry.get("value").map(fmt_val).unwrap_or_default();
                return format!("{left} is date {day}.");
            }
            if let Some(txt) = claim.get("text") {
                return format!("{left} is {}.", fmt_val(txt));
            }
            let stated = fmt_stated(entry, claim);
            format!("{left} is {stated}.")
        }
        "difference" => {
            let left = claim.get("left").map(fmt_scalar).unwrap_or_default();
            let right = claim.get("right").map(fmt_scalar).unwrap_or_default();
            let stated = fmt_stated(entry, claim);
            format!("{left} exceeds {right} by {stated}.")
        }
        "share" => {
            let part = claim.get("part").map(fmt_scalar).unwrap_or_default();
            let whole = claim.get("whole").map(fmt_scalar).unwrap_or_default();
            let stated = fmt_stated(entry, claim);
            format!("{part} is {stated}% share of {whole}.")
        }
        "times" => {
            let left = claim.get("left").map(fmt_scalar).unwrap_or_default();
            let right = claim.get("right").map(fmt_scalar).unwrap_or_default();
            let stated = fmt_stated(entry, claim);
            format!("{left} is {stated} times {right}.")
        }
        "compare" => {
            let left = claim.get("left").map(fmt_scalar).unwrap_or_default();
            let right = claim.get("right").map(fmt_scalar).unwrap_or_default();
            let rel = match claim.get("is").and_then(Value::as_str) {
                Some("greater") => "higher than",
                Some("less") => "lower than",
                Some("equal") => "equal to",
                other => other.unwrap_or("compared to"),
            };
            format!("{left} is {rel} {right}.")
        }
        "change" => {
            let from = claim.get("from").map(fmt_scalar).unwrap_or_default();
            let to = claim.get("to").map(fmt_scalar).unwrap_or_default();
            let unit = claim.get("as").and_then(Value::as_str).unwrap_or("");
            let stated = fmt_stated(entry, claim);
            format!("Change in {unit} from {from} to {to} is {stated}.")
        }
        "movement" => {
            let mv = fmt_movement(claim);
            let unit = claim.get("as").and_then(Value::as_str).unwrap_or("units");
            let stated = fmt_stated(entry, claim);
            format!("{mv} is {stated} ({unit}).")
        }
        "compare_movements" => {
            let left = claim.get("left").map(fmt_movement).unwrap_or_default();
            let right = claim.get("right").map(fmt_movement).unwrap_or_default();
            let rel = match claim.get("is").and_then(Value::as_str) {
                Some("greater") => "higher than",
                Some("less") => "lower than",
                Some("equal") => "equal to",
                other => other.unwrap_or("compared to"),
            };
            format!("{left} is {rel} {right}.")
        }
        "every" | "some" | "none" | "most" => {
            let set = fmt_set(claim);
            let conds = claim.get("where").map(Value::to_string).unwrap_or_else(|| "[]".into());
            format!("{op} of {set} satisfy {conds}.")
        }
        "only" => {
            let who: Vec<String> =
                claim.get("who").and_then(Value::as_array).map(|a| a.iter().map(fmt_val).collect()).unwrap_or_default();
            let set = fmt_set(claim);
            let conds = claim.get("where").map(Value::to_string).unwrap_or_else(|| "[]".into());
            format!("Only {} of {set} satisfy {conds}.", who.join(", "))
        }
        "quote" => {
            let text = claim.get("text").and_then(Value::as_str).unwrap_or_default();
            match claim.get("said_by").and_then(Value::as_str) {
                Some(who) => format!("{who} said: \"{text}\"."),
                None => format!("The text says: \"{text}\"."),
            }
        }
        _ => format!("claim ({op}): {claim}"),
    }
}

/// Generate realistic semantic-drift hard negatives from a valid `.psefo` claim block.
pub fn generate_hard_negatives(claim_psefo: &str) -> Vec<HardNegative> {
    let mut out = Vec::new();
    let text = claim_psefo.trim();

    // 1. Flip superlative direction (highest <-> lowest)
    if text.contains(" highest") {
        out.push(HardNegative {
            mutation: "flip_superlative".into(),
            psefo: text.replacen(" highest", " lowest", 1),
            reason: "Inverted superlative direction (highest -> lowest)".into(),
        });
    } else if text.contains(" lowest") {
        out.push(HardNegative {
            mutation: "flip_superlative".into(),
            psefo: text.replacen(" lowest", " highest", 1),
            reason: "Inverted superlative direction (lowest -> highest)".into(),
        });
    }

    // 2. Swap `more_than` operands (side reversal)
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() == 4 && lines[0].starts_with("claim ") && lines[2].contains(" more_than") {
        out.push(HardNegative {
            mutation: "swap_more_than_sides".into(),
            psefo: format!("{}\n{}\n{}\n{}", lines[0], lines[3], lines[2], lines[1]),
            reason: "Reversed comparison sides in `more_than`".into(),
        });
    }

    // 3. Flip inequality comparator
    for (src, dst) in [(" >= ", " <= "), (" <= ", " >= "), (" > ", " < "), (" < ", " > ")] {
        if text.contains(src) {
            out.push(HardNegative {
                mutation: "flip_inequality".into(),
                psefo: text.replacen(src, dst, 1),
                reason: format!("Flipped comparator ({} -> {})", src.trim(), dst.trim()),
            });
            break;
        }
    }

    // 4. Shift rank position (1st -> 2nd, 2nd -> 3rd, etc.)
    if let Some((start, end, n)) = find_ordinal(text)
        && let Some(nxt) = n.checked_add(1)
    {
        let suffix = match nxt % 100 {
            11..=13 => "th",
            _ => match nxt % 10 {
                1 => "st",
                2 => "nd",
                3 => "rd",
                _ => "th",
            },
        };
        let mutated = format!("{}{nxt}{suffix}{}", &text[..start], &text[end..]);
        out.push(HardNegative {
            mutation: "shift_rank".into(),
            psefo: mutated,
            reason: format!("Shifted rank position ({} -> {nxt}{suffix})", &text[start..end]),
        });
    }

    // 5. Perturb an exact stated numeric value (`is 62.0%` -> `is 63.0%`)
    if let Some((start, end, raw)) = find_is_number(text) {
        let clean = raw.replace('_', "");
        let perturbed = if let Some((_, frac)) = clean.split_once('.') {
            clean.parse::<f64>().ok().map(|v| format!("{:.*}", frac.len(), v + 1.0))
        } else {
            clean.parse::<i64>().ok().and_then(|v| v.checked_add(1)).map(|v| v.to_string())
        };
        if let Some(p) = perturbed {
            out.push(HardNegative {
                mutation: "perturb_value".into(),
                psefo: format!("{}{p}{}", &text[..start], &text[end..]),
                reason: format!("Perturbed stated value ({raw} -> {p})"),
            });
        }
    }

    // 6. Flip movement direction (rise <-> fall)
    for (src, dst) in [("\n  rise", "\n  fall"), ("\n  fall", "\n  rise"), (" rise ", " fall "), (" fall ", " rise ")] {
        if text.contains(src) {
            out.push(HardNegative {
                mutation: "flip_movement_direction".into(),
                psefo: text.replacen(src, dst, 1),
                reason: format!("Flipped movement direction ({} -> {})", src.trim(), dst.trim()),
            });
            break;
        }
    }

    // 7. Flip binary comparison relation (higher_than <-> lower_than, more_than <-> less_than)
    for (src, dst) in
        [("higher_than", "lower_than"), ("lower_than", "higher_than"), ("more_than", "less_than"), ("less_than", "more_than")]
    {
        if text.contains(src) {
            out.push(HardNegative {
                mutation: "flip_comparison_rel".into(),
                psefo: text.replacen(src, dst, 1),
                reason: format!("Flipped comparison direction ({src} -> {dst})"),
            });
            break;
        }
    }

    // 8. Flip quantifier polarity (every/some <-> none)
    for (src, dst) in [("\n  every ", "\n  none "), ("\n  some ", "\n  none "), ("\n  none ", "\n  every ")] {
        if text.contains(src) {
            out.push(HardNegative {
                mutation: "flip_quantifier".into(),
                psefo: text.replacen(src, dst, 1),
                reason: format!("Flipped quantifier polarity ({} -> {})", src.trim(), dst.trim()),
            });
            break;
        }
    }

    // 9. Move to the next year
    let year = text.match_indices("year ").map(|(i, w)| i + w.len());
    let year = year.filter_map(|i| Some((i, text.get(i..i + 4)?.parse::<u32>().ok()?))).last();
    if let Some((i, y)) = year {
        out.push(HardNegative {
            mutation: "shift_year".into(),
            psefo: format!("{}{}{}", &text[..i], y + 1, &text[i + 4..]),
            reason: format!("Another year ({y} -> {})", y + 1),
        });
    }

    out
}

/// The claim about another measure of the same unit, which a sentence may be taken for.
pub(crate) fn swap_measure(claim: &str, v: &crate::model::Vocabulary) -> Option<HardNegative> {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    let places = |id: &str| {
        let alone = |i: &usize| {
            !claim[..*i].ends_with(word) && !claim[*i + id.len()..].starts_with(word) && claim[..*i].matches('"').count() % 2 == 0
        };
        claim.match_indices(id).map(|(i, _)| i).find(alone)
    };
    let (at, id, m) = v.measures.iter().filter_map(|(id, m)| Some((places(id)?, id, m))).min_by_key(|(at, ..)| *at)?;
    let (other, _) = v.measures.iter().find(|(o, x)| *o != id && x.unit == m.unit && !claim.contains(o.as_str()))?;
    Some(HardNegative {
        mutation: "swap_measure".into(),
        psefo: format!("{}{other}{}", &claim[..at], &claim[at + id.len()..]),
        reason: format!("Another measure ({id} -> {other})"),
    })
}

fn find_ordinal(text: &str) -> Option<(usize, usize, u64)> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let num_end = i;
            if let Some(suf) = text.get(num_end..num_end + 2)
                && matches!(suf, "st" | "nd" | "rd" | "th")
                && text.as_bytes().get(num_end + 2).is_none_or(|b| !b.is_ascii_alphanumeric())
                && let Ok(n) = text[start..num_end].parse::<u64>()
            {
                return Some((start, num_end + 2, n));
            }
        }
        i += 1;
    }
    None
}

fn find_is_number(text: &str) -> Option<(usize, usize, String)> {
    let mut offset = 0;
    while let Some(pos) = text[offset..].find("is ") {
        let abs = offset + pos + 3;
        let rest = &text[abs..];
        if rest.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            let mut len = 0;
            for &b in rest.as_bytes() {
                if b.is_ascii_digit() || matches!(b, b'_' | b'.') {
                    len += 1;
                } else {
                    break;
                }
            }
            // Skip ISO dates like 2026-11-13 and ordinals like 1st, 2nd, 3rd, 4th
            let tail = rest.get(len..len + 2);
            let is_ordinal = matches!(tail, Some("st" | "nd" | "rd" | "th"));
            if rest.as_bytes().get(len) != Some(&b'-') && !is_ordinal && len > 0 {
                return Some((abs, abs + len, rest[..len].to_owned()));
            }
        }
        offset = abs;
    }
    None
}

fn extract_numbers(s: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || matches!(bytes[i], b'.' | b',' | b'_')) {
                i += 1;
            }
            let tok = s[start..i].trim_end_matches(['.', ',']);
            if let Some(v) = parse_localized_number(tok) {
                out.push(v);
            }
        } else {
            i += 1;
        }
    }
    out
}

fn parse_localized_number(tok: &str) -> Option<f64> {
    let clean = tok.replace('_', "");
    let normalized = if clean.contains(',') && clean.contains('.') {
        if clean.rfind(',') > clean.rfind('.') { clean.replace('.', "").replace(',', ".") } else { clean.replace(',', "") }
    } else if clean.contains(',') {
        let parts: Vec<&str> = clean.split(',').collect();
        if parts.len() == 2 && parts[1].len() != 3 { clean.replace(',', ".") } else { clean.replace(',', "") }
    } else if clean.contains('.') {
        let parts: Vec<&str> = clean.split('.').collect();
        if parts.len() >= 2 && parts[0] != "0" && parts[1..].iter().all(|p| p.len() == 3) {
            clean.replace('.', "")
        } else {
            clean
        }
    } else {
        clean
    };
    normalized.parse::<f64>().ok()
}

fn extract_claim_entities(claim_psefo: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in claim_psefo.lines() {
        let trimmed = line.trim();
        let after_of = trimmed.find("of \"").map(|p| &trimmed[p + 4..]);
        let leading_q = trimmed.strip_prefix('"');
        for cand in [after_of, leading_q].into_iter().flatten() {
            if let Some(end) = cand.find('"') {
                let ent = &cand[..end];
                if ent.len() >= 2 {
                    out.push(ent.to_owned());
                }
            }
        }
    }
    out
}

fn extract_iso_dates(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    for i in 0..b.len().saturating_sub(9) {
        if b[i..i + 4].iter().all(u8::is_ascii_digit)
            && b[i + 4] == b'-'
            && b[i + 5..i + 7].iter().all(u8::is_ascii_digit)
            && b[i + 7] == b'-'
            && b[i + 8..i + 10].iter().all(u8::is_ascii_digit)
        {
            out.push(s[i..i + 10].to_owned());
        }
    }
    out
}

/// Layer 3 alignment checker: deterministic structural verification + optional pure-Rust neural pair classifier.
#[derive(Default)]
pub struct AlignmentChecker {
    pub model: Option<BinaryMlp>,
    pub threshold: f64,
}

impl AlignmentChecker {
    pub fn structural() -> Self {
        Self { model: None, threshold: 0.5 }
    }

    pub fn with_model(model: BinaryMlp, threshold: f64) -> Self {
        Self { model: Some(model), threshold }
    }

    /// Train a pure-Rust neural pair classifier from `(sentence, claim_psefo, aligned)` triples.
    pub fn train(examples: &[(String, String, bool)], cfg: &TrainConfig) -> (Self, TrainMetrics) {
        let feats: Vec<_> = examples.iter().map(|(s, c, y)| (featurize_pair(s, c, cfg.buckets), *y)).collect();
        let (model, metrics) = BinaryMlp::train(&feats, cfg);
        (Self::with_model(model, 0.5), metrics)
    }

    pub fn check(&self, sentence: &str, claim_psefo: &str, entry_tree: &Value) -> AlignmentReport {
        let reading = canonical_reading(entry_tree);
        let mut issues = Vec::new();
        let low = sentence.to_lowercase();
        let tokens = tokenize_words(&low);
        let stripped_ties = strip_tie_phrases(&low);
        let neg_tokens = tokenize_words(&stripped_ties);

        // 1. Entity names referenced in the claim should appear in prose.
        for ent in extract_claim_entities(claim_psefo) {
            if !low.contains(&ent.to_lowercase()) {
                issues.push(format!("entity \"{ent}\" in claim does not appear in prose sentence"));
            }
        }

        // 2. Superlative polarity consistency (highest vs lowest).
        let has_high =
            ["highest", "largest", "most", "maior", "maiores", "líder", "lidera", "pico"].iter().any(|w| low.contains(w));
        let has_low = ["lowest", "smallest", "least", "menor", "menores", "piso"].iter().any(|w| low.contains(w));
        if claim_psefo.contains(" highest") && has_low && !has_high {
            issues.push("superlative polarity mismatch: claim says highest, prose implies lowest".into());
        } else if claim_psefo.contains(" lowest") && has_high && !has_low {
            issues.push("superlative polarity mismatch: claim says lowest, prose implies highest".into());
        }

        // 2b. Movement trend polarity consistency (rise vs fall across EN/PT/ES/FR/DE).
        let ast_dir = entry_tree.get("claim").and_then(|c| c.get("direction")).and_then(Value::as_str);
        let is_rise = ast_dir == Some("rise") || claim_psefo.contains("\n  rise") || claim_psefo.contains(" rise ");
        let is_fall = ast_dir == Some("fall") || claim_psefo.contains("\n  fall") || claim_psefo.contains(" fall ");
        let prose_rise = has_any_word(
            &tokens,
            &[
                "rose",
                "rise",
                "rises",
                "rising",
                "grew",
                "grow",
                "growth",
                "increased",
                "increase",
                "gained",
                "subiu",
                "cresceu",
                "aumentou",
                "elevou",
                "avancou",
                "avançou",
                "alta",
                "subió",
                "creció",
                "aumentó",
                "augmenté",
                "hausse",
                "stieg",
                "wuchs",
            ],
        );
        let prose_fall = has_any_word(
            &tokens,
            &[
                "fell",
                "fall",
                "falls",
                "falling",
                "dropped",
                "drop",
                "declined",
                "decline",
                "decreased",
                "decrease",
                "shrank",
                "caiu",
                "recuou",
                "diminuiu",
                "reduziu",
                "queda",
                "quedas",
                "baixa",
                "cayó",
                "bajó",
                "disminuyó",
                "baissé",
                "chute",
                "diminué",
                "sank",
                "fiel",
            ],
        );
        if is_rise && prose_fall && !prose_rise {
            issues.push("movement polarity mismatch: claim specifies rise, prose implies fall".into());
        } else if is_fall && prose_rise && !prose_fall {
            issues.push("movement polarity mismatch: claim specifies fall, prose implies rise".into());
        }

        // 2c. Comparator direction consistency (higher_than / > / more_than vs lower_than / < / less_than).
        let ast_cmp = entry_tree.get("claim").and_then(|c| c.get("is")).and_then(Value::as_str);
        let ast_op = entry_tree.get("claim").and_then(|c| c.get("op").or_else(|| c.get("kind"))).and_then(Value::as_str);
        let cmp_greater = (matches!(ast_op, Some("compare" | "compare_movements")) && ast_cmp == Some("greater"))
            || claim_psefo.contains("higher_than")
            || claim_psefo.contains("more_than")
            || claim_psefo.contains(" is > ")
            || claim_psefo.contains(" > ")
            || claim_psefo.contains(" >= ");
        let cmp_less = (matches!(ast_op, Some("compare" | "compare_movements")) && ast_cmp == Some("less"))
            || claim_psefo.contains("lower_than")
            || claim_psefo.contains(" is < ")
            || claim_psefo.contains(" < ")
            || claim_psefo.contains(" <= ");
        let prose_greater = has_any_phrase(
            &low,
            &[
                "higher than",
                "more than",
                "greater than",
                "above",
                "exceeds",
                "exceeded",
                "maior que",
                "mais que",
                "mais de",
                "acima de",
                "supera",
                "superou",
                "más que",
                "mayor que",
                "plus de",
                "supérieur",
                "mehr als",
                "über",
                " > ",
                " >= ",
                "\"op\":\">",
                "\"gt\"",
                "\"gte\"",
            ],
        );
        let prose_less = has_any_phrase(
            &low,
            &[
                "lower than",
                "less than",
                "fewer than",
                "below",
                "under",
                "menor que",
                "menos que",
                "menos de",
                "abaixo de",
                "inferior a",
                "menos de",
                "menor que",
                "moins de",
                "inférieur",
                "weniger als",
                "unter",
                " < ",
                " <= ",
                "\"op\":\"<",
                "\"lt\"",
                "\"lte\"",
            ],
        );
        if cmp_greater && prose_less && !prose_greater {
            issues.push("comparator polarity mismatch: claim asserts greater/higher, prose implies lower/less".into());
        } else if cmp_less && prose_greater && !prose_less {
            issues.push("comparator polarity mismatch: claim asserts lower/less, prose implies greater/higher".into());
        }

        // 2c-bis. Rank ordinal consistency (e.g. `1st` vs `#2` / `2nd`)
        if let Some((_, _, claim_rank)) = find_ordinal(claim_psefo) {
            let prose_ranks = extract_prose_ordinals(&low);
            if !prose_ranks.is_empty() && !prose_ranks.contains(&claim_rank) {
                issues.push(format!("rank ordinal mismatch: claim states #{claim_rank}, prose states {prose_ranks:?}"));
            }
        }

        // 2d. Negation inversion guard against semantic reward hacking (`not`/`não`/`sin`/`sans`/`nicht`).
        let prose_neg = has_any_word(
            &neg_tokens,
            &[
                "not", "never", "no", "none", "neither", "nor", "without", "nobody", "não", "nao", "nunca", "jamais", "nem",
                "sem", "nenhum", "nenhuma", "nada", "ninguno", "ningún", "sin", "pas", "aucun", "aucune", "sans", "nicht", "nie",
                "ohne", "kein", "keine",
            ],
        );
        if ast_op == Some("none") {
            if !prose_neg && !has_any_word(&neg_tokens, &["zero", "0"]) {
                issues.push("quantifier polarity mismatch: claim states `none`, prose lacks negative polarity".into());
            }
        } else if prose_neg {
            issues.push("negation polarity mismatch: prose contains negation marker absent from affirmative claim".into());
        }

        // 3. Exact stated numeric value (from AST or directly from `.psefo`) should appear in prose numbers.
        let sent_nums = extract_numbers(sentence);
        let expected_val = entry_tree
            .get("value")
            .and_then(Value::as_f64)
            .or_else(|| find_is_number(claim_psefo).and_then(|(_, _, raw)| parse_localized_number(&raw)));
        if let Some(val) = expected_val
            && !sent_nums.is_empty()
            && !sent_nums.iter().any(|&sn| (sn - val).abs() <= (val.abs() * 1e-4).max(1e-6))
        {
            issues.push(format!("claim value {val} not found among prose numbers {sent_nums:?}"));
        }

        // 4. Calendar dates in claim should appear in prose (ISO or localized).
        for iso in extract_iso_dates(claim_psefo) {
            let (y, m, d) = (&iso[0..4], &iso[5..7], &iso[8..10]);
            let dmy_slash = format!("{d}/{m}/{y}");
            let dmy_dot = format!("{d}.{m}.{y}");
            if !sentence.contains(&iso) && !sentence.contains(&dmy_slash) && !sentence.contains(&dmy_dot) && !sentence.contains(y)
            {
                issues.push(format!("date {iso} in claim not reflected in prose"));
            }
        }

        // 5. Optional pure-Rust neural pair score.
        let neural_score = self.model.as_ref().map(|m| {
            let p = m.predict_pair(sentence, claim_psefo);
            (p * 10_000.0).round() / 10_000.0
        });
        if let Some(p) = neural_score
            && (!p.is_finite() || p < self.threshold)
        {
            issues.push(format!("neural alignment score {p:.3} below threshold {:.2}", self.threshold));
        }

        let struct_score = (1.0 - 0.35 * issues.len() as f64).max(0.0);
        let score = match neural_score {
            Some(p) => ((0.5 * struct_score + 0.5 * p) * 10_000.0).round() / 10_000.0,
            None => (struct_score * 10_000.0).round() / 10_000.0,
        };
        AlignmentReport { aligned: issues.is_empty(), score, canonical_reading: reading, structural_issues: issues, neural_score }
    }
}

fn tokenize_words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect()
}

fn has_any_word(tokens: &[&str], vocab: &[&str]) -> bool {
    tokens.iter().any(|tok| vocab.contains(tok))
}

fn has_any_phrase(low_text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| low_text.contains(p))
}

fn strip_tie_phrases(low_text: &str) -> String {
    let mut s = low_text.to_owned();
    for phrase in ["without ties", "without_ties", "sem empates", "sin empates", "sans égalité", "ohne gleichstand"] {
        s = s.replace(phrase, " ");
    }
    s
}

fn extract_prose_ordinals(low_text: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let bytes = low_text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Match `#N` (e.g. `#1`)
        if bytes[i] == b'#' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1
                && let Ok(n) = low_text[i + 1..j].parse::<u64>()
            {
                out.push(n);
            }
            i = j;
            continue;
        }
        // Match `1st` / `2nd` / `3rd` / `4th`
        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if let Some(suf) = low_text.get(i..i + 2)
                && matches!(suf, "st" | "nd" | "rd" | "th")
                && bytes.get(i + 2).is_none_or(|b| !b.is_ascii_alphanumeric())
                && let Ok(n) = low_text[start..i].parse::<u64>()
            {
                out.push(n);
            }
            continue;
        }
        i += 1;
    }
    out
}
