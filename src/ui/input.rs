use gpui::{Context, FocusHandle};
use std::fmt::Debug;

pub(super) const MAX_INPUT_HISTORY: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum InputField {
    Url,
    TrimStart,
    TrimEnd,
    Folder,
    PlaylistSearch,
}

pub(super) fn trim_inserted_text(field: InputField, text: &str) -> &str {
    if field == InputField::Url {
        text.trim()
    } else {
        text.trim_matches(|character: char| character.is_control())
    }
}

pub(super) struct InputFocusHandles {
    pub(super) url: FocusHandle,
    pub(super) trim_start: FocusHandle,
    pub(super) trim_end: FocusHandle,
    pub(super) folder: FocusHandle,
    pub(super) playlist_search: FocusHandle,
}

impl InputFocusHandles {
    pub(super) fn new<T: 'static>(cx: &mut Context<T>) -> Self {
        Self {
            url: cx.focus_handle(),
            trim_start: cx.focus_handle(),
            trim_end: cx.focus_handle(),
            folder: cx.focus_handle(),
            playlist_search: cx.focus_handle(),
        }
    }

    pub(super) fn get(&self, field: InputField) -> &FocusHandle {
        match field {
            InputField::Url => &self.url,
            InputField::TrimStart => &self.trim_start,
            InputField::TrimEnd => &self.trim_end,
            InputField::Folder => &self.folder,
            InputField::PlaylistSearch => &self.playlist_search,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct InputSnapshot {
    pub(super) text: String,
    pub(super) cursor: usize,
}

#[derive(Default)]
pub(super) struct InputHistory {
    undo: Vec<InputSnapshot>,
    redo: Vec<InputSnapshot>,
}

impl InputHistory {
    pub(super) fn record(&mut self, text: &str, cursor: usize) {
        if self
            .undo
            .last()
            .is_some_and(|last| last.text == text && last.cursor == cursor)
        {
            self.redo.clear();
            return;
        }
        self.undo.push(InputSnapshot {
            text: text.to_owned(),
            cursor,
        });
        if self.undo.len() > MAX_INPUT_HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub(super) fn undo(
        &mut self,
        current_text: &str,
        current_cursor: usize,
    ) -> Option<InputSnapshot> {
        let prev = self.undo.pop()?;
        self.redo.push(InputSnapshot {
            text: current_text.to_owned(),
            cursor: current_cursor,
        });
        Some(prev)
    }

    pub(super) fn redo(
        &mut self,
        current_text: &str,
        current_cursor: usize,
    ) -> Option<InputSnapshot> {
        let next = self.redo.pop()?;
        self.undo.push(InputSnapshot {
            text: current_text.to_owned(),
            cursor: current_cursor,
        });
        Some(next)
    }
}

#[derive(Default)]
pub(super) struct InputHistories {
    pub(super) url: InputHistory,
    pub(super) trim_start: InputHistory,
    pub(super) trim_end: InputHistory,
    pub(super) folder: InputHistory,
    pub(super) playlist_search: InputHistory,
}

impl InputHistories {
    pub(super) fn get_mut(&mut self, field: InputField) -> &mut InputHistory {
        match field {
            InputField::Url => &mut self.url,
            InputField::TrimStart => &mut self.trim_start,
            InputField::TrimEnd => &mut self.trim_end,
            InputField::Folder => &mut self.folder,
            InputField::PlaylistSearch => &mut self.playlist_search,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{InputField, trim_inserted_text};

    #[test]
    fn trims_surrounding_whitespace_from_pasted_urls() {
        assert_eq!(
            trim_inserted_text(InputField::Url, "  https://youtu.be/example\r\n"),
            "https://youtu.be/example"
        );
    }
}
