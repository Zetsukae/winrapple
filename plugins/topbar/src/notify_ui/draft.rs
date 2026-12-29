//! The reply being typed on a card: one line of text with a caret and a selection. Knows nothing of windows.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_DELETE, VK_END, VK_HOME, VK_LEFT, VK_RIGHT};

/// Messages are short here; longer ones are written in the app.
const LIMIT: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Draft {
    pub(crate) text: String,
    pub(crate) caret: usize,
    pub(crate) anchor: usize,
    half: Option<u16>, // the first half of an emoji, which comes as two messages
}

impl Draft {
    pub(crate) fn range(&self) -> std::ops::Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    pub(crate) fn selected(&self) -> &str {
        &self.text[self.range()]
    }

    fn go(&mut self, to: usize, extend: bool) {
        self.caret = to;
        if !extend {
            self.anchor = to;
        }
    }

    /// Puts the caret before the nearest whole character.
    pub(crate) fn point(&mut self, to: usize) {
        if self.text.is_char_boundary(to) {
            self.go(to, false);
        }
    }

    pub(crate) fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.text.len());
    }

    /// Types over the selection; line breaks become spaces.
    pub(crate) fn insert(&mut self, new: &str) {
        let r = self.range();
        let room = LIMIT.saturating_sub(self.text.chars().count() - self.text[r.clone()].chars().count());
        let new: String = new.replace("\r\n", " ").chars().map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c }).filter(|c| !c.is_control()).take(room).collect();
        self.text.replace_range(r.clone(), &new);
        self.go(r.start + new.len(), false);
    }

    pub(crate) fn character(&mut self, unit: u16) {
        if (0xD800..0xDC00).contains(&unit) {
            self.half = Some(unit);
            return;
        }
        let units = self.half.take().filter(|_| (0xDC00..0xE000).contains(&unit)).into_iter().chain([unit]);
        if let Some(Ok(c)) = char::decode_utf16(units).next() && !c.is_control() {
            self.insert(c.encode_utf8(&mut [0; 4]));
        }
    }

    fn step(&self, right: bool, word: bool) -> usize {
        let (left_part, right_part) = self.text.split_at(self.caret);
        match (right, word) {
            (true, false) => self.caret + right_part.chars().next().map_or(0, char::len_utf8),
            (false, false) => self.caret - left_part.chars().next_back().map_or(0, char::len_utf8),
            (true, true) => {
                let rest = right_part.trim_start_matches(|c: char| !c.is_whitespace()).trim_start();
                self.text.len() - rest.len()
            }
            (false, true) => left_part.trim_end().trim_end_matches(|c: char| !c.is_whitespace()).len(),
        }
    }

    /// The keys that move or delete. False: not one of them.
    pub(crate) fn key(&mut self, vk: u16, ctrl: bool, shift: bool) -> bool {
        let r = self.range();
        match vk {
            VK_HOME => self.go(0, shift),
            VK_END => self.go(self.text.len(), shift),
            VK_LEFT if !shift && !r.is_empty() => self.go(r.start, false),
            VK_RIGHT if !shift && !r.is_empty() => self.go(r.end, false),
            VK_LEFT | VK_RIGHT => self.go(self.step(vk == VK_RIGHT, ctrl), shift),
            VK_BACK | VK_DELETE => {
                if r.is_empty() {
                    self.anchor = self.step(vk == VK_DELETE, ctrl);
                }
                self.insert("");
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(s: &str) -> Draft {
        let mut d = Draft::default();
        s.encode_utf16().for_each(|u| d.character(u));
        d
    }

    #[test]
    fn typing_moving_and_deleting_keep_whole_characters() {
        let mut d = typed("Ça 🙂 va");
        assert_eq!(d.text, "Ça 🙂 va");
        d.key(VK_LEFT, true, false);
        d.key(VK_LEFT, false, false);
        d.key(VK_BACK, false, false);
        assert_eq!(d.text, "Ça  va");
        d.key(VK_HOME, false, false);
        d.key(VK_DELETE, false, false);
        assert_eq!((d.text.as_str(), d.caret), ("a  va", 0));
        d.key(VK_END, false, false);
        d.key(VK_BACK, true, false);
        assert_eq!(d.text, "a  ");
    }

    #[test]
    fn a_selection_is_typed_over_and_collapses_to_its_ends() {
        let mut d = typed("one two");
        d.key(VK_LEFT, true, true);
        assert_eq!(d.selected(), "two");
        d.key(VK_RIGHT, false, false);
        assert_eq!((d.caret, d.selected()), (7, ""));
        d.select_all();
        d.insert("a\r\nb\tc\u{7}");
        assert_eq!((d.text.as_str(), d.caret), ("a b c", 5));
    }

    #[test]
    fn the_text_has_an_end_and_control_keys_are_not_text() {
        let mut d = typed("\u{1}\u{8}\r");
        assert!(d.text.is_empty());
        d.insert(&"é".repeat(LIMIT + 5));
        assert_eq!(d.text.chars().count(), LIMIT);
        d.select_all();
        d.insert("x");
        assert_eq!(d.text, "x");
        d.point(9);
        assert_eq!(d.caret, 1);
    }
}
