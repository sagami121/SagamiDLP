use super::{BLUE, BORDER, CARD, HOVER, MUTED};
use gpui::{Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};

pub(super) fn section_label(label: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(0xCDD6E1))
        .child(label.into())
}

/// 小さな補足ラベル付きでコンテンツを包む。
pub(super) fn captioned(
    caption: impl Into<SharedString>,
    content: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(rgb(MUTED)).child(caption.into()))
        .child(content)
}

/// 入力欄の下に出す短いヒント / エラー文。
pub(super) fn hint(text: impl Into<SharedString>, color: u32) -> impl IntoElement {
    div().text_xs().text_color(rgb(color)).child(text.into())
}

/// ホバー付きのサブボタン。`on_click` は呼び出し側で付ける。
pub(super) fn secondary_button(id: &'static str, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(42.0))
        .px_4()
        .rounded_md()
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CARD))
        .text_sm()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(HOVER)))
        .child(label.into())
}

pub(super) fn toggle_switch(on: bool) -> impl IntoElement {
    let track = div()
        .flex()
        .items_center()
        .w(px(40.0))
        .h(px(22.0))
        .px_1()
        .rounded_full()
        .bg(rgb(if on { BLUE } else { BORDER }));
    let track = if on {
        track.justify_end()
    } else {
        track.justify_start()
    };
    track.child(div().size(px(16.0)).rounded_full().bg(rgb(0xFFFFFF)))
}

pub(super) fn status_dot(color: u32) -> impl IntoElement {
    div().size(px(8.0)).rounded_full().bg(rgb(color))
}
