use gpui::{
    ClickEvent, ClipboardItem, Context, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PathPromptOptions, SharedString, TextRun, Window, canvas, div, prelude::*, px,
    rgb,
};
use sagami_dlp_i18n::{Language, translate};
use sagami_youtube_downloader::{
    config::{AppConfig, AudioQuality, FilenameTemplate, HistoryEntry, OutputFormat},
    downloader::{
        self, AudioLanguageOption, DownloadEvent, DownloadRequest, PlaylistProgress,
        PlaylistSelection, ProgressInfo, RunningDownload, SubtitleLanguageOption,
    },
    error::AppError,
    playlist::{self, PlaylistInfo},
    update::{self, AppUpdateStatus, ReleaseInfo, UpdateResult},
};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    sync::mpsc::{self, TryRecvError},
    time::{Duration, Instant},
};

mod components;
mod input;
mod playlist_dialog;
mod screen;

use input::InputField;
use input::trim_inserted_text;
use input::{
    InputFocusHandles, InputHistories, InputLayoutStates, InputSnapshot, SharedInputLayoutStates,
};
#[cfg(test)]
use input::{InputHistory, MAX_INPUT_HISTORY};
use playlist_dialog::{PlaylistDialogState, PlaylistSortMode, invert_visible_selection};

const BACKGROUND: u32 = 0x0C1016;
const CARD: u32 = 0x151B24;
const HISTORY_CARD: u32 = 0x121821;
const FIELD: u32 = 0x10161E;
const BORDER: u32 = 0x252F3B;
const PANEL_BORDER: u32 = 0x2B3745;
const HOVER: u32 = 0x202B38;
const TEXT: u32 = 0xEEF2F7;
const MUTED: u32 = 0x9AA8B8;
const BLUE: u32 = 0x4B8DFF;
const STOP: u32 = 0xDC2626;
const DISABLED: u32 = 0x23262E;
const SELECTION: u32 = 0x2B4C8C;
const GREEN: u32 = 0x34D399;
const GREEN_BG: u32 = 0x0F2A22;
const GREEN_BORDER: u32 = 0x1F5F46;
const RED: u32 = 0xF87171;
const RED_BG: u32 = 0x2A1417;
const RED_BORDER: u32 = 0x6B2229;

const QUALITY_OPTIONS: [&str; 7] = ["Best", "2160p", "1440p", "1080p", "720p", "480p", "360p"];
const FPS_OPTIONS: [&str; 4] = ["Any", "60 fps", "30 fps", "24 fps"];
const MAX_HISTORY: usize = 15;

pub(super) struct LastDownloadOutput {
    pub(super) path: PathBuf,
    pub(super) is_collection: bool,
    pub(super) count: usize,
    pub(super) elapsed: Duration,
}

impl Clone for LastDownloadOutput {
    fn clone(&self) -> Self {
        Self {
            path: self.path.clone(),
            is_collection: self.is_collection,
            count: self.count,
            elapsed: self.elapsed,
        }
    }
}

pub struct DownloaderApp {
    input_focus_handles: InputFocusHandles,
    input_histories: InputHistories,
    config: AppConfig,
    url: String,
    trim_start: String,
    trim_end: String,
    folder: String,
    trimming_enabled: bool,
    create_collection_folder: bool,
    video_quality: String,
    video_fps: String,
    output_format: OutputFormat,
    audio_quality: AudioQuality,
    audio_language: String,
    audio_languages: Vec<AudioLanguageOption>,
    audio_languages_url: String,
    audio_language_picker_open: bool,
    fetching_audio_languages: bool,
    subtitles_enabled: bool,
    subtitle_language: String,
    subtitle_languages: Vec<SubtitleLanguageOption>,
    subtitle_languages_url: String,
    subtitle_language_picker_open: bool,
    fetching_subtitle_languages: bool,
    filename_template: FilenameTemplate,
    advanced_settings_open: bool,
    advanced_settings_closing: bool,
    advanced_settings_anim_seq: usize,
    active_input: Option<InputField>,
    cursor: usize,
    selection_anchor: Option<usize>,
    selecting_all: bool,
    is_mouse_selecting: bool,
    input_layout_states: SharedInputLayoutStates,
    binaries_ready: bool,
    downloading: bool,
    fetching_playlist: bool,
    updating_yt_dlp: bool,
    startup_check_started: bool,
    checking_app_update: bool,
    updating_app: bool,
    available_app_update: Option<ReleaseInfo>,
    playlist_search: String,
    playlist_dialog: Option<PlaylistDialogState>,
    progress_info: Option<ProgressInfo>,
    playlist_progress: Option<PlaylistProgress>,
    status: String,
    status_is_error: bool,
    error_detail: Option<String>,
    error_detail_open: bool,
    last_output: Option<LastDownloadOutput>,
    active_download_is_collection: bool,
    download_started_at: Option<Instant>,
    running_download: Option<RunningDownload>,
}

impl DownloaderApp {
    fn t(&self, key: &str) -> String {
        translate(self.config.language, key).to_owned()
    }

    fn set_language(&mut self, language: Language, cx: &mut Context<Self>) {
        self.config.language = language;
        self.persist_settings();
        cx.notify();
    }

    pub fn new(cx: &mut Context<Self>, config: AppConfig) -> Self {
        let binaries_ready = downloader::binaries_ready();
        let audio_language = normalize_saved_audio_language(&config.audio_language);
        Self {
            input_focus_handles: InputFocusHandles::new(cx),
            input_histories: InputHistories::default(),
            url: String::new(),
            trim_start: config.trim_start.clone(),
            trim_end: config.trim_end.clone(),
            folder: config.download_directory.to_string_lossy().into_owned(),
            trimming_enabled: config.trim_enabled,
            create_collection_folder: config.create_collection_folder,
            video_quality: config.video_quality.clone(),
            video_fps: config.video_fps.clone(),
            output_format: config.output_format,
            audio_quality: config.audio_quality,
            audio_language,
            audio_languages: vec![AudioLanguageOption {
                code: String::new(),
                label: "自動".to_owned(),
            }],
            audio_languages_url: String::new(),
            audio_language_picker_open: false,
            fetching_audio_languages: false,
            subtitles_enabled: config.subtitles_enabled,
            subtitle_language: config.subtitle_language.clone(),
            subtitle_languages: Vec::new(),
            subtitle_languages_url: String::new(),
            subtitle_language_picker_open: false,
            fetching_subtitle_languages: false,
            filename_template: config.filename_template,
            advanced_settings_open: false,
            advanced_settings_closing: false,
            advanced_settings_anim_seq: 0,
            config,
            active_input: None,
            cursor: 0,
            selection_anchor: None,
            selecting_all: false,
            is_mouse_selecting: false,
            input_layout_states: Rc::new(RefCell::new(InputLayoutStates::default())),
            binaries_ready,
            downloading: false,
            fetching_playlist: false,
            updating_yt_dlp: false,
            startup_check_started: false,
            checking_app_update: false,
            updating_app: false,
            available_app_update: None,
            playlist_search: String::new(),
            playlist_dialog: None,
            progress_info: None,
            playlist_progress: None,
            status: if binaries_ready {
                "準備完了".to_owned()
            } else {
                "yt-dlp または ffmpeg が見つかりません".to_owned()
            },
            status_is_error: !binaries_ready,
            error_detail: None,
            error_detail_open: false,
            last_output: None,
            active_download_is_collection: false,
            download_started_at: None,
            running_download: None,
        }
    }

    // ---------- 入力欄 ----------

    fn field_value(&self, field: InputField) -> &str {
        match field {
            InputField::Url => &self.url,
            InputField::TrimStart => &self.trim_start,
            InputField::TrimEnd => &self.trim_end,
            InputField::Folder => &self.folder,
            InputField::PlaylistSearch => &self.playlist_search,
        }
    }

    fn field_value_mut(&mut self, field: InputField) -> &mut String {
        match field {
            InputField::Url => &mut self.url,
            InputField::TrimStart => &mut self.trim_start,
            InputField::TrimEnd => &mut self.trim_end,
            InputField::Folder => &mut self.folder,
            InputField::PlaylistSearch => &mut self.playlist_search,
        }
    }

    fn field_order(&self) -> Vec<InputField> {
        let mut order = vec![InputField::Url];
        if self.trimming_enabled {
            order.extend([InputField::TrimStart, InputField::TrimEnd]);
        }
        order.push(InputField::Folder);
        order
    }

    fn persist_if_needed(&mut self, field: InputField) {
        if matches!(
            field,
            InputField::TrimStart | InputField::TrimEnd | InputField::Folder
        ) {
            self.persist_settings();
        }
    }

    fn record_undo(&mut self, field: InputField) {
        let text = self.field_value(field).to_owned();
        let cursor = self.cursor.min(text.len());
        self.input_histories.get_mut(field).record(&text, cursor);
    }

    fn apply_snapshot(
        &mut self,
        field: InputField,
        snapshot: InputSnapshot,
        cx: &mut Context<Self>,
    ) {
        let cursor = snapshot.cursor.min(snapshot.text.len());
        *self.field_value_mut(field) = snapshot.text;
        self.cursor = cursor;
        self.selection_anchor = None;
        self.selecting_all = false;
        self.persist_if_needed(field);
        cx.notify();
    }

    fn undo_input(&mut self, field: InputField, cx: &mut Context<Self>) {
        let current_text = self.field_value(field).to_owned();
        let current_cursor = self.cursor.min(current_text.len());
        if let Some(prev) = self
            .input_histories
            .get_mut(field)
            .undo(&current_text, current_cursor)
        {
            self.apply_snapshot(field, prev, cx);
        }
    }

    fn redo_input(&mut self, field: InputField, cx: &mut Context<Self>) {
        let current_text = self.field_value(field).to_owned();
        let current_cursor = self.cursor.min(current_text.len());
        if let Some(next) = self
            .input_histories
            .get_mut(field)
            .redo(&current_text, current_cursor)
        {
            self.apply_snapshot(field, next, cx);
        }
    }

    fn focus_input(&mut self, field: InputField, window: &mut Window, cx: &mut Context<Self>) {
        self.active_input = Some(field);
        self.cursor = self.field_value(field).len();
        self.selection_anchor = None;
        self.selecting_all = false;
        self.is_mouse_selecting = false;
        window.focus(self.input_focus_handles.get(field));
        cx.notify();
    }

    fn selection_range(&self, field: InputField) -> Option<std::ops::Range<usize>> {
        input::selection_range(
            self.field_value(field).len(),
            self.cursor,
            self.selection_anchor,
            self.selecting_all,
        )
    }

    fn clear_selection(&mut self) {
        self.selection_anchor = None;
        self.selecting_all = false;
        self.is_mouse_selecting = false;
    }

    fn index_for_mouse_position(
        &self,
        field: InputField,
        position: gpui::Point<gpui::Pixels>,
    ) -> usize {
        let states = self.input_layout_states.borrow();
        let layout = states.get(field).borrow();
        let (Some(bounds), Some(line)) = (layout.bounds, layout.line.clone()) else {
            return self.cursor;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.field_value(field).len();
        }
        line.closest_index_for_x(position.x - bounds.left())
            .min(self.field_value(field).len())
    }

    fn on_input_mouse_down(
        &mut self,
        field: InputField,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_input = Some(field);
        self.selecting_all = false;
        window.focus(self.input_focus_handles.get(field));
        let index = self.index_for_mouse_position(field, event.position);
        if event.modifiers.shift {
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some(self.cursor);
            }
        } else {
            self.selection_anchor = Some(index);
        }
        self.cursor = index;
        self.is_mouse_selecting = true;
        cx.notify();
    }

    fn on_input_mouse_move(
        &mut self,
        field: InputField,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_input == Some(field) && self.is_mouse_selecting {
            self.cursor = self.index_for_mouse_position(field, event.position);
            cx.notify();
        }
    }

    fn on_input_mouse_up(
        &mut self,
        _field: InputField,
        _: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_mouse_selecting {
            self.is_mouse_selecting = false;
            if self.selection_anchor == Some(self.cursor) {
                self.clear_selection();
            }
            cx.notify();
        }
    }

    fn replace_selected_text(&mut self, field: InputField, text: &str, cx: &mut Context<Self>) {
        let range = self.selection_range(field);
        self.record_undo(field);
        let mut cursor = self.cursor;
        self.clear_selection();
        let value = self.field_value_mut(field);
        if let Some(range) = range {
            cursor = range.start;
            value.replace_range(range, "");
        }
        cursor = cursor.min(value.len());
        while !value.is_char_boundary(cursor) {
            cursor -= 1;
        }
        value.insert_str(cursor, text);
        self.cursor = cursor + text.len();
        self.persist_if_needed(field);
        cx.notify();
    }

    fn type_into(&mut self, field: InputField, text: &str, cx: &mut Context<Self>) {
        let text = trim_inserted_text(field, text);
        if text.is_empty() && self.selection_range(field).is_none() {
            self.clear_selection();
            return;
        }
        self.replace_selected_text(field, text, cx);
    }

    fn handle_key(
        &mut self,
        field: InputField,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_input != Some(field) {
            return;
        }

        let key = event.keystroke.key.as_str();
        let ctrl_only = event.keystroke.modifiers.control && !event.keystroke.modifiers.alt;
        if ctrl_only && key.eq_ignore_ascii_case("a") {
            self.selection_anchor = None;
            self.selecting_all = true;
            self.cursor = self.field_value(field).len();
            cx.notify();
            return;
        }
        if ctrl_only && key.eq_ignore_ascii_case("c") {
            let value = self.field_value(field);
            if let Some(range) = self.selection_range(field) {
                cx.write_to_clipboard(ClipboardItem::new_string(value[range].to_owned()));
            }
            return;
        }
        if ctrl_only && key.eq_ignore_ascii_case("x") {
            let value = self.field_value(field);
            if let Some(range) = self.selection_range(field) {
                cx.write_to_clipboard(ClipboardItem::new_string(value[range].to_owned()));
                self.replace_selected_text(field, "", cx);
            }
            return;
        }
        if ctrl_only && key.eq_ignore_ascii_case("v") {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                self.type_into(field, &text.replace(['\r', '\n'], " "), cx);
            }
            return;
        }
        if ctrl_only && key.eq_ignore_ascii_case("z") {
            if event.keystroke.modifiers.shift {
                self.redo_input(field, cx);
            } else {
                self.undo_input(field, cx);
            }
            return;
        }
        if ctrl_only && key.eq_ignore_ascii_case("y") {
            self.redo_input(field, cx);
            return;
        }

        match key.to_ascii_lowercase().as_str() {
            "enter" => {
                if field != InputField::PlaylistSearch {
                    self.begin_download(window, cx);
                }
            }
            "escape" => {
                self.active_input = None;
                self.clear_selection();
                cx.notify();
            }
            "tab" => {
                let order = self.field_order();
                let position = order.iter().position(|item| *item == field).unwrap_or(0);
                self.focus_input(order[(position + 1) % order.len()], window, cx);
            }
            "backspace" => {
                if self.selection_range(field).is_some() {
                    self.replace_selected_text(field, "", cx);
                } else {
                    let mut cursor = self.cursor;
                    if cursor > 0 && !self.field_value(field).is_empty() {
                        self.record_undo(field);
                    }
                    self.clear_selection();
                    let value = self.field_value_mut(field);
                    let start = value[..cursor]
                        .char_indices()
                        .last()
                        .map_or(0, |(index, _)| index);
                    if start < cursor {
                        value.replace_range(start..cursor, "");
                        cursor = start;
                    }
                    self.cursor = cursor;
                    self.persist_if_needed(field);
                    cx.notify();
                }
            }
            "delete" => {
                if self.selection_range(field).is_some() {
                    self.replace_selected_text(field, "", cx);
                } else {
                    let cursor = self.cursor;
                    if cursor < self.field_value(field).len() {
                        self.record_undo(field);
                    }
                    self.clear_selection();
                    let value = self.field_value_mut(field);
                    if cursor < value.len() {
                        let end = cursor + value[cursor..].chars().next().map_or(0, char::len_utf8);
                        value.replace_range(cursor..end, "");
                    }
                    self.persist_if_needed(field);
                    cx.notify();
                }
            }
            "left" => {
                let value = self.field_value(field).to_owned();
                if event.keystroke.modifiers.shift {
                    if self.selecting_all {
                        self.selection_anchor = Some(self.field_value(field).len());
                        self.selecting_all = false;
                    } else if self.selection_anchor.is_none() {
                        self.selection_anchor = Some(self.cursor);
                    }
                    self.cursor = value[..self.cursor.min(value.len())]
                        .char_indices()
                        .last()
                        .map_or(0, |(index, _)| index);
                } else if let Some(range) = self.selection_range(field) {
                    self.cursor = range.start;
                    self.clear_selection();
                } else {
                    self.cursor = value[..self.cursor.min(value.len())]
                        .char_indices()
                        .last()
                        .map_or(0, |(index, _)| index);
                    self.clear_selection();
                }
                cx.notify();
            }
            "right" => {
                let value = self.field_value(field).to_owned();
                let cursor = self.cursor.min(value.len());
                if event.keystroke.modifiers.shift {
                    if self.selecting_all {
                        self.selection_anchor = Some(0);
                        self.selecting_all = false;
                    } else if self.selection_anchor.is_none() {
                        self.selection_anchor = Some(self.cursor);
                    }
                    self.cursor = cursor + value[cursor..].chars().next().map_or(0, char::len_utf8);
                } else if let Some(range) = self.selection_range(field) {
                    self.cursor = range.end;
                    self.clear_selection();
                } else {
                    self.cursor = cursor + value[cursor..].chars().next().map_or(0, char::len_utf8);
                    self.clear_selection();
                }
                cx.notify();
            }
            "home" => {
                if event.keystroke.modifiers.shift {
                    if self.selecting_all {
                        self.selection_anchor = Some(self.field_value(field).len());
                        self.selecting_all = false;
                    } else if self.selection_anchor.is_none() {
                        self.selection_anchor = Some(self.cursor);
                    }
                } else {
                    self.clear_selection();
                }
                self.cursor = 0;
                cx.notify();
            }
            "end" => {
                if event.keystroke.modifiers.shift {
                    if self.selecting_all {
                        self.selection_anchor = Some(0);
                        self.selecting_all = false;
                    } else if self.selection_anchor.is_none() {
                        self.selection_anchor = Some(self.cursor);
                    }
                } else {
                    self.clear_selection();
                }
                self.cursor = self.field_value(field).len();
                cx.notify();
            }
            _ => {
                if !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.alt
                    && let Some(text) = event.keystroke.key_char.as_deref()
                    && !text.chars().any(char::is_control)
                {
                    self.type_into(field, text, cx);
                }
            }
        }
    }

    fn input_field(
        &self,
        field: InputField,
        placeholder: impl Into<SharedString>,
        enabled: bool,
        invalid: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let placeholder = placeholder.into();
        let value = self.field_value(field);
        let active = enabled && self.active_input == Some(field);
        let foreground = if enabled { TEXT } else { 0x727987 };
        let mut cursor = self.cursor.min(value.len());
        while !value.is_char_boundary(cursor) {
            cursor -= 1;
        }

        let display_text = if value.is_empty() && (!active || !placeholder.is_empty()) {
            placeholder.to_string()
        } else {
            value.to_owned()
        };
        let selection = if active {
            input::selection_range(
                value.len(),
                cursor,
                self.selection_anchor,
                self.selecting_all,
            )
        } else {
            None
        };
        let value_len = value.len();
        let value_is_empty = value.is_empty();
        let layout_states = self.input_layout_states.clone();
        let content = canvas(
            {
                let display_text = display_text.clone();
                move |_bounds, window, _cx| {
                    let style = window.text_style();
                    let font_size = style.font_size.to_pixels(window.rem_size());
                    let run = TextRun {
                        len: display_text.len(),
                        font: style.font(),
                        color: if value_is_empty {
                            gpui::hsla(0.0, 0.0, 0.65, 1.0)
                        } else {
                            style.color
                        },
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    window
                        .text_system()
                        .shape_line(display_text.into(), font_size, &[run], None)
                }
            },
            move |bounds, line, window, cx| {
                {
                    let states = layout_states.borrow();
                    let mut layout = states.get(field).borrow_mut();
                    layout.bounds = Some(bounds);
                    layout.line = Some(line.clone());
                }
                if let Some(range) = selection.clone() {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::from_corners(
                            gpui::point(
                                bounds.left() + line.x_for_index(range.start),
                                bounds.top(),
                            ),
                            gpui::point(
                                bounds.left() + line.x_for_index(range.end),
                                bounds.bottom(),
                            ),
                        ),
                        gpui::rgb(SELECTION),
                    ));
                } else if active && !value_is_empty {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(
                            gpui::point(
                                bounds.left() + line.x_for_index(cursor.min(value_len)),
                                bounds.top(),
                            ),
                            gpui::size(px(1.5), bounds.bottom() - bounds.top()),
                        ),
                        gpui::rgb(BLUE),
                    ));
                }
                line.paint(bounds.origin, window.line_height(), window, cx)
                    .unwrap();
            },
        )
        .flex_1()
        .min_w(px(0.0))
        .h(px(18.0))
        .overflow_hidden();

        div()
            .id(match field {
                InputField::Url => "url-input",
                InputField::TrimStart => "trim-start-input",
                InputField::TrimEnd => "trim-end-input",
                InputField::Folder => "folder-input",
                InputField::PlaylistSearch => "playlist-search-input",
            })
            .flex()
            .flex_1()
            .items_center()
            .h(px(42.0))
            .px_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(if invalid {
                RED
            } else if active {
                BLUE
            } else {
                BORDER
            }))
            .bg(rgb(FIELD))
            .text_sm()
            .text_color(rgb(foreground))
            .overflow_hidden()
            .whitespace_nowrap()
            .cursor_text()
            .when(enabled, |this| {
                this.track_focus(self.input_focus_handles.get(field))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event, window, cx| {
                            this.on_input_mouse_down(field, event, window, cx)
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, event, window, cx| {
                        this.on_input_mouse_move(field, event, window, cx)
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |this, event, window, cx| {
                            this.on_input_mouse_up(field, event, window, cx)
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(move |this, event, window, cx| {
                            this.on_input_mouse_up(field, event, window, cx)
                        }),
                    )
                    .on_key_down(cx.listener(move |this, event, window, cx| {
                        this.handle_key(field, event, window, cx)
                    }))
            })
            .child(content)
            .when(field == InputField::Url && !value.is_empty(), |this| {
                this.child(
                    div()
                        .id("clear-url")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(24.0))
                        .rounded_sm()
                        .text_base()
                        .text_color(rgb(MUTED))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(HOVER)).text_color(rgb(TEXT)))
                        .on_click(cx.listener(Self::clear_url))
                        .child("×"),
                )
            })
    }

    // ---------- ボタン操作 ----------

    fn paste_url(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        match cx.read_from_clipboard().and_then(|item| item.text()) {
            Some(url) => {
                let pasted = url.trim().to_owned();
                if pasted != self.url {
                    self.record_undo(InputField::Url);
                }
                self.url = pasted;
                self.cursor = self.url.len();
                self.active_input = Some(InputField::Url);
                self.selection_anchor = None;
                self.selecting_all = false;
                window.focus(self.input_focus_handles.get(InputField::Url));
                self.status = "URLを貼り付けました".to_owned();
                self.status_is_error = false;
            }
            None => {
                self.status = "クリップボードにテキストがありません".to_owned();
                self.status_is_error = true;
            }
        }
        cx.notify();
    }

    fn clear_url(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.url.is_empty() {
            self.record_undo(InputField::Url);
        }
        self.url.clear();
        self.cursor = 0;
        self.selection_anchor = None;
        self.selecting_all = false;
        cx.notify();
    }

    fn choose_folder(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let language = self.config.language;
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(self.t("保存先フォルダを選択").into()),
        });
        self.status = "保存先フォルダを選択してください".to_owned();
        self.status_is_error = false;
        cx.notify();
        let task = cx.spawn_in(window, async move |this, cx| {
            let outcome: Result<Option<PathBuf>, String> = match receiver.await {
                Ok(Ok(Some(paths))) => Ok(paths.into_iter().next()),
                Ok(Ok(None)) => Ok(None),
                Ok(Err(error)) => Err(format!(
                    "{}: {error}",
                    translate(language, "フォルダ選択に失敗しました")
                )),
                Err(error) => Err(format!(
                    "{}: {error}",
                    translate(language, "フォルダ選択の応答を取得できません")
                )),
            };
            let update = this.update(cx, |this, cx| {
                match outcome {
                    Ok(Some(path)) => {
                        this.folder = path.to_string_lossy().into_owned();
                        this.status = "保存先を更新しました".to_owned();
                        this.status_is_error = false;
                        this.persist_settings();
                    }
                    Ok(None) => {}
                    Err(message) => {
                        this.status = message;
                        this.status_is_error = true;
                    }
                }
                cx.notify();
            });
            if let Err(error) = update {
                tracing::warn!(%error, "Could not apply folder picker result");
            }
        });
        task.detach();
    }

    fn open_folder(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let folder = PathBuf::from(self.folder.trim());
        match open_in_file_manager(&folder, false) {
            Ok(_) => {
                self.status = "保存先フォルダを開きました".to_owned();
                self.status_is_error = false;
            }
            Err(error) => {
                self.status = format!("{}: {error}", self.t("保存先フォルダを開けません"));
                self.status_is_error = true;
            }
        }
        cx.notify();
    }

    fn reveal(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Err(error) = open_in_file_manager(path, true) {
            self.status = format!("{}: {error}", self.t("ファイルの場所を開けません"));
            self.status_is_error = true;
            cx.notify();
        }
    }

    fn clear_history(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.config.history.clear();
        self.persist_settings();
        cx.notify();
    }

    fn toggle_advanced_settings(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.advanced_settings_anim_seq = self.advanced_settings_anim_seq.wrapping_add(1);
        if self.advanced_settings_open {
            self.advanced_settings_open = false;
            self.advanced_settings_closing = true;
            let seq = self.advanced_settings_anim_seq;
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(220))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.advanced_settings_anim_seq == seq && !this.advanced_settings_open {
                        this.advanced_settings_closing = false;
                        cx.notify();
                    }
                });
            })
            .detach();
        } else {
            self.advanced_settings_open = true;
            self.advanced_settings_closing = false;
        }
        cx.notify();
    }

    fn set_quality(&mut self, value: &'static str, cx: &mut Context<Self>) {
        self.video_quality = value.to_owned();
        self.persist_settings();
        cx.notify();
    }

    fn set_fps(&mut self, value: &'static str, cx: &mut Context<Self>) {
        self.video_fps = value.to_owned();
        self.persist_settings();
        cx.notify();
    }

    fn set_format(&mut self, label: &'static str, cx: &mut Context<Self>) {
        if let Some(format) = OutputFormat::from_label(label) {
            self.output_format = format;
            self.persist_settings();
            cx.notify();
        }
    }

    fn set_audio_quality(&mut self, label: &'static str, cx: &mut Context<Self>) {
        if let Some(quality) = AudioQuality::from_label(label) {
            self.audio_quality = quality;
            self.persist_settings();
            cx.notify();
        }
    }

    fn set_audio_language(&mut self, code: String, cx: &mut Context<Self>) {
        self.audio_language = code;
        self.audio_language_picker_open = false;
        self.persist_settings();
        cx.notify();
    }

    fn toggle_audio_language_picker(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.audio_language_picker_open = !self.audio_language_picker_open;
        cx.notify();
    }

    fn fetch_audio_languages(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.fetching_audio_languages {
            return;
        }
        let url = self.url.trim().to_owned();
        if !downloader::has_http_scheme(&url) {
            self.set_error("音声言語を取得する動画URLを入力してください", cx);
            return;
        }

        let (sender, receiver) = mpsc::channel();
        if let Err(error) = downloader::fetch_audio_languages(&url, sender) {
            self.set_error(&error.to_string(), cx);
            return;
        }
        self.fetching_audio_languages = true;
        self.status = "音声言語を取得中（yt-dlp -F）...".to_owned();
        self.status_is_error = false;
        self.error_detail = None;
        cx.notify();

        let task = cx.spawn_in(window, async move |this, cx| {
            let result = loop {
                match receiver.try_recv() {
                    Ok(result) => break Some(result),
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                    }
                    Err(TryRecvError::Disconnected) => break None,
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.fetching_audio_languages = false;
                if this.url.trim() != url {
                    this.status = "URLが変更されたため、取得した音声言語を破棄しました".to_owned();
                    this.status_is_error = false;
                    cx.notify();
                    return;
                }
                match result {
                    Some(Ok(mut languages)) => {
                        let count = languages.len();
                        languages.insert(
                            0,
                            AudioLanguageOption {
                                code: String::new(),
                                label: "自動".to_owned(),
                            },
                        );
                        this.audio_languages = languages;
                        this.audio_languages_url = url;
                        this.audio_language_picker_open = true;
                        this.status = if count == 0 {
                            "音声言語を検出できませんでした（候補から自動を選択してください）"
                                .to_owned()
                        } else {
                            this.t("音声言語を検出しました: {count}")
                                .replace("{count}", &count.to_string())
                        };
                        this.status_is_error = false;
                        cx.notify();
                    }
                    Some(Err(error)) => {
                        let message = error.to_string();
                        this.status = message.lines().next().unwrap_or_default().to_owned();
                        this.status_is_error = true;
                        this.error_detail = Some(message);
                        cx.notify();
                    }
                    None => this.set_error("音声言語の取得が予期せず終了しました", cx),
                }
            });
        });
        task.detach();
    }

    fn toggle_subtitles(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.subtitles_enabled = !self.subtitles_enabled;
        self.persist_settings();
        cx.notify();
    }

    fn set_subtitle_language(&mut self, code: String, cx: &mut Context<Self>) {
        self.subtitle_language = code;
        self.subtitle_language_picker_open = false;
        self.persist_settings();
        cx.notify();
    }

    fn toggle_subtitle_language_picker(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.subtitle_language_picker_open = !self.subtitle_language_picker_open;
        cx.notify();
    }

    fn fetch_subtitle_languages(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.fetching_subtitle_languages {
            return;
        }
        let url = self.url.trim().to_owned();
        if !downloader::has_http_scheme(&url) {
            self.set_error("字幕候補を取得する動画URLを入力してください", cx);
            return;
        }

        let (sender, receiver) = mpsc::channel();
        if let Err(error) = downloader::fetch_subtitle_languages(&url, sender) {
            self.set_error(&error.to_string(), cx);
            return;
        }
        self.fetching_subtitle_languages = true;
        self.status = "字幕候補を取得中（yt-dlp --list-subs）...".to_owned();
        self.status_is_error = false;
        self.error_detail = None;
        cx.notify();

        let task = cx.spawn_in(window, async move |this, cx| {
            let result = loop {
                match receiver.try_recv() {
                    Ok(result) => break Some(result),
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                    }
                    Err(TryRecvError::Disconnected) => break None,
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.fetching_subtitle_languages = false;
                if this.url.trim() != url {
                    this.status = "URLが変更されたため、取得した字幕候補を破棄しました".to_owned();
                    this.status_is_error = false;
                    cx.notify();
                    return;
                }
                match result {
                    Some(Ok(languages)) => {
                        let count = languages.len();
                        this.subtitle_languages = languages;
                        this.subtitle_languages_url = url;
                        this.subtitle_language_picker_open = true;
                        this.status = if count == 0 {
                            "字幕候補が見つかりませんでした".to_owned()
                        } else {
                            this.t("字幕言語を検出しました: {count}")
                                .replace("{count}", &count.to_string())
                        };
                        this.status_is_error = false;
                        cx.notify();
                    }
                    Some(Err(error)) => {
                        let message = error.to_string();
                        this.status = message.lines().next().unwrap_or_default().to_owned();
                        this.status_is_error = true;
                        this.error_detail = Some(message);
                        cx.notify();
                    }
                    None => this.set_error("字幕候補の取得が予期せず終了しました", cx),
                }
            });
        });
        task.detach();
    }

    fn set_filename_template(&mut self, label: &'static str, cx: &mut Context<Self>) {
        if let Some(template) = FilenameTemplate::from_label(label) {
            self.filename_template = template;
            self.persist_settings();
            cx.notify();
        }
    }

    fn toggle_trim(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.trimming_enabled = !self.trimming_enabled;
        self.persist_settings();
        cx.notify();
    }

    // ---------- 検証 ----------

    fn parse_trim(&self) -> Result<(String, String), String> {
        let start = self.trim_start.trim();
        let end = self.trim_end.trim();
        let start_seconds = downloader::parse_time(start)
            .map_err(|error| format_time_error(self.config.language, "開始時間", error))?;
        let end_seconds = downloader::parse_time(end)
            .map_err(|error| format_time_error(self.config.language, "終了時間", error))?;
        if end_seconds <= start_seconds {
            return Err("終了時間は開始時間より後にしてください".to_owned());
        }
        Ok((start.to_owned(), end.to_owned()))
    }

    fn trim_error(&self) -> Option<String> {
        if self.trimming_enabled {
            self.parse_trim().err()
        } else {
            None
        }
    }

    /// 開始できる状態なら `Ok(トリミング範囲)`、できないなら理由を返す。
    fn validate(&self) -> Result<Option<(String, String)>, String> {
        let url = self.url.trim();
        if url.is_empty() {
            return Err("URLを入力してください".to_owned());
        }
        if !downloader::has_http_scheme(url) {
            return Err("有効な動画URLを入力してください（https:// または http://）".to_owned());
        }
        let trim = if self.trimming_enabled {
            Some(self.parse_trim()?)
        } else {
            None
        };
        if self.folder.trim().is_empty() {
            return Err("保存先フォルダを指定してください".to_owned());
        }
        if !self.binaries_ready {
            return Err(self.t("yt-dlp / ffmpeg が見つかりません"));
        }
        if self.updating_yt_dlp {
            return Err("yt-dlp を更新中です".to_owned());
        }
        if self.updating_app {
            return Err("アプリを更新中です".to_owned());
        }
        if self.fetching_playlist {
            return Err("動画一覧を取得中です".to_owned());
        }
        if self.fetching_audio_languages {
            return Err("音声言語を取得中です".to_owned());
        }
        if self.fetching_subtitle_languages {
            return Err("字幕候補を取得中です".to_owned());
        }
        if self.subtitles_enabled && self.subtitle_language.is_empty() {
            return Err("字幕を保存するには言語を選択してください".to_owned());
        }
        Ok(trim)
    }

    // ---------- ダウンロード ----------

    fn start_download(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.downloading {
            self.cancel_download(cx);
        } else {
            self.begin_download(window, cx);
        }
    }

    fn begin_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.downloading || self.fetching_playlist || self.updating_yt_dlp || self.updating_app {
            return;
        }
        let trim = match self.validate() {
            Ok(trim) => trim,
            Err(message) => {
                self.set_error(&message, cx);
                return;
            }
        };

        let url = self.url.trim().to_owned();
        if playlist::is_collection_url(&url) {
            self.begin_playlist_fetch(&url, window, cx);
            return;
        }

        let trim_refs = trim
            .as_ref()
            .map(|(start, end)| (start.as_str(), end.as_str()));
        let folder = PathBuf::from(self.folder.trim());
        self.start_download_process(
            DownloadTarget {
                url: &url,
                folder,
                playlist: PlaylistSelection::None,
                playlist_total: None,
                trim: trim_refs,
            },
            window,
            cx,
        );
    }

    fn begin_playlist_fetch(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (sender, receiver) = mpsc::channel();
        if let Err(error) = playlist::fetch_playlist(url, sender) {
            self.set_error(&error.to_string(), cx);
            return;
        }

        let is_channel =
            playlist::looks_like_channel_url(url) && !playlist::looks_like_playlist_url(url);
        self.fetching_playlist = true;
        self.error_detail = None;
        self.status = if is_channel {
            "チャンネルの動画一覧を取得中...".to_owned()
        } else {
            "プレイリストの動画一覧を取得中...".to_owned()
        };
        self.status_is_error = false;
        self.active_input = None;
        cx.notify();

        let task = cx.spawn_in(window, async move |this, cx| {
            let result = loop {
                match receiver.try_recv() {
                    Ok(result) => break Some(result),
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                    }
                    Err(TryRecvError::Disconnected) => break None,
                }
            };

            let _ = this.update(cx, |this, cx| {
                this.fetching_playlist = false;
                match result {
                    Some(Ok(info)) if info.entries.is_empty() => {
                        this.set_error("動画が見つかりませんでした", cx);
                    }
                    Some(Ok(info)) => {
                        let count = info.entries.len();
                        this.playlist_search.clear();
                        this.playlist_dialog = Some(PlaylistDialogState::new(info));
                        this.status = this
                            .t("動画を検出しました: {count}")
                            .replace("{count}", &count.to_string());
                        this.status_is_error = false;
                        cx.notify();
                    }
                    Some(Err(error)) => {
                        let message = error.to_string();
                        this.status = message.lines().next().unwrap_or_default().to_owned();
                        this.status_is_error = true;
                        this.error_detail = Some(message);
                        cx.notify();
                    }
                    None => {
                        this.set_error("動画一覧の取得が予期せず終了しました", cx);
                    }
                }
            });
        });
        task.detach();
    }

    fn start_download_process(
        &mut self,
        target: DownloadTarget<'_>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_collection = !matches!(target.playlist, PlaylistSelection::None);
        let (sender, receiver) = mpsc::channel();
        match downloader::start(
            DownloadRequest {
                url: target.url,
                folder: &target.folder,
                quality: &self.video_quality,
                fps: fps_value(&self.video_fps),
                output_format: self.output_format,
                audio_quality: self.audio_quality,
                audio_language: &self.audio_language,
                write_subtitles: self.subtitles_enabled,
                subtitle_language: &self.subtitle_language,
                filename_template: self.filename_template,
                trim: target.trim,
                playlist: target.playlist,
            },
            sender,
        ) {
            Ok(running) => self.running_download = Some(running),
            Err(error) => {
                self.set_error(&error.to_string(), cx);
                return;
            }
        }

        self.downloading = true;
        self.active_download_is_collection = is_collection;
        self.download_started_at = Some(Instant::now());
        self.progress_info = None;
        self.playlist_progress = target
            .playlist_total
            .filter(|&total| total > 0)
            .map(|total| PlaylistProgress { current: 0, total });
        self.last_output = None;
        self.error_detail = None;
        self.status = match self.playlist_progress {
            Some(progress) => format!("ダウンロード中（{}）", format_playlist_progress(progress)),
            None => "ダウンロード中".to_owned(),
        };
        self.status_is_error = false;
        self.active_input = None;
        cx.notify();

        let task = cx.spawn_in(window, async move |this, cx| {
            loop {
                let event = match receiver.try_recv() {
                    Ok(event) => event,
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                        continue;
                    }
                    Err(TryRecvError::Disconnected) => {
                        let update = this.update(cx, |this, cx| {
                            this.downloading = false;
                            this.running_download = None;
                            this.download_started_at = None;
                            this.playlist_progress = None;
                            this.set_error("ダウンロード処理が予期せず終了しました", cx);
                        });
                        if let Err(error) = update {
                            tracing::warn!(%error, "Could not report download worker failure");
                        }
                        break;
                    }
                };
                let finished = matches!(event, DownloadEvent::Finished(_));
                if let Err(error) = this.update(cx, |this, cx| this.handle_event(event, cx)) {
                    tracing::warn!(%error, "Could not update download progress");
                    break;
                }
                if finished {
                    break;
                }
            }
        });
        task.detach();
    }

    fn handle_event(&mut self, event: DownloadEvent, cx: &mut Context<Self>) {
        match event {
            DownloadEvent::Progress(info) => self.progress_info = Some(info),
            DownloadEvent::PlaylistProgress(progress) => {
                self.playlist_progress = Some(progress);
                self.status = format!("ダウンロード中（{}）", format_playlist_progress(progress));
            }
            DownloadEvent::Finished(result) => {
                self.downloading = false;
                self.running_download = None;
                self.progress_info = None;
                self.playlist_progress = None;
                let elapsed = self
                    .download_started_at
                    .take()
                    .map(|started| started.elapsed())
                    .unwrap_or_default();
                match result {
                    Ok(summary) => {
                        let is_collection = self.active_download_is_collection;
                        let elapsed_text = format_elapsed(elapsed);
                        self.status = if is_collection {
                            format!(
                                "{}件の動画をダウンロードしました（{}）",
                                summary.count, elapsed_text
                            )
                        } else {
                            format!("ダウンロードが完了しました（{}）", elapsed_text)
                        };
                        self.status_is_error = false;
                        self.push_history(&summary.path);
                        self.last_output = Some(LastDownloadOutput {
                            path: summary.path,
                            is_collection,
                            count: summary.count,
                            elapsed,
                        });
                    }
                    Err(AppError::Cancelled) => {
                        self.status = "ダウンロードをキャンセルしました".to_owned();
                        self.status_is_error = false;
                    }
                    Err(error) => {
                        let message = error.to_string();
                        self.status = message.lines().next().unwrap_or_default().to_owned();
                        self.status_is_error = true;
                        self.error_detail = Some(message);
                    }
                }
            }
        }
        cx.notify();
    }

    fn push_history(&mut self, path: &Path) {
        let title = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        self.config.history.retain(|entry| entry.path != path);
        self.config.history.insert(
            0,
            HistoryEntry {
                path: path.to_path_buf(),
                title,
            },
        );
        self.config.history.truncate(MAX_HISTORY);
        self.persist_settings();
    }

    fn cancel_download(&mut self, cx: &mut Context<Self>) {
        if let Some(download) = &self.running_download {
            match download.cancel() {
                Ok(()) => {
                    self.status = "ダウンロードを停止しています".to_owned();
                    self.status_is_error = false;
                    cx.notify();
                }
                Err(error) => self.set_error(&format!("停止できませんでした: {error}"), cx),
            }
        }
    }

    fn update_yt_dlp(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.downloading || self.updating_yt_dlp || self.updating_app {
            return;
        }

        let (sender, receiver) = mpsc::channel();
        if let Err(error) = update::start_update(sender) {
            self.set_error(&error.to_string(), cx);
            return;
        }

        self.updating_yt_dlp = true;
        self.error_detail = None;
        self.status = "yt-dlp を更新中...".to_owned();
        self.status_is_error = false;
        cx.notify();

        let task = cx.spawn_in(window, async move |this, cx| {
            loop {
                let result = match receiver.try_recv() {
                    Ok(result) => result,
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                        continue;
                    }
                    Err(TryRecvError::Disconnected) => {
                        let update = this.update(cx, |this, cx| {
                            this.updating_yt_dlp = false;
                            this.set_error("yt-dlp の更新処理が予期せず終了しました", cx);
                        });
                        if let Err(error) = update {
                            tracing::warn!(%error, "Could not report yt-dlp update failure");
                        }
                        break;
                    }
                };
                if let Err(error) =
                    this.update(cx, |this, cx| this.handle_update_result(result, cx))
                {
                    tracing::warn!(%error, "Could not apply yt-dlp update result");
                }
                break;
            }
        });
        task.detach();
    }

    fn handle_update_result(
        &mut self,
        result: Result<UpdateResult, AppError>,
        cx: &mut Context<Self>,
    ) {
        self.updating_yt_dlp = false;
        self.binaries_ready = downloader::binaries_ready();
        match result {
            Ok(outcome) => {
                self.status = outcome.message;
                self.status_is_error = false;
            }
            Err(error) => {
                let message = error.to_string();
                self.status = message.lines().next().unwrap_or_default().to_owned();
                self.status_is_error = true;
                self.error_detail = Some(message);
            }
        }
        cx.notify();
    }

    pub(super) fn ensure_startup_update_check(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.startup_check_started {
            return;
        }
        self.startup_check_started = true;
        self.check_clipboard_for_url(cx);
        self.start_app_update_check(true, window, cx);
    }

    pub(super) fn check_clipboard_for_url(&mut self, cx: &mut Context<Self>) {
        if !self.url.is_empty() {
            return;
        }
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let trimmed = text.trim();
            if downloader::has_http_scheme(trimmed)
                && (playlist::is_collection_url(trimmed)
                    || trimmed.contains("youtube.com/")
                    || trimmed.contains("youtu.be/"))
            {
                self.url = trimmed.to_owned();
                self.cursor = self.url.len();
                self.status = "クリップボードのURLを自動入力しました".to_owned();
                self.status_is_error = false;
                cx.notify();
            }
        }
    }

    fn update_app(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.downloading || self.updating_yt_dlp || self.checking_app_update || self.updating_app
        {
            return;
        }

        if let Some(release) = self.available_app_update.clone() {
            self.begin_app_update(release, window, cx);
        } else {
            self.start_app_update_check(false, window, cx);
        }
    }

    fn start_app_update_check(
        &mut self,
        silent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (sender, receiver) = mpsc::channel();
        update::check_for_update(sender);

        self.checking_app_update = true;
        if !silent {
            self.error_detail = None;
            self.status = "アプリの更新を確認中...".to_owned();
            self.status_is_error = false;
            cx.notify();
        }

        let task = cx.spawn_in(window, async move |this, cx| {
            let check_result = loop {
                match receiver.try_recv() {
                    Ok(result) => break Some(result),
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                    }
                    Err(TryRecvError::Disconnected) => break None,
                }
            };

            let Some(check_result) = check_result else {
                let _ = this.update(cx, |this, cx| {
                    this.checking_app_update = false;
                    if !silent {
                        this.set_error("アプリの更新確認が予期せず終了しました", cx);
                    }
                });
                return;
            };

            match check_result {
                Ok(AppUpdateStatus::UpToDate { current_version }) => {
                    let _ = this.update(cx, |this, cx| {
                        this.checking_app_update = false;
                        this.available_app_update = None;
                        if !silent {
                            this.status = format!("SagamiDLP は最新です (v{current_version})");
                            this.status_is_error = false;
                        }
                        cx.notify();
                    });
                }
                Ok(AppUpdateStatus::Available(release)) => {
                    if silent {
                        let _ = this.update(cx, |this, cx| {
                            this.checking_app_update = false;
                            this.available_app_update = Some(release.clone());
                            if !this.downloading && !this.updating_yt_dlp && !this.status_is_error {
                                this.status =
                                    format!("新しいバージョン {} が利用可能です", release.tag);
                            }
                            cx.notify();
                        });
                    } else {
                        let (dl_sender, dl_receiver) = mpsc::channel();
                        if this
                            .update(cx, |this, cx| {
                                this.checking_app_update = false;
                                this.available_app_update = Some(release.clone());
                                this.updating_app = true;
                                this.error_detail = None;
                                this.status = format!("{} をダウンロード中...", release.tag);
                                this.status_is_error = false;
                                cx.notify();
                            })
                            .is_err()
                        {
                            return;
                        }
                        update::download_and_prepare_installer(release, dl_sender);
                        Self::wait_and_launch_installer(this, cx, dl_receiver).await;
                    }
                }
                Err(error) => {
                    let _ = this.update(cx, |this, cx| {
                        this.checking_app_update = false;
                        if !silent {
                            let message = error.to_string();
                            this.status = message.lines().next().unwrap_or_default().to_owned();
                            this.status_is_error = true;
                            this.error_detail = Some(message);
                            cx.notify();
                        }
                    });
                }
            }
        });
        task.detach();
    }

    fn begin_app_update(
        &mut self,
        release: ReleaseInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (dl_sender, dl_receiver) = mpsc::channel();
        self.updating_app = true;
        self.error_detail = None;
        self.status = format!("{} をダウンロード中...", release.tag);
        self.status_is_error = false;
        cx.notify();

        update::download_and_prepare_installer(release, dl_sender);
        let task = cx.spawn_in(window, async move |this, cx| {
            Self::wait_and_launch_installer(this, cx, dl_receiver).await;
        });
        task.detach();
    }

    async fn wait_and_launch_installer(
        this: gpui::WeakEntity<Self>,
        cx: &mut gpui::AsyncWindowContext,
        receiver: mpsc::Receiver<Result<PathBuf, AppError>>,
    ) {
        let result = loop {
            match receiver.try_recv() {
                Ok(result) => break Some(result),
                Err(TryRecvError::Empty) => {
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                }
                Err(TryRecvError::Disconnected) => break None,
            }
        };

        let _ = this.update(cx, |this, cx| {
            this.updating_app = false;
            match result {
                Some(Ok(msi_path)) => match update::launch_installer(&msi_path) {
                    Ok(()) => cx.quit(),
                    Err(error) => {
                        let message = error.to_string();
                        this.status = message.lines().next().unwrap_or_default().to_owned();
                        this.status_is_error = true;
                        this.error_detail = Some(message);
                        cx.notify();
                    }
                },
                Some(Err(error)) => {
                    let message = error.to_string();
                    this.status = message.lines().next().unwrap_or_default().to_owned();
                    this.status_is_error = true;
                    this.error_detail = Some(message);
                    cx.notify();
                }
                None => {
                    this.set_error("アップデータのダウンロードが予期せず終了しました", cx);
                }
            }
        });
    }

    pub(super) fn toggle_playlist_entry(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(dialog) = &mut self.playlist_dialog {
            if !dialog.selected.remove(&index) {
                dialog.selected.insert(index);
            }
            cx.notify();
        }
    }

    pub(super) fn select_all_playlist_entries(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.playlist_search.clone();
        if let Some(dialog) = &mut self.playlist_dialog {
            let indices: Vec<usize> = dialog
                .visible_entries(&query)
                .into_iter()
                .map(|entry| entry.index)
                .collect();
            dialog.selected.extend(indices);
            cx.notify();
        }
    }

    fn copy_error_log(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(detail) = &self.error_detail {
            cx.write_to_clipboard(ClipboardItem::new_string(detail.clone()));
            self.status = "エラーログをコピーしました".to_owned();
            self.status_is_error = false;
            cx.notify();
        }
    }

    pub(super) fn invert_playlist_selection(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.playlist_search.clone();
        if let Some(dialog) = &mut self.playlist_dialog {
            let visible_indices: Vec<usize> = dialog
                .visible_entries(&query)
                .into_iter()
                .map(|entry| entry.index)
                .collect();
            invert_visible_selection(&mut dialog.selected, visible_indices);
            cx.notify();
        }
    }

    pub(super) fn clear_all_playlist_entries(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(dialog) = &mut self.playlist_dialog {
            dialog.selected.clear();
            cx.notify();
        }
    }

    fn set_playlist_sort(&mut self, mode: PlaylistSortMode, cx: &mut Context<Self>) {
        if let Some(dialog) = &mut self.playlist_dialog {
            dialog.sort_mode = mode;
            cx.notify();
        }
    }

    pub(super) fn close_playlist_dialog(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.playlist_dialog = None;
        self.active_input = None;
        cx.notify();
    }

    pub(super) fn toggle_create_collection_folder(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.create_collection_folder = !self.create_collection_folder;
        self.persist_settings();
        cx.notify();
    }

    fn collection_download_folder(&self, info: &PlaylistInfo) -> PathBuf {
        let base = PathBuf::from(self.folder.trim());
        if self.create_collection_folder
            && let Some(subfolder) = playlist::sanitize_folder_name(&info.source_name)
        {
            base.join(subfolder)
        } else {
            base
        }
    }

    pub(super) fn download_all_playlist(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dialog) = self.playlist_dialog.take() else {
            return;
        };
        self.active_input = None;
        let trim = match self.validate() {
            Ok(trim) => trim,
            Err(message) => {
                self.set_error(&message, cx);
                return;
            }
        };
        let trim_refs = trim
            .as_ref()
            .map(|(start, end)| (start.as_str(), end.as_str()));
        let folder = self.collection_download_folder(&dialog.info);
        self.start_download_process(
            DownloadTarget {
                url: &dialog.info.normalized_url,
                folder,
                playlist: PlaylistSelection::All,
                playlist_total: Some(dialog.info.entries.len()),
                trim: trim_refs,
            },
            window,
            cx,
        );
    }

    pub(super) fn download_selected_playlist(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dialog) = self.playlist_dialog.take() else {
            return;
        };
        self.active_input = None;
        let mut indices: Vec<usize> = dialog
            .visible_entries("")
            .into_iter()
            .filter(|entry| dialog.selected.contains(&entry.index))
            .map(|entry| entry.index)
            .collect();
        if indices.is_empty() {
            self.playlist_dialog = Some(dialog);
            return;
        }
        indices.sort_unstable();
        indices.dedup();
        let selected_count = indices.len();
        let items = indices
            .into_iter()
            .map(|index| index.to_string())
            .collect::<Vec<_>>()
            .join(",");

        let trim = match self.validate() {
            Ok(trim) => trim,
            Err(message) => {
                self.set_error(&message, cx);
                return;
            }
        };
        let trim_refs = trim
            .as_ref()
            .map(|(start, end)| (start.as_str(), end.as_str()));
        let folder = self.collection_download_folder(&dialog.info);
        self.start_download_process(
            DownloadTarget {
                url: &dialog.info.normalized_url,
                folder,
                playlist: PlaylistSelection::Items(&items),
                playlist_total: Some(selected_count),
                trim: trim_refs,
            },
            window,
            cx,
        );
    }

    fn set_error(&mut self, message: &str, cx: &mut Context<Self>) {
        self.status = message.to_owned();
        self.status_is_error = true;
        cx.notify();
    }

    fn persist_settings(&mut self) {
        self.config.download_directory = PathBuf::from(self.folder.trim());
        self.config.video_quality = self.video_quality.clone();
        self.config.video_fps = self.video_fps.clone();
        self.config.output_format = self.output_format;
        self.config.audio_quality = self.audio_quality;
        self.config.audio_language = self.audio_language.clone();
        self.config.subtitles_enabled = self.subtitles_enabled;
        self.config.subtitle_language = self.subtitle_language.clone();
        self.config.filename_template = self.filename_template;
        self.config.trim_enabled = self.trimming_enabled;
        self.config.create_collection_folder = self.create_collection_folder;
        self.config.trim_start = self.trim_start.clone();
        self.config.trim_end = self.trim_end.clone();
        if let Err(error) = self.config.save() {
            self.status = format!("設定を保存できません: {error}");
            self.status_is_error = true;
        }
    }
}

struct DownloadTarget<'a> {
    url: &'a str,
    folder: PathBuf,
    playlist: PlaylistSelection<'a>,
    playlist_total: Option<usize>,
    trim: Option<(&'a str, &'a str)>,
}

fn normalize_saved_audio_language(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "auto" => String::new(),
        "japanese" => "ja".to_owned(),
        "english" => "en".to_owned(),
        "korean" => "ko".to_owned(),
        "chinese" => "zh".to_owned(),
        "french" => "fr".to_owned(),
        "spanish" => "es".to_owned(),
        "german" => "de".to_owned(),
        _ => value.trim().to_ascii_lowercase(),
    }
}

fn fps_value(value: &str) -> &str {
    value.strip_suffix(" fps").unwrap_or(value)
}

fn format_time_error(language: Language, field: &str, error: AppError) -> String {
    let (template_key, value) = match error {
        AppError::InvalidTimeFormat(value) => ("時間の形式が正しくありません: {value}", value),
        AppError::InvalidTimeValue(value) => ("時間の値が正しくありません: {value}", value),
        AppError::TimeOverflow(value) => ("時間の値が大きすぎます: {value}", value),
        other => return format!("{}: {other}", translate(language, field)),
    };
    format!(
        "{}: {}",
        translate(language, field),
        translate(language, template_key).replace("{value}", &value)
    )
}

pub(super) fn playlist_remaining_count(progress: PlaylistProgress) -> usize {
    if progress.current == 0 {
        progress.total
    } else {
        progress
            .total
            .saturating_sub(progress.current.saturating_sub(1))
    }
}

pub(super) fn format_playlist_progress(progress: PlaylistProgress) -> String {
    let remaining = playlist_remaining_count(progress);
    if progress.current == 0 {
        format!("全 {} 件・残り {} 件", progress.total, remaining)
    } else {
        format!(
            "{} / {} 件目・残り {} 件",
            progress.current, progress.total, remaining
        )
    }
}

pub(super) fn format_elapsed_for_language(language: Language, duration: Duration) -> String {
    if language == Language::Japanese {
        return format_elapsed(duration);
    }

    let total_secs = duration.as_secs();
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    match language {
        Language::Japanese => unreachable!(),
        Language::English => {
            if hours > 0 {
                format!("{hours}h {mins}m {secs}s")
            } else if mins > 0 {
                format!("{mins}m {secs}s")
            } else {
                format!("{secs}s")
            }
        }
        Language::ChineseSimplified => {
            if hours > 0 {
                format!("{hours}小时{mins}分{secs}秒")
            } else if mins > 0 {
                format!("{mins}分{secs}秒")
            } else {
                format!("{secs}秒")
            }
        }
        Language::Korean => {
            if hours > 0 {
                format!("{hours}시간 {mins}분 {secs}초")
            } else if mins > 0 {
                format!("{mins}분 {secs}초")
            } else {
                format!("{secs}초")
            }
        }
    }
}

pub(super) fn format_elapsed(duration: Duration) -> String {
    let total_secs = duration.as_secs();
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours}時間{mins}分{secs}秒")
    } else if mins > 0 {
        format!("{mins}分{secs}秒")
    } else {
        format!("{secs}秒")
    }
}

/// ファイルマネージャでフォルダを開く。`select` が true ならファイルを選択状態で表示する。
fn open_in_file_manager(path: &Path, select: bool) -> std::io::Result<std::process::Child> {
    #[cfg(windows)]
    {
        let path = path.canonicalize()?;
        if (select && !path.is_file()) || (!select && !path.is_dir()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("対象のパスが見つかりません: {}", path.display()),
            ));
        }
        let mut command = Command::new("explorer.exe");
        if select {
            command.arg("/select,").arg(&path);
        } else {
            command.arg(&path);
        }
        command.spawn()
    }
    #[cfg(target_os = "macos")]
    {
        let mut command = Command::new("open");
        if select {
            command.arg("-R");
        }
        command.arg(path).spawn()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if select {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        Command::new("xdg-open").arg(target).spawn()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AppError, InputHistory, InputSnapshot, MAX_INPUT_HISTORY, PlaylistProgress, format_elapsed,
        format_elapsed_for_language, format_playlist_progress, format_time_error,
        normalize_saved_audio_language,
    };
    use sagami_dlp_i18n::Language;
    use std::time::Duration;

    #[test]
    fn localized_trim_errors_include_the_invalid_value() {
        assert_eq!(
            format_time_error(
                Language::English,
                "開始時間",
                AppError::InvalidTimeFormat("x:y".to_owned()),
            ),
            "Start: Invalid time format: x:y"
        );
    }

    #[test]
    fn elapsed_time_uses_the_selected_locale() {
        let elapsed = Duration::from_secs(65);
        assert_eq!(
            format_elapsed_for_language(Language::English, elapsed),
            "1m 5s"
        );
        assert_eq!(
            format_elapsed_for_language(Language::ChineseSimplified, elapsed),
            "1分5秒"
        );
        assert_eq!(
            format_elapsed_for_language(Language::Korean, elapsed),
            "1분 5초"
        );
    }

    #[test]
    fn migrates_previous_fixed_audio_language_settings() {
        assert_eq!(normalize_saved_audio_language("japanese"), "ja");
        assert_eq!(normalize_saved_audio_language("english"), "en");
        assert_eq!(normalize_saved_audio_language("auto"), "");
        assert_eq!(normalize_saved_audio_language("ak"), "ak");
    }

    #[test]
    fn undo_and_redo_restore_text_and_cursor() {
        let mut history = InputHistory::default();
        history.record("", 0);
        history.record("https://example.com", 19);

        let undone = history.undo("https://example.com/watch", 25);
        assert_eq!(
            undone,
            Some(InputSnapshot {
                text: "https://example.com".to_owned(),
                cursor: 19,
            })
        );

        let undone_again = history.undo("https://example.com", 19);
        assert_eq!(
            undone_again,
            Some(InputSnapshot {
                text: String::new(),
                cursor: 0,
            })
        );
        assert_eq!(history.undo("", 0), None);

        let redone = history.redo("", 0);
        assert_eq!(
            redone,
            Some(InputSnapshot {
                text: "https://example.com".to_owned(),
                cursor: 19,
            })
        );

        let redone_again = history.redo("https://example.com", 19);
        assert_eq!(
            redone_again,
            Some(InputSnapshot {
                text: "https://example.com/watch".to_owned(),
                cursor: 25,
            })
        );
        assert_eq!(history.redo("https://example.com/watch", 25), None);
    }

    #[test]
    fn recording_new_edit_clears_redo_and_caps_history() {
        let mut history = InputHistory::default();
        for index in 0..=MAX_INPUT_HISTORY + 10 {
            history.record(&format!("v{index}"), index);
        }

        let mut count = 0;
        let mut current = "latest".to_owned();
        let mut cursor = current.len();
        while let Some(prev) = history.undo(&current, cursor) {
            current = prev.text;
            cursor = prev.cursor;
            count += 1;
        }
        assert_eq!(count, MAX_INPUT_HISTORY);

        history.record("new-edit", 8);
        assert_eq!(history.redo("after-edit", 10), None);
    }

    #[test]
    fn formats_elapsed_duration_in_japanese() {
        assert_eq!(format_elapsed(Duration::from_secs(0)), "0秒");
        assert_eq!(format_elapsed(Duration::from_secs(45)), "45秒");
        assert_eq!(format_elapsed(Duration::from_secs(60)), "1分0秒");
        assert_eq!(format_elapsed(Duration::from_secs(204)), "3分24秒");
        assert_eq!(format_elapsed(Duration::from_secs(3725)), "1時間2分5秒");
    }

    #[test]
    fn formats_playlist_progress_and_remaining_count() {
        assert_eq!(
            format_playlist_progress(PlaylistProgress {
                current: 0,
                total: 19,
            }),
            "全 19 件・残り 19 件"
        );
        assert_eq!(
            format_playlist_progress(PlaylistProgress {
                current: 1,
                total: 19,
            }),
            "1 / 19 件目・残り 19 件"
        );
        assert_eq!(
            format_playlist_progress(PlaylistProgress {
                current: 19,
                total: 19,
            }),
            "19 / 19 件目・残り 1 件"
        );
    }
}
