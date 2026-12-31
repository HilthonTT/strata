//! Moving between items whose names match, without hiding the others.

use strata_core::filter::Matcher;
use strata_core::search::Fuzzy;

use super::Panel;

impl Panel {
    /// The text shown for the item on `row`, which is what is searched.
    fn shown_name(&self, row: usize) -> String {
        match self.entry_at(row) {
            // Nested in a tree, items show their name alone.
            Some(e) if self.is_tree() && self.filter.is_empty() => e.name.clone(),
            Some(e) => self.label(e).into_owned(),
            None => String::new(),
        }
    }

    /// Searches for `query` and moves to the first match from row `origin`
    /// on (wrapping around), or back to `origin` without one. An empty query
    /// ends the search. A bad regex or glob leaves everything as it was.
    pub fn set_search(&mut self, query: &str, origin: usize) -> Result<(), String> {
        self.search = if query.is_empty() { None } else { Some(Matcher::parse_search(query)?) };
        let rows = self.matching_rows();
        let row = rows.iter().find(|&&r| r >= origin).or(rows.first()).copied();
        self.move_to(row.unwrap_or(origin));
        Ok(())
    }

    pub fn is_searching(&self) -> bool {
        self.search.is_some()
    }

    /// The cursor is on a match.
    pub fn hovered_matches(&self) -> bool {
        self.matching_rows().contains(&self.cursor)
    }

    pub fn clear_search(&mut self) -> bool {
        self.search.take().is_some()
    }

    fn matching_rows(&self) -> Vec<usize> {
        let Some(matcher) = &self.search else {
            return Vec::new();
        };
        let names: Vec<String> = (0..self.len()).map(|r| self.shown_name(r)).collect();
        matcher.filter(&mut Fuzzy::default(), names.iter().map(String::as_str)).iter().map(|m| m.index).collect()
    }

    /// Moves to the next (or previous) match, wrapping around. Returns which
    /// match it is, from 1, and how many there are.
    pub fn next_match(&mut self, forward: bool) -> Option<(usize, usize)> {
        let rows = self.matching_rows();
        let at = match forward {
            true => rows.iter().position(|&r| r > self.cursor).unwrap_or(0),
            false => rows.iter().rposition(|&r| r < self.cursor).unwrap_or(rows.len().saturating_sub(1)),
        };
        self.move_to(*rows.get(at)?);
        Some((at + 1, rows.len()))
    }

    /// The characters of the name on `row` that match the search.
    pub fn search_positions(&self, row: usize) -> Vec<u32> {
        let Some(matcher) = &self.search else {
            return Vec::new();
        };
        let name = self.shown_name(row);
        matcher.filter(&mut Fuzzy::default(), [name.as_str()]).pop().map(|m| m.positions).unwrap_or_default()
    }
}
