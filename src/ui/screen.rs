use super::components::{
    captioned, hint, secondary_button, section_label, status_dot, toggle_switch,
};
use super::*;
use gpui::{Animation, AnimationExt, FontWeight, SharedString, relative};

type Pick = fn(&mut DownloaderApp, &'static str, &mut Context<DownloaderApp>);

impl Render for DownloaderApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_startup_update_check(window, cx);
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(TEXT))
            .child(self.header(cx))
            .child(
                div()
                    .id("body")
                    .flex()
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .justify_center()
                    .items_start()
                    .gap_6()
                    .p_8()
                    .child(self.download_card(cx))
                    .child(self.history_panel(cx)),
            )
            .child(self.status_bar())
            .when(self.playlist_dialog.is_some(), |this| {
                this.child(self.playlist_selection_modal(cx))
            })
            .when(self.error_detail_open, |this| {
                this.child(self.error_detail_modal(cx))
            })
    }
}

impl DownloaderApp {
    fn localized_option(&self, option: &str) -> String {
        self.t(match option {
            "Best" => "最高",
            "Any" => "指定なし",
            _ => option,
        })
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (tool_color, tool_text) = if self.binaries_ready {
            (GREEN, self.t("yt-dlp / ffmpeg 準備完了"))
        } else {
            (RED, self.t("yt-dlp / ffmpeg が見つかりません"))
        };
        let can_update = !self.downloading && !self.updating_yt_dlp && !self.updating_app;
        let update_label = if self.updating_yt_dlp {
            self.t("更新中...")
        } else {
            self.t("yt-dlp 更新")
        };
        let update_button = if can_update {
            secondary_button("update-yt-dlp", update_label)
                .h(px(36.0))
                .on_click(cx.listener(Self::update_yt_dlp))
        } else {
            div()
                .id("update-yt-dlp")
                .flex()
                .items_center()
                .justify_center()
                .h(px(36.0))
                .px_4()
                .rounded_md()
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(CARD))
                .text_sm()
                .text_color(rgb(MUTED))
                .cursor_not_allowed()
                .opacity(0.6)
                .child(update_label)
        };
        let can_update_app = !self.downloading
            && !self.updating_yt_dlp
            && !self.checking_app_update
            && !self.updating_app;
        let app_update_label = if self.updating_app {
            self.t("アプリ更新中...")
        } else if self.checking_app_update {
            self.t("確認中...")
        } else if let Some(release) = &self.available_app_update {
            self.t("{version} に更新")
                .replace("{version}", &release.tag)
        } else {
            self.t("アプリ更新")
        };
        let app_update_button = if can_update_app {
            if self.available_app_update.is_some() {
                div()
                    .id("update-app")
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(36.0))
                    .px_4()
                    .rounded_md()
                    .bg(rgb(BLUE))
                    .text_sm()
                    .text_color(rgb(TEXT))
                    .cursor_pointer()
                    .hover(|style| style.opacity(0.9))
                    .on_click(cx.listener(Self::update_app))
                    .child(app_update_label)
            } else {
                secondary_button("update-app", app_update_label)
                    .h(px(36.0))
                    .on_click(cx.listener(Self::update_app))
            }
        } else {
            div()
                .id("update-app")
                .flex()
                .items_center()
                .justify_center()
                .h(px(36.0))
                .px_4()
                .rounded_md()
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(CARD))
                .text_sm()
                .text_color(rgb(MUTED))
                .cursor_not_allowed()
                .opacity(0.6)
                .child(app_update_label)
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .px_8()
            .h(px(64.0))
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(32.0))
                            .rounded_lg()
                            .bg(rgb(BLUE))
                            .text_sm()
                            .child("S"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("SagamiDLP"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .child("YouTube Downloader"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .h(px(32.0))
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(CARD))
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(status_dot(tool_color))
                            .child(tool_text),
                    )
                    .child(self.language_picker(cx))
                    .child(update_button)
                    .child(app_update_button)
                    .child(
                        secondary_button("open-folder", self.t("保存先を開く"))
                            .h(px(36.0))
                            .on_click(cx.listener(Self::open_folder)),
                    ),
            )
    }

    fn language_picker(&self, cx: &mut Context<DownloaderApp>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(self.t("言語"))
            .children(Language::ALL.into_iter().map(|language| {
                let active = self.config.language == language;
                div()
                    .id(SharedString::from(format!("language-{:?}", language)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(32.0))
                    .px_2()
                    .rounded_md()
                    .text_xs()
                    .text_color(rgb(if active { TEXT } else { MUTED }))
                    .when(active, |this| this.bg(rgb(BLUE)))
                    .when(!active, |this| {
                        this.cursor_pointer().hover(|style| style.bg(rgb(HOVER)))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_language(language, cx)
                    }))
                    .child(language.label())
            }))
    }

    fn status_bar(&self) -> impl IntoElement {
        let color = if self.status_is_error {
            RED
        } else if self.downloading
            || self.fetching_playlist
            || self.updating_yt_dlp
            || self.updating_app
            || self.checking_app_update
        {
            BLUE
        } else {
            GREEN
        };
        let message = self.t(self.status.lines().next().unwrap_or_default());
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .px_8()
            .h(px(32.0))
            .border_t_1()
            .border_color(rgb(BORDER))
            .bg(rgb(CARD))
            .text_xs()
            .text_color(rgb(MUTED))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .items_center()
                    .gap_2()
                    .child(status_dot(color))
                    .child(div().truncate().child(message)),
            )
            .child(format!("v{}", env!("CARGO_PKG_VERSION")))
    }

    fn download_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let validation = self.validate();
        let can_start = validation.is_ok();
        let audio = self.output_format.is_audio();
        let audio_language_label = self
            .audio_languages
            .iter()
            .filter(|language| {
                language.code.is_empty() || self.audio_languages_url == self.url.trim()
            })
            .find(|language| language.code == self.audio_language)
            .map(|language| {
                if language.code.is_empty() {
                    self.t("自動")
                } else {
                    language.label.clone()
                }
            })
            .unwrap_or_else(|| {
                if self.audio_language.is_empty() {
                    self.t("自動")
                } else {
                    format!("{} ({})", self.audio_language, self.t("未検出"))
                }
            });
        let url = self.url.trim();
        let url_invalid = !url.is_empty() && !downloader::has_http_scheme(url);
        let trim_error = self.trim_error();
        let blocker = if !url.is_empty() && !url_invalid && trim_error.is_none() {
            validation.clone().err()
        } else {
            None
        };

        let (label, bg, text, clickable) = if self.downloading {
            (self.t("ダウンロードを停止"), STOP, TEXT, true)
        } else if self.fetching_playlist {
            (self.t("動画一覧を取得中..."), DISABLED, 0x6B7280, false)
        } else if can_start {
            (self.t("ダウンロードを開始"), BLUE, TEXT, true)
        } else {
            (self.t("ダウンロードを開始"), DISABLED, 0x6B7280, false)
        };
        let button = div()
            .id("download-button")
            .flex()
            .items_center()
            .justify_center()
            .h(px(48.0))
            .rounded_lg()
            .bg(rgb(bg))
            .text_color(rgb(text))
            .text_sm()
            .child(label);
        let button = if clickable {
            button
                .cursor_pointer()
                .hover(|style| style.opacity(0.9))
                .on_click(cx.listener(Self::start_download))
        } else {
            button.cursor_not_allowed()
        };

        div()
            .flex()
            .flex_col()
            .w(px(620.0))
            .gap_5()
            .rounded_xl()
            .border_1()
            .border_color(rgb(PANEL_BORDER))
            .bg(rgb(CARD))
            .p_8()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("動画をダウンロード")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(MUTED))
                            .child(self.t("URLを貼り付けて、形式・画質・音声を設定")),
                    ),
            )
            // URL
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_label(self.t("動画URL")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(self.input_field(
                                InputField::Url,
                                "https://www.youtube.com/watch?v=...",
                                true,
                                url_invalid,
                                cx,
                            ))
                            .when(self.url.is_empty(), |this| {
                                this.child(
                                secondary_button("paste-url", self.t("貼り付け"))
                                        .on_click(cx.listener(Self::paste_url)),
                                )
                            }),
                    )
                    .when(url_invalid, |this| {
                        this.child(hint(
                            self.t("http:// または https:// で始まるURLを入力してください"),
                            RED,
                        ))
                    }),
            )
            // Trimming
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .id("trim-toggle")
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_click(cx.listener(Self::toggle_trim))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(section_label(self.t("トリミング（カット）")))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(MUTED))
                                            .child(self.t("指定した範囲だけをダウンロードします")),
                                    ),
                            )
                            .child(toggle_switch(self.trimming_enabled)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .when(!self.trimming_enabled, |this| this.opacity(0.45))
                            .child(self.input_field(
                                InputField::TrimStart,
                                self.t("開始 (例 0:00)"),
                                self.trimming_enabled,
                                trim_error.is_some(),
                                cx,
                            ))
                            .child(div().text_sm().text_color(rgb(MUTED)).child("～"))
                            .child(self.input_field(
                                InputField::TrimEnd,
                                self.t("終了 (例 0:15)"),
                                self.trimming_enabled,
                                trim_error.is_some(),
                                cx,
                            )),
                    )
                    .when_some(trim_error.clone(), |this, message| {
                        this.child(hint(message, RED))
                    }),
            )
            // Folder
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_label(self.t("保存先フォルダ")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(self.input_field(
                                InputField::Folder,
                                self.t("保存先フォルダ"),
                                true,
                                false,
                                cx,
                            ))
                            .child(
                                secondary_button("choose-folder", self.t("参照"))
                                    .on_click(cx.listener(Self::choose_folder)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .id("advanced-settings-toggle")
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .p_3()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(FIELD))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(HOVER)))
                            .on_click(cx.listener(Self::toggle_advanced_settings))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(section_label(self.t("詳細設定")))
                                    .child(div().text_xs().text_color(rgb(MUTED)).child(format!(
                                        "{} · {} · {} · {} · {}",
                                        self.output_format.label(),
                                        self.localized_option(&self.video_quality),
                                        self.localized_option(&self.video_fps),
                                        audio_language_label,
                                        self.t(self.filename_template.label())
                                    ))),
                            )
                            .child(div().text_xs().text_color(rgb(MUTED)).child(
                                if self.advanced_settings_open {
                                    self.t("閉じる")
                                } else {
                                    self.t("開く")
                                },
                            )),
                    )
                    .when(
                        self.advanced_settings_open || self.advanced_settings_closing,
                        |this| {
                            let opening = self.advanced_settings_open;
                            let anim_id = SharedString::from(format!(
                                "advanced-settings-panel-{}",
                                self.advanced_settings_anim_seq
                            ));
                            let animation = if opening {
                                Animation::new(Duration::from_millis(280)).with_easing(|t| {
                                    if t >= 1.0 {
                                        1.0
                                    } else {
                                        1.0 - 2.0f32.powf(-10.0 * t)
                                    }
                                })
                            } else {
                                Animation::new(Duration::from_millis(220))
                                    .with_easing(|t| 1.0 - (1.0 - t).powi(3))
                            };
                            this.child(
                                div()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .relative()
                                            .flex()
                                            .flex_col()
                                            .gap_3()
                                            .px_3()
                                            .child(section_label(self.t("出力設定")))
                                            .child(captioned(
                                                self.t("形式"),
                                                self.segmented(
                                                    "format",
                                                    &OutputFormat::LABELS,
                                                    self.output_format.label(),
                                                    true,
                                                    Self::set_format,
                                                    cx,
                                                ),
                                            ))
                                            .child(captioned(
                                                if audio {
                                                    self.t("解像度（音声のみでは無効）")
                                                } else {
                                                    self.t("解像度")
                                                },
                                                self.segmented(
                                                    "quality",
                                                    &QUALITY_OPTIONS,
                                                    &self.video_quality,
                                                    !audio,
                                                    Self::set_quality,
                                                    cx,
                                                ),
                                            ))
                                            .child(captioned(
                                                self.t("フレームレート"),
                                                self.segmented(
                                                    "fps",
                                                    &FPS_OPTIONS,
                                                    &self.video_fps,
                                                    !audio,
                                                    Self::set_fps,
                                                    cx,
                                                ),
                                            ))
                                            .child(captioned(
                                                self.t("音声品質（MP3 / M4A）"),
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .child(self.segmented(
                                                        "audio-quality",
                                                        &AudioQuality::LABELS,
                                                        self.audio_quality.label(),
                                                        self.output_format.supports_audio_quality(),
                                                        Self::set_audio_quality,
                                                        cx,
                                                    ))
                                                    .child(hint(
                                                        if self.output_format == OutputFormat::Wav {
                                                            self.t("WAV は非圧縮のため品質設定は適用されません")
                                                        } else if self.output_format.supports_audio_quality() {
                                                            self.t("ビットレートが高いほど音質・ファイルサイズが大きくなります")
                                                        } else {
                                                            self.t("音声形式を選択すると設定できます")
                                                        },
                                                        MUTED,
                                                    )),
                                            ))
                                            .child(captioned(self.t("音声言語"), self.audio_language_picker(cx)))
                                            .child(captioned(self.t("字幕"), self.subtitle_picker(cx)))
                                            .child(captioned(
                                                self.t("ファイル名"),
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .child(self.segmented(
                                                        "filename-template",
                                                        &FilenameTemplate::LABELS,
                                                        self.filename_template.label(),
                                                        true,
                                                        Self::set_filename_template,
                                                        cx,
                                                    ))
                                                    .child(hint(
                                                        self.t(self.filename_template.preview_template())
                                                            .replace("{ext}", self.output_format.as_str()),
                                                        MUTED,
                                                    )),
                                            )),
                                    )
                                    .with_animation(anim_id, animation, move |this, delta| {
                                        let progress = if opening { delta } else { 1.0 - delta };
                                        this.max_h(px(820.0 * progress))
                                            .pt(px(4.0 * progress))
                                            .mt(px(-12.0 * (1.0 - progress)))
                                            .opacity((progress * 1.4).min(1.0))
                                    }),
                            )
                        },
                    ),
            )
            // Action area
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(button)
                    .when_some(blocker, |this, message| this.child(hint(message, RED)))
                    .when(self.downloading, |this| this.child(self.progress_card()))
                    .when_some(self.last_output.clone(), |this, output| {
                        this.child(self.result_card(output, cx))
                    })
                    .when_some(self.error_detail.clone(), |this, detail| {
                        this.child(self.error_card(detail, cx))
                    }),
            )
    }

    fn audio_language_picker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_label = self
            .audio_languages
            .iter()
            .filter(|language| {
                language.code.is_empty() || self.audio_languages_url == self.url.trim()
            })
            .find(|language| language.code == self.audio_language)
            .map(|language| {
                if language.code.is_empty() {
                    self.t("自動")
                } else {
                    language.label.clone()
                }
            })
            .unwrap_or_else(|| {
                if self.audio_language.is_empty() {
                    self.t("自動")
                } else {
                    format!("{} ({})", self.audio_language, self.t("未検出"))
                }
            });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("audio-language-current")
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_between()
                            .h(px(42.0))
                            .px_3()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(FIELD))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(HOVER)))
                            .on_click(cx.listener(Self::toggle_audio_language_picker))
                            .child(div().text_sm().child(selected_label))
                            .child(div().text_xs().text_color(rgb(MUTED)).child(self.t("選択 ▾"))),
                    )
                    .child(
                        secondary_button(
                            "fetch-audio-languages",
                            if self.fetching_audio_languages {
                                self.t("候補取得中...")
                            } else {
                                self.t("候補を取得（-F）")
                            },
                        )
                        .on_click(cx.listener(Self::fetch_audio_languages)),
                    ),
            )
            .when(self.audio_language_picker_open, |this| {
                this.child(
                    div()
                        .id("audio-language-options")
                        .flex()
                        .flex_col()
                        .max_h(px(180.0))
                        .overflow_y_scroll()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(BORDER))
                        .bg(rgb(FIELD))
                        .children(
                            self.audio_languages
                                .iter()
                                .filter(|language| {
                                    language.code.is_empty()
                                        || self.audio_languages_url == self.url.trim()
                                })
                                .map(|language| {
                                    let code = language.code.clone();
                                    let label = if code.is_empty() {
                                        self.t("自動")
                                    } else {
                                        language.label.clone()
                                    };
                                    let selected = code == self.audio_language;
                                    div()
                                        .id(SharedString::from(format!("audio-language-{code}")))
                                        .flex()
                                        .items_center()
                                        .h(px(34.0))
                                        .px_3()
                                        .when(selected, |this| {
                                            this.bg(rgb(BLUE)).text_color(rgb(0xFFFFFF))
                                        })
                                        .when(!selected, |this| {
                                            this.text_color(rgb(MUTED))
                                                .hover(|style| style.bg(rgb(HOVER)))
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(
                                            move |this, _: &ClickEvent, _, cx| {
                                                this.set_audio_language(code.clone(), cx);
                                            },
                                        ))
                                        .child(label)
                                }),
                        ),
                )
            })
            .child(hint(
                self.t("候補は yt-dlp -F の音声形式から取得します。検出されない場合は自動選択になります。"),
                MUTED,
            ))
    }

    fn subtitle_picker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let languages_match_url = self.subtitle_languages_url == self.url.trim();
        let selected_label = self
            .subtitle_languages
            .iter()
            .filter(|_| languages_match_url)
            .find(|language| language.code == self.subtitle_language)
            .map(|language| {
                let source = match (language.has_manual, language.has_automatic) {
                    (true, true) => self.t("手動・自動字幕"),
                    (true, false) => self.t("手動字幕"),
                    (false, true) => self.t("自動字幕"),
                    (false, false) => self.t("字幕"),
                };
                format!("{} ({source})", language.label)
            })
            .unwrap_or_else(|| {
                if self.subtitle_language.is_empty() {
                    self.t("言語を選択してください")
                } else {
                    format!("{} ({})", self.subtitle_language, self.t("未検出"))
                }
            });

        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .id("subtitle-toggle")
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .on_click(cx.listener(Self::toggle_subtitles))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(section_label(self.t("字幕を SRT ファイルで保存")))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .child(self.t("手動字幕・自動生成字幕に対応")),
                            ),
                    )
                    .child(toggle_switch(self.subtitles_enabled)),
            )
            .when(self.subtitles_enabled, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("subtitle-language-current")
                                .flex_1()
                                .flex()
                                .items_center()
                                .justify_between()
                                .h(px(42.0))
                                .px_3()
                                .rounded_md()
                                .border_1()
                                .border_color(rgb(BORDER))
                                .bg(rgb(FIELD))
                                .cursor_pointer()
                                .hover(|style| style.bg(rgb(HOVER)))
                                .on_click(cx.listener(Self::toggle_subtitle_language_picker))
                                .child(div().text_sm().child(selected_label))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(MUTED))
                                        .child(self.t("選択 ▾")),
                                ),
                        )
                        .child(
                            secondary_button(
                                "fetch-subtitle-languages",
                                if self.fetching_subtitle_languages {
                                    self.t("候補取得中...")
                                } else {
                                    self.t("候補を取得")
                                },
                            )
                            .on_click(cx.listener(Self::fetch_subtitle_languages)),
                        ),
                )
                .when(self.subtitle_language_picker_open, |this| {
                    this.child(
                        div()
                            .id("subtitle-language-options")
                            .flex()
                            .flex_col()
                            .max_h(px(180.0))
                            .overflow_y_scroll()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(FIELD))
                            .children(
                                self.subtitle_languages
                                    .iter()
                                    .filter(|_| languages_match_url)
                                    .map(|language| {
                                        let code = language.code.clone();
                                        let label = language.label.clone();
                                        let source =
                                            match (language.has_manual, language.has_automatic) {
                                                (true, true) => self.t("手動・自動字幕"),
                                                (true, false) => self.t("手動字幕"),
                                                (false, true) => self.t("自動字幕"),
                                                (false, false) => self.t("字幕"),
                                            };
                                        let selected = code == self.subtitle_language;
                                        div()
                                            .id(SharedString::from(format!(
                                                "subtitle-language-{code}"
                                            )))
                                            .flex()
                                            .items_center()
                                            .h(px(34.0))
                                            .px_3()
                                            .when(selected, |this| {
                                                this.bg(rgb(BLUE)).text_color(rgb(0xFFFFFF))
                                            })
                                            .when(!selected, |this| {
                                                this.text_color(rgb(MUTED))
                                                    .hover(|style| style.bg(rgb(HOVER)))
                                            })
                                            .cursor_pointer()
                                            .on_click(cx.listener(
                                                move |this, _: &ClickEvent, _, cx| {
                                                    this.set_subtitle_language(code.clone(), cx);
                                                },
                                            ))
                                            .child(format!("{label}（{source}）"))
                                    }),
                            ),
                    )
                })
            })
            .when(self.subtitles_enabled, |this| {
                this.child(hint(
                    self.t("選択した言語の字幕を動画と同じフォルダに .srt で保存します"),
                    MUTED,
                ))
            })
    }

    fn segmented(
        &self,
        id: &'static str,
        options: &'static [&'static str],
        selected: &str,
        enabled: bool,
        pick: Pick,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .gap_1()
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(FIELD))
            .when(!enabled, |this| this.opacity(0.4))
            .children(options.iter().copied().enumerate().map(|(index, option)| {
                let active = option == selected;
                let segment = div()
                    .id(SharedString::from(format!("{id}-{index}")))
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .h(px(32.0))
                    .rounded_sm()
                    .text_sm()
                    .when(active, |this| this.bg(rgb(BLUE)).text_color(rgb(0xFFFFFF)))
                    .when(!active, |this| this.text_color(rgb(MUTED)));
                if enabled {
                    segment
                        .cursor_pointer()
                        .when(!active, |this| this.hover(|style| style.bg(rgb(HOVER))))
                        .on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| pick(this, option, cx)),
                        )
                        .child(self.localized_option(option))
                        .into_any_element()
                } else {
                    segment
                        .child(self.localized_option(option))
                        .into_any_element()
                }
            }))
    }

    fn progress_card(&self) -> impl IntoElement {
        let (percent, speed, eta, title) = match &self.progress_info {
            Some(info) => (
                info.percent,
                info.speed.clone(),
                info.eta.clone(),
                info.title.clone(),
            ),
            None => (0, String::new(), String::new(), self.t("接続中…")),
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(FIELD))
            .when_some(self.playlist_progress, |this, playlist| {
                let remaining = playlist_remaining_count(playlist);
                let position_label = if playlist.current == 0 {
                    self.t("全 {count} 件")
                        .replace("{count}", &playlist.total.to_string())
                } else {
                    self.t("{current} / {total} 件目")
                        .replace("{current}", &playlist.current.to_string())
                        .replace("{total}", &playlist.total.to_string())
                };
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_xs()
                        .child(div().text_color(rgb(MUTED)).child(position_label))
                        .child(
                            div().text_color(rgb(BLUE)).child(
                                self.t("残り {count} 件")
                                    .replace("{count}", &remaining.to_string()),
                            ),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(div().flex_1().min_w(px(0.0)).truncate().text_sm().child(
                        if title.is_empty() {
                            self.t("ダウンロード中")
                        } else {
                            title
                        },
                    ))
                    .child(div().text_sm().child(format!("{percent}%"))),
            )
            .child(
                div().h(px(6.0)).rounded_full().bg(rgb(BORDER)).child(
                    div()
                        .h(px(6.0))
                        .w(relative(f32::from(percent) / 100.0))
                        .rounded_full()
                        .bg(rgb(BLUE)),
                ),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(format!("{} {}", self.t("速度"), or_dash(&speed)))
                    .child(format!("{} {}", self.t("残り"), or_dash(&eta))),
            )
    }

    fn result_card(&self, output: LastDownloadOutput, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if output.is_collection {
            self.t("{count} 件の動画をダウンロードしました")
                .replace("{count}", &output.count.to_string())
        } else {
            self.t("ダウンロードが完了しました")
        };
        let subtitle = if output.is_collection {
            output
                .path
                .parent()
                .map(|dir| dir.display().to_string())
                .unwrap_or_else(|| output.path.display().to_string())
        } else {
            output
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let elapsed_text = format!(
            "{}{}",
            self.t("所要時間: "),
            format_elapsed_for_language(self.config.language, output.elapsed)
        );
        let path = output.path;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(rgb(GREEN_BORDER))
            .bg(rgb(GREEN_BG))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(status_dot(GREEN))
                            .child(div().text_sm().child(title)),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child(elapsed_text)),
            )
            .child(
                div()
                    .truncate()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(subtitle),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        secondary_button("reveal-file", self.t("ファイルの場所を開く"))
                            .h(px(36.0))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.reveal(&path, cx)
                            })),
                    )
                    .child(
                        secondary_button("dismiss-result", self.t("閉じる"))
                            .h(px(36.0))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.last_output = None;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn error_card(&self, detail: String, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(rgb(RED_BORDER))
            .bg(rgb(RED_BG))
            .child(
                div()
                    .max_h(px(140.0))
                    .overflow_hidden()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(detail),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        secondary_button("error-detail-open", self.t("詳細を見る"))
                            .h(px(36.0))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.error_detail_open = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        secondary_button("copy-error", self.t("ログをコピー"))
                            .h(px(36.0))
                            .on_click(cx.listener(Self::copy_error_log)),
                    )
                    .child(
                        secondary_button("dismiss-error", self.t("閉じる"))
                            .h(px(36.0))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.error_detail = None;
                                this.error_detail_open = false;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn error_detail_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let detail = self.error_detail.clone().unwrap_or_default();
        div()
            .id("error-detail-backdrop")
            .absolute()
            .inset_0()
            .bg(gpui::rgba(0x000000B8))
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                div()
                    .id("error-detail-dialog")
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w(px(720.0))
                    .max_h(px(680.0))
                    .p_6()
                    .rounded_xl()
                    .border_1()
                    .border_color(rgb(RED_BORDER))
                    .bg(rgb(CARD))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .text_color(rgb(RED))
                                    .child(self.t("エラーの詳細")),
                            )
                            .child(
                                secondary_button("error-detail-close-top", self.t("閉じる"))
                                    .h(px(32.0))
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.error_detail_open = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("error-detail-text")
                            .max_h(px(520.0))
                            .overflow_y_scroll()
                            .p_3()
                            .rounded_md()
                            .bg(rgb(FIELD))
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(detail),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                secondary_button("error-detail-copy", self.t("ログをコピー"))
                                    .h(px(36.0))
                                    .on_click(cx.listener(Self::copy_error_log)),
                            )
                            .child(
                                secondary_button("error-detail-close", self.t("閉じる"))
                                    .h(px(36.0))
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.error_detail_open = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }

    fn history_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let history = &self.config.history;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(300.0))
            .rounded_xl()
            .border_1()
            .border_color(rgb(PANEL_BORDER))
            .bg(rgb(HISTORY_CARD))
            .p_5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.t("最近のダウンロード")),
                    )
                    .when(!history.is_empty(), |this| {
                        this.child(
                            div()
                                .id("clear-history")
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .cursor_pointer()
                                .hover(|style| style.text_color(rgb(TEXT)))
                                .on_click(cx.listener(Self::clear_history))
                                .child(self.t("消去")),
                        )
                    }),
            )
            .when(history.is_empty(), |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(self.t("完了したダウンロードがここに表示されます")),
                )
            })
            .children(history.iter().enumerate().map(|(index, entry)| {
                let path = entry.path.clone();
                let folder = entry
                    .path
                    .parent()
                    .map(|parent| parent.to_string_lossy().into_owned())
                    .unwrap_or_default();
                div()
                    .id(SharedString::from(format!("history-{index}")))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(HOVER)))
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.reveal(&path, cx)),
                    )
                    .child(div().truncate().text_sm().child(entry.title.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(folder),
                    )
            }))
    }

    fn playlist_selection_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(dialog) = &self.playlist_dialog else {
            return div().into_any_element();
        };
        let total = dialog.info.entries.len();
        let selected_count = dialog.selected.len();
        let visible = dialog.visible_entries(&self.playlist_search);
        let visible_count = visible.len();

        let source_kind = if dialog.info.is_channel {
            self.t("チャンネル")
        } else {
            self.t("プレイリスト")
        };
        let detected_message = if dialog.info.source_name.is_empty() {
            self.t("{source}を検出しました（{count} 件）。")
                .replace("{source}", &source_kind)
                .replace("{count}", &total.to_string())
        } else {
            self.t("{source}「{name}」を検出しました（{count} 件）。")
                .replace("{source}", &source_kind)
                .replace("{name}", &dialog.info.source_name)
                .replace("{count}", &total.to_string())
        };

        let sanitized_folder = playlist::sanitize_folder_name(&dialog.info.source_name);
        let create_folder_enabled = sanitized_folder.is_some();
        let create_folder_checked = create_folder_enabled && self.create_collection_folder;
        let folder_checkbox_label = match &sanitized_folder {
            Some(name) => self
                .t("フォルダを作成して保存（{name}）")
                .replace("{name}", name),
            None => self.t("フォルダを作成して保存（名前を取得できませんでした）"),
        };

        let sort_buttons = PlaylistSortMode::ALL.into_iter().map(|(mode, label)| {
            let active = dialog.sort_mode == mode;
            div()
                .id(SharedString::from(format!("playlist-sort-{label}")))
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .h(px(32.0))
                .rounded_md()
                .border_1()
                .border_color(rgb(if active { BLUE } else { BORDER }))
                .bg(rgb(if active { BLUE } else { FIELD }))
                .text_xs()
                .text_color(rgb(if active { TEXT } else { MUTED }))
                .cursor_pointer()
                .when(!active, |this| this.hover(|style| style.bg(rgb(HOVER))))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_playlist_sort(mode, cx);
                }))
                .child(self.t(label))
        });

        let selected_button = if selected_count > 0 {
            div()
                .id("playlist-download-selected")
                .flex()
                .items_center()
                .justify_center()
                .h(px(38.0))
                .px_4()
                .rounded_md()
                .border_1()
                .border_color(rgb(BLUE))
                .bg(rgb(CARD))
                .text_sm()
                .text_color(rgb(TEXT))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(HOVER)))
                .on_click(cx.listener(Self::download_selected_playlist))
                .child(
                    self.t("選択のみダウンロード ({count})")
                        .replace("{count}", &selected_count.to_string()),
                )
        } else {
            div()
                .id("playlist-download-selected")
                .flex()
                .items_center()
                .justify_center()
                .h(px(38.0))
                .px_4()
                .rounded_md()
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(DISABLED))
                .text_sm()
                .text_color(rgb(0x6B7280))
                .cursor_not_allowed()
                .child(self.t("選択のみダウンロード"))
        };

        div()
            .id("playlist-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(gpui::rgba(0x000000B8))
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                div()
                    .id("playlist-modal-card")
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w(px(680.0))
                    .max_h(px(720.0))
                    .p_6()
                    .rounded_xl()
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(CARD))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_base().child(self.t("動画選択")))
                            .child(
                                secondary_button("playlist-close", self.t("閉じる"))
                                    .h(px(32.0))
                                    .on_click(cx.listener(Self::close_playlist_dialog)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_3()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(FIELD))
                            .child(div().text_sm().child(detected_message))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .child(self.t("ダウンロードする動画を選択してください。")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .child(self.t("並び順")),
                            )
                            .children(sort_buttons),
                    )
                    .child(div().flex().w_full().child(self.input_field(
                        InputField::PlaylistSearch,
                        self.t("タイトルで検索..."),
                        true,
                        false,
                        cx,
                    )))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div().text_xs().text_color(rgb(MUTED)).child(
                                    self.t("表示: {visible} 件 / 選択中: {selected} / {total} 件")
                                        .replace("{visible}", &visible_count.to_string())
                                        .replace("{selected}", &selected_count.to_string())
                                        .replace("{total}", &total.to_string()),
                                ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        secondary_button("playlist-select-all", self.t("全部選択"))
                                            .h(px(30.0))
                                            .on_click(
                                                cx.listener(Self::select_all_playlist_entries),
                                            ),
                                    )
                                    .child(
                                        secondary_button("playlist-invert", self.t("選択反転"))
                                            .h(px(30.0))
                                            .on_click(cx.listener(Self::invert_playlist_selection)),
                                    )
                                    .child(
                                        secondary_button("playlist-clear-all", self.t("全解除"))
                                            .h(px(30.0))
                                            .on_click(
                                                cx.listener(Self::clear_all_playlist_entries),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("playlist-entry-list")
                            .flex()
                            .flex_col()
                            .gap_1()
                            .h(px(280.0))
                            .overflow_y_scroll()
                            .p_2()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(FIELD))
                            .when(visible.is_empty(), |this| {
                                this.child(
                                    div()
                                        .p_4()
                                        .text_sm()
                                        .text_color(rgb(MUTED))
                                        .child(self.t("一致する動画がありません")),
                                )
                            })
                            .children(visible.into_iter().map(|entry| {
                                let index = entry.index;
                                let checked = dialog.selected.contains(&index);
                                div()
                                    .id(SharedString::from(format!("playlist-item-{index}")))
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .bg(rgb(if checked { 0x1D283A } else { FIELD }))
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(HOVER)))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.toggle_playlist_entry(index, cx);
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(18.0))
                                            .rounded_sm()
                                            .border_1()
                                            .border_color(rgb(if checked { BLUE } else { BORDER }))
                                            .bg(rgb(if checked { BLUE } else { CARD }))
                                            .text_xs()
                                            .text_color(rgb(TEXT))
                                            .child(if checked { "✓" } else { "" }),
                                    )
                                    .child(
                                        div()
                                            .w(px(42.0))
                                            .text_xs()
                                            .text_color(rgb(MUTED))
                                            .child(format!("#{index}")),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .truncate()
                                            .text_sm()
                                            .child(entry.title.clone()),
                                    )
                                    .when(!entry.upload_date.is_empty(), |this| {
                                        this.child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(MUTED))
                                                .child(entry.upload_date.clone()),
                                        )
                                    })
                            })),
                    )
                    .child(
                        div()
                            .id("playlist-create-folder")
                            .flex()
                            .items_center()
                            .gap_3()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(FIELD))
                            .when(create_folder_enabled, |this| {
                                this.cursor_pointer()
                                    .hover(|style| style.bg(rgb(HOVER)))
                                    .on_click(cx.listener(Self::toggle_create_collection_folder))
                            })
                            .when(!create_folder_enabled, |this| {
                                this.opacity(0.5).cursor_not_allowed()
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .size(px(18.0))
                                    .rounded_sm()
                                    .border_1()
                                    .border_color(rgb(if create_folder_checked {
                                        BLUE
                                    } else {
                                        BORDER
                                    }))
                                    .bg(rgb(if create_folder_checked { BLUE } else { CARD }))
                                    .text_xs()
                                    .text_color(rgb(TEXT))
                                    .child(if create_folder_checked { "✓" } else { "" }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .truncate()
                                    .text_sm()
                                    .text_color(rgb(TEXT))
                                    .child(folder_checkbox_label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(
                                secondary_button("playlist-cancel", self.t("キャンセル"))
                                    .h(px(38.0))
                                    .on_click(cx.listener(Self::close_playlist_dialog)),
                            )
                            .child(selected_button)
                            .child(
                                div()
                                    .id("playlist-download-all")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .h(px(38.0))
                                    .px_4()
                                    .rounded_md()
                                    .bg(rgb(BLUE))
                                    .text_sm()
                                    .text_color(rgb(TEXT))
                                    .cursor_pointer()
                                    .hover(|style| style.opacity(0.9))
                                    .on_click(cx.listener(Self::download_all_playlist))
                                    .child(self.t("全部ダウンロード")),
                            ),
                    ),
            )
            .into_any_element()
    }
}

fn or_dash(value: &str) -> &str {
    if value.is_empty() { "—" } else { value }
}
