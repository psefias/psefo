//! A figure, and how it is drawn.
use super::*;

impl<'a> Parser<'a> {
    pub(super) fn figure(&mut self) -> Read<Figure> {
        self.need("shows")?;
        let at_first = self.token().clone();
        let scalar = self.scalar()?;
        let mut others = vec![];
        while self.word("and") {
            others.push(self.scalar()?);
        }
        self.need("by")?;
        let by = self.name("a column")?;
        let over = if self.word("over") { Some(self.name("a column")?) } else { None };
        let (from, to) = if self.word("from") {
            let a = self.cell()?;
            self.need("to")?;
            let b = self.cell()?;
            (Some(a), Some(b))
        } else {
            (None, None)
        };
        let at = self.token().clone();
        let drawn = if self.word("as") {
            let how = self.name("a figure form")?;
            Some(match how.as_str() {
                "line" => Drawn::Line,
                "area" => Drawn::Area,
                "stacked_bars" => Drawn::StackedBars { normalized: self.word("normalized") },
                "diverging" => Drawn::Diverging,
                "slope" => Drawn::Slope,
                "box" => Drawn::Box,
                "waffle" => {
                    let columns = if self.word("columns") {
                        let col_at = self.token().clone();
                        let n = self.integer("how many columns")?;
                        if n == 0 || n > 100 {
                            return Self::fail_at("E401", "waffle columns must be between 1 and 100", &col_at);
                        }
                        Some(n as u32)
                    } else {
                        None
                    };
                    Drawn::Waffle { columns }
                }
                "treemap" => Drawn::Treemap,
                "map" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "map name cannot be empty", &at);
                    }
                    Drawn::Map(name)
                }
                "symbol_map" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "symbol_map name cannot be empty", &at);
                    }
                    Drawn::SymbolMap(name)
                }
                "race" => Drawn::Race,
                "beeswarm" => Drawn::Beeswarm,
                "histogram" => {
                    let bins = if self.word("bins") {
                        let b_at = self.token().clone();
                        let n = self.integer("how many bins")?;
                        if n == 0 || n > 200 {
                            return Self::fail_at("E401", "histogram bins must be between 1 and 200", &b_at);
                        }
                        Some(n as u32)
                    } else {
                        None
                    };
                    Drawn::Histogram { bins }
                }
                "dot_plot" => Drawn::DotPlot,
                "donut" => Drawn::Donut,
                "pie" => Drawn::Pie,
                "marimekko" => Drawn::Marimekko,
                "sankey" => Drawn::Sankey,
                "bubble_map" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "bubble_map name cannot be empty", &at);
                    }
                    Drawn::BubbleMap(name)
                }
                "spike_map" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "spike_map name cannot be empty", &at);
                    }
                    Drawn::SpikeMap(name)
                }
                "horizon" => Drawn::Horizon,
                "calendar_heatmap" => Drawn::CalendarHeatmap,
                "scatter" => Drawn::Scatter,
                "difference" => Drawn::Difference,
                "ridgeline" => Drawn::Ridgeline,
                "pyramid" => Drawn::Pyramid,
                "pack" => Drawn::Pack,
                "partition" => Drawn::Partition,
                "parallel_sets" => Drawn::ParallelSets,
                "cartogram" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "cartogram name cannot be empty", &at);
                    }
                    Drawn::Cartogram(name)
                }
                "hexbin" => Drawn::Hexbin,
                "choropleth" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "choropleth name cannot be empty", &at);
                    }
                    Drawn::Choropleth(name)
                }
                _ => {
                    return Self::fail_at("E002", format!("unknown figure drawing form \"{how}\""), &at);
                }
            })
        } else {
            None
        };
        let mut classes: Vec<Num> = vec![];
        let classes_at = self.token().clone();
        if self.word("classes") {
            if !matches!(drawn, Some(Drawn::Map(_) | Drawn::Choropleth(_))) {
                return Self::fail_at(
                    "E002",
                    "classes colour a map: write them after as choropleth \"…\" or as map \"…\"",
                    &classes_at,
                );
            }
            classes = self.list(|p| p.number("where a class ends").map(Num))?;
            if classes.windows(2).any(|w| w[0].0 >= w[1].0) {
                return Self::fail_at("E003", "the limits of the classes increase: classes 10, 20, 50", &classes_at);
            }
        }
        if drawn == Some(Drawn::Slope) {
            if over.is_none() || from.is_none() || to.is_none() {
                return Self::fail_at(
                    "E002",
                    "a slope figure compares two points: write \"by <col> over <period> from <a> to <b> as slope\"",
                    &at,
                );
            }
        } else if drawn == Some(Drawn::Race) {
            if over.is_none() {
                return Self::fail_at(
                    "E002",
                    "a race figure animates over a period column: write \"by <col> over <period> as race\"",
                    &at,
                );
            }
        } else if drawn.is_some() && over.is_some() && !matches!(drawn, Some(Drawn::Horizon | Drawn::Difference)) {
            return Self::fail_at(
                "E002",
                "a figure over a column is a line, area, slope, race, horizon or difference: it takes no other \"as\"",
                &at,
            );
        }
        let requires_multi = drawn.as_ref().is_some_and(Drawn::multi_measure);
        let allows_multi = drawn.as_ref().is_some_and(Drawn::allows_multi_measure);
        if requires_multi && others.is_empty() {
            let why = "this figure form compares multiple measures: write `figure shows a and b by <col> as <form>`";
            return Self::fail_at("E002", why, &at_first);
        }
        if !others.is_empty() && !allows_multi {
            let why = "multiple measures (`a and b`) require `as line`, `as area`, `as stacked_bars`, `as marimekko`, `as difference`, `as pyramid` or `as scatter`";
            return Self::fail_at("E002", why, &at_first);
        }
        if !others.is_empty() && over.is_some() {
            return Self::fail_at("E002", "a figure with multiple measures (`a and b`) cannot also declare `over`", &at_first);
        }
        for (i, other) in others.iter().enumerate() {
            if *other == scalar || others[..i].contains(other) {
                return Self::fail_at("E204", format!("\"{}\" is shown twice", other.measure), &at_first);
            }
            let unit = |s: &Scalar| self.vocabulary.measures.get(&s.measure).map(|m| (m.unit.clone(), m.base.clone()));
            if unit(other) != unit(&scalar) {
                let why =
                    format!("\"{}\" and \"{}\" are not in one unit: they are no parts of a whole", scalar.measure, other.measure);
                return Self::fail_at("E201", why, &at_first);
            }
        }
        let titles = if self.is_language() { self.in_languages("the title of the figure")? } else { Names::new() };
        let (mut highlight, mut words, mut says, mut note) = (vec![], IndexMap::new(), IndexMap::new(), Names::new());
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("highlight") {
                if !highlight.is_empty() {
                    return Self::fail_at("E204", "a figure has one highlight list", &at);
                }
                let list = self.list(|p| p.string("an entity to highlight"))?;
                if let Some(twice) = list.iter().enumerate().find_map(|(i, x)| list[..i].contains(x).then_some(x)) {
                    return Self::fail_at("E204", format!("\"{twice}\" is highlighted twice"), &at);
                }
                highlight = list;
            } else if self.word("words") {
                let column = self.name("a column")?;
                if column != by && over.as_ref() != Some(&column) {
                    return Self::fail_at("E203", format!("the figure is not by \"{column}\" nor over it"), &at);
                }
                if words.insert(column.clone(), self.in_languages("the name of the column")?).is_some() {
                    return Self::fail_at("E204", format!("\"{column}\" is named twice"), &at);
                }
            } else if self.word("says") {
                let word = self.string("a word of the data")?;
                if says.insert(word.clone(), self.in_languages("how each language says it")?).is_some() {
                    return Self::fail_at("E204", format!("\"{word}\" is said twice"), &at);
                }
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a figure has one note", &at);
                }
                note = self.in_languages("the note of the figure")?;
            } else {
                return self
                    .fail("E002", format!("inside a figure, expected highlight, words, says or note, found {}", self.seen()));
            }
        }
        Ok(Figure { scalar, others, drawn, by, over, from, to, classes, titles, highlight, words, says, note })
    }
}
