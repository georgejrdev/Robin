//! The language selector's list model.
//!
//! The list holds the 159 languages from `robin-core`, filtered by a needle and
//! sorted by English display name (Appendix A: "the selector renders
//! alphabetically by display name"). Scrolling is derived from the selection so
//! the renderer never mutates state while drawing, and the scrollbar geometry is
//! a pure function of the visible rows (R25, R26, AC-30).

use robin_core::config::LanguageSlot;
use robin_core::language::{self, Language, LanguageCode};

/// The proportion of the viewport a thumb occupies, as a cell range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scrollbar {
    /// First row of the thumb, relative to the track.
    pub thumb_start: usize,
    /// Number of rows the thumb covers; always at least one.
    pub thumb_len: usize,
    /// Number of rows in the track.
    pub track_len: usize,
}

/// Filter text, selection, and scroll position of one language list.
#[derive(Debug, Clone)]
pub struct LanguageListState {
    slot: LanguageSlot,
    filter: String,
    entries: Vec<&'static Language>,
    selected: usize,
    anchor: usize,
}

impl LanguageListState {
    /// Opens a list for `slot`, positioned on `current` (D65).
    pub fn new(slot: LanguageSlot, current: &LanguageCode) -> Self {
        let entries = sorted_all();
        let selected = entries
            .iter()
            .position(|language| language.code() == current)
            .unwrap_or(0);

        Self {
            slot,
            filter: String::new(),
            entries,
            selected,
            // Put the current value near the top third instead of the very top,
            // so both directions are visible. The renderer clamps this.
            anchor: selected.saturating_sub(5),
        }
    }

    /// Returns which selector opened the list.
    pub fn slot(&self) -> LanguageSlot {
        self.slot
    }

    /// Returns the current filter text.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Returns the filtered, alphabetically sorted entries.
    pub fn entries(&self) -> &[&'static Language] {
        &self.entries
    }

    /// Returns the selected index, always inside `entries` when non-empty.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Returns the selected language, when the filter matched anything.
    pub fn selected_language(&self) -> Option<&'static Language> {
        self.entries.get(self.selected).copied()
    }

    /// Appends a character to the filter and resets the selection to the top
    /// match.
    pub fn push_filter(&mut self, character: char) {
        if character.is_control() {
            return;
        }

        self.filter.push(character);
        self.refilter();
    }

    /// Removes the last filter character.
    pub fn pop_filter(&mut self) {
        if self.filter.pop().is_some() {
            self.refilter();
        }
    }

    /// Clears the filter.
    pub fn clear_filter(&mut self) {
        if !self.filter.is_empty() {
            self.filter.clear();
            self.refilter();
        }
    }

    /// Moves the selection by `delta`, clamped to the entries.
    pub fn move_by(&mut self, delta: isize) {
        if self.entries.is_empty() {
            return;
        }

        let last = self.entries.len() - 1;
        self.selected = if delta.is_negative() {
            self.selected.saturating_sub(delta.unsigned_abs())
        } else {
            (self.selected + delta as usize).min(last)
        };
    }

    /// Moves the selection by one page.
    pub fn page(&mut self, pages: isize, viewport: usize) {
        let page = viewport.max(1) as isize;
        self.move_by(pages.saturating_mul(page));
    }

    /// Moves the selection to the first entry.
    pub fn to_start(&mut self) {
        self.selected = 0;
    }

    /// Moves the selection to the last entry.
    pub fn to_end(&mut self) {
        self.selected = self.entries.len().saturating_sub(1);
    }

    /// Returns the first visible row for a viewport of `viewport` rows, keeping
    /// the selection on screen.
    pub fn visible_offset(&self, viewport: usize) -> usize {
        if viewport == 0 || self.entries.is_empty() {
            return 0;
        }

        let max_offset = self.entries.len().saturating_sub(viewport);
        let mut offset = self.anchor.min(max_offset);

        if self.selected < offset {
            offset = self.selected;
        } else if self.selected >= offset + viewport {
            offset = self.selected + 1 - viewport;
        }

        offset.min(max_offset)
    }

    /// Returns the scrollbar geometry when the filtered set does not fit
    /// (D69, AC-30).
    pub fn scrollbar(&self, viewport: usize) -> Option<Scrollbar> {
        let total = self.entries.len();
        if viewport == 0 || total <= viewport {
            return None;
        }

        let thumb_len = (viewport.saturating_mul(viewport) / total)
            .max(1)
            .min(viewport);
        let max_offset = total - viewport;
        let track = viewport - thumb_len;
        let offset = self.visible_offset(viewport);
        let thumb_start = offset.saturating_mul(track) / max_offset;

        Some(Scrollbar {
            thumb_start,
            thumb_len,
            track_len: viewport,
        })
    }

    fn refilter(&mut self) {
        self.entries = language::search(&self.filter);
        self.entries.sort_by(|left, right| {
            left.english_name()
                .cmp(right.english_name())
                .then_with(|| left.code().cmp(right.code()))
        });
        self.selected = 0;
        self.anchor = 0;
    }
}

fn sorted_all() -> Vec<&'static Language> {
    let mut entries: Vec<&'static Language> = language::all().iter().collect();
    entries.sort_by(|left, right| {
        left.english_name()
            .cmp(right.english_name())
            .then_with(|| left.code().cmp(right.code()))
    });
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brazilian() -> LanguageCode {
        language::find("pt-BR")
            .expect("pt-BR exists")
            .code()
            .clone()
    }

    fn state() -> LanguageListState {
        LanguageListState::new(LanguageSlot::Target, &brazilian())
    }

    #[test]
    fn should_open_on_the_current_value_when_languages_are_sorted() {
        // Act
        let list = state();

        // Assert
        assert_eq!(list.entries()[list.selected()].code().as_str(), "pt-BR");
    }

    #[test]
    fn should_sort_by_english_name_when_the_list_opens() {
        // Act
        let list = state();
        let first = list.entries()[0].english_name();
        let last = list.entries()[list.entries().len() - 1].english_name();

        // Assert
        assert_eq!(first, "Afrikaans");
        assert_eq!(last, "Zulu");
    }

    #[test]
    fn should_narrow_to_brazil_when_the_filter_is_braz() {
        // Arrange
        let mut list = state();

        // Act
        for character in "braz".chars() {
            list.push_filter(character);
        }

        // Assert
        assert_eq!(list.entries().len(), 1);
        assert_eq!(
            list.selected_language().map(Language::code),
            Some(&brazilian())
        );
    }

    #[test]
    fn should_restore_the_full_list_when_the_filter_is_removed() {
        // Arrange
        let mut list = state();
        list.push_filter('b');
        list.push_filter('r');

        // Act
        list.pop_filter();
        list.pop_filter();

        // Assert
        assert_eq!(list.entries().len(), 159);
    }

    #[test]
    fn should_keep_the_selection_inside_the_entries() {
        // Arrange
        let mut list = state();

        // Act
        list.to_end();
        list.move_by(1);

        // Assert
        assert_eq!(list.selected(), 158);
        assert_eq!(list.entries()[158].code().as_str(), "zu");
    }

    #[test]
    fn should_reach_zulu_when_end_is_pressed() {
        // Arrange
        let mut list = state();

        // Act
        list.to_end();

        // Assert
        assert_eq!(
            list.selected_language().map(Language::english_name),
            Some("Zulu")
        );
    }

    #[test]
    fn should_report_no_scrollbar_when_the_entries_fit() {
        // Arrange
        let mut list = state();
        for character in "chinese".chars() {
            list.push_filter(character);
        }

        // Act
        let scrollbar = list.scrollbar(20);

        // Assert
        assert_eq!(list.entries().len(), 3);
        assert!(scrollbar.is_none());
    }

    #[test]
    fn should_report_a_scrollbar_when_the_entries_overflow() {
        // Arrange
        let list = state();

        // Act
        let scrollbar = list
            .scrollbar(20)
            .expect("159 entries do not fit in 20 rows");

        // Assert: the list opens scrolled to the current value (D65), so the
        // thumb is proportional but not at the top.
        assert_eq!(scrollbar.track_len, 20);
        assert!(scrollbar.thumb_len >= 1);
        assert!(scrollbar.thumb_len < scrollbar.track_len);
        assert!(scrollbar.thumb_start > 0);
        assert!(scrollbar.thumb_start + scrollbar.thumb_len <= scrollbar.track_len);
    }

    #[test]
    fn should_put_the_thumb_at_the_bottom_when_end_is_reached() {
        // Arrange
        let mut list = state();
        list.to_end();

        // Act
        let scrollbar = list.scrollbar(20).expect("the list overflows");

        // Assert
        assert_eq!(scrollbar.thumb_start + scrollbar.thumb_len, 20);
    }

    #[test]
    fn should_keep_the_selected_row_visible_when_moving_to_the_end() {
        // Arrange
        let mut list = state();

        // Act
        list.to_end();
        let offset = list.visible_offset(10);

        // Assert
        assert_eq!(offset, 149);
        assert!(list.selected() >= offset);
        assert!(list.selected() < offset + 10);
    }
}
