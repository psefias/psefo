//! The codes of the problems of a text. A code keeps its meaning for ever: programs may rely on it, never on the message.
pub const CODES: [(&str, &str); 15] = [
    ("E001", "the text cannot be split into words: a stray character, an open string, wrong indentation"),
    ("E002", "something else was expected here"),
    ("E003", "the word is right and its value is not possible: a position 0, a sha256 of another length"),
    ("E101", "what is counted, ranked, averaged or measured does not say of which set or place"),
    ("E102", "a rank does not say without_ties or tied_with"),
    ("E103", "a part the statement needs is missing: a limit, a number, a source, a reason, a query"),
    ("E104", "a change does not say points, percent or times"),
    ("E105", "a mean does not say simple or weighted_by"),
    ("E201", "two things that cannot be compared or divided"),
    ("E203", "a name that is not defined; the message has the nearest one"),
    ("E204", "a name or a limit given twice"),
    ("E211", "no entity with that name, or more than one"),
    ("E212", "the size written is not the size of the set"),
    ("E213", "a claim compares a measure over values that were rounded before, and it does not say rounded"),
    ("E401", "a number out of its range: percentile 101, the top 0"),
];
