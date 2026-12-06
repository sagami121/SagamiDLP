use crate::error::AppError;
use sagami_dlp_i18n::Language;
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    #[default]
    Mp4,
    Mkv,
    Mp3,
    M4a,
    Wav,
}

impl OutputFormat {
    pub const LABELS: [&'static str; 5] = ["MP4", "MKV", "MP3", "M4A", "WAV"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Wav => "wav",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4",
            Self::Mkv => "MKV",
            Self::Mp3 => "MP3",
            Self::M4a => "M4A",
            Self::Wav => "WAV",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "MP4" => Some(Self::Mp4),
            "MKV" => Some(Self::Mkv),
            "MP3" => Some(Self::Mp3),
            "M4A" => Some(Self::M4a),
            "WAV" => Some(Self::Wav),
            _ => None,
        }
    }

    pub fn is_audio(self) -> bool {
        matches!(self, Self::Mp3 | Self::M4a | Self::Wav)
    }

    pub fn supports_audio_quality(self) -> bool {
        matches!(self, Self::Mp3 | Self::M4a)
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AudioQuality {
    Best,
    #[default]
    Kbps320,
    Kbps256,
    Kbps192,
    Kbps128,
}

impl AudioQuality {
    pub const LABELS: [&'static str; 5] = ["最高", "320 kbps", "256 kbps", "192 kbps", "128 kbps"];

    pub fn label(self) -> &'static str {
        match self {
            Self::Best => "最高",
            Self::Kbps320 => "320 kbps",
            Self::Kbps256 => "256 kbps",
            Self::Kbps192 => "192 kbps",
            Self::Kbps128 => "128 kbps",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "最高" => Some(Self::Best),
            "320 kbps" => Some(Self::Kbps320),
            "256 kbps" => Some(Self::Kbps256),
            "192 kbps" => Some(Self::Kbps192),
            "128 kbps" => Some(Self::Kbps128),
            _ => None,
        }
    }

    pub fn yt_dlp_value(self) -> &'static str {
        match self {
            Self::Best => "0",
            Self::Kbps320 => "320K",
            Self::Kbps256 => "256K",
            Self::Kbps192 => "192K",
            Self::Kbps128 => "128K",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FilenameTemplate {
    #[default]
    Title,
    DateTitle,
    ChannelTitle,
    PlaylistIndexTitle,
    TitleLanguage,
}

impl FilenameTemplate {
    pub const LABELS: [&'static str; 5] = [
        "タイトル",
        "[投稿日] タイトル",
        "チャンネル - タイトル",
        "番号 - タイトル",
        "タイトル - 言語",
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Title => "タイトル",
            Self::DateTitle => "[投稿日] タイトル",
            Self::ChannelTitle => "チャンネル - タイトル",
            Self::PlaylistIndexTitle => "番号 - タイトル",
            Self::TitleLanguage => "タイトル - 言語",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "タイトル" => Some(Self::Title),
            "[投稿日] タイトル" => Some(Self::DateTitle),
            "チャンネル - タイトル" => Some(Self::ChannelTitle),
            "番号 - タイトル" => Some(Self::PlaylistIndexTitle),
            "タイトル - 言語" => Some(Self::TitleLanguage),
            _ => None,
        }
    }

    pub fn yt_dlp_template(self) -> &'static str {
        match self {
            Self::Title => "%(title)s.%(ext)s",
            Self::DateTitle => "[%(upload_date>%Y-%m-%d|NA)s] %(title)s.%(ext)s",
            Self::ChannelTitle => "%(channel,uploader|不明)s - %(title)s.%(ext)s",
            Self::PlaylistIndexTitle => "%(playlist_index&{:02d} - |)s%(title)s.%(ext)s",
            Self::TitleLanguage => {
                "%(title)s - %(requested_formats.1.language,language|不明)s.%(ext)s"
            }
        }
    }

    pub fn preview_template(self) -> &'static str {
        match self {
            Self::Title => "例: 動画タイトル.{ext}",
            Self::DateTitle => "例: [2026-01-01] 動画タイトル.{ext}",
            Self::ChannelTitle => "例: チャンネル名 - 動画タイトル.{ext}",
            Self::PlaylistIndexTitle => "例: 01 - 動画タイトル.{ext}",
            Self::TitleLanguage => "例: 動画タイトル - 日本語.{ext}",
        }
    }

    pub fn preview(self, ext: &str) -> String {
        self.preview_template().replace("{ext}", ext)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct HistoryEntry {
    pub path: PathBuf,
    pub title: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct AppConfig {
    pub language: Language,
    pub download_directory: PathBuf,
    pub video_quality: String,
    pub video_fps: String,
    pub output_format: OutputFormat,
    pub audio_quality: AudioQuality,
    pub audio_language: String,
    pub subtitles_enabled: bool,
    pub subtitle_language: String,
    pub filename_template: FilenameTemplate,
    pub trim_enabled: bool,
    pub trim_start: String,
    pub trim_end: String,
    pub create_collection_folder: bool,
    // TOMLではテーブル配列は最後に置く必要があるため、必ず末尾に定義する
    pub history: Vec<HistoryEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let download_directory = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
            .join("Videos");

        Self {
            language: Language::default(),
            download_directory,
            video_quality: "1080p".to_owned(),
            video_fps: "60 fps".to_owned(),
            output_format: OutputFormat::Mp4,
            audio_quality: AudioQuality::default(),
            audio_language: String::new(),
            subtitles_enabled: false,
            subtitle_language: String::new(),
            filename_template: FilenameTemplate::Title,
            trim_enabled: false,
            trim_start: "0:00".to_owned(),
            trim_end: "0:15".to_owned(),
            create_collection_folder: true,
            history: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn load() -> Result<Self, AppError> {
        let path = config_path()?;
        match fs::read_to_string(&path) {
            Ok(contents) => toml::from_str(&contents).map_err(|source| AppError::ParseConfig {
                path,
                source: Box::new(source),
            }),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(AppError::ReadConfig { path, source }),
        }
    }

    pub fn save(&self) -> Result<(), AppError> {
        let path = config_path()?;
        let parent = path
            .parent()
            .ok_or_else(|| AppError::InvalidConfigPath(path.clone()))?;
        fs::create_dir_all(parent).map_err(|source| AppError::CreateConfigDirectory {
            path: parent.to_path_buf(),
            source,
        })?;

        let contents = toml::to_string_pretty(self)
            .map_err(|source| AppError::SerializeConfig(Box::new(source)))?;
        fs::write(&path, contents).map_err(|source| AppError::WriteConfig { path, source })
    }
}

fn config_path() -> Result<PathBuf, AppError> {
    dirs::config_dir()
        .map(|path| path.join("SagamiDLP").join("config.toml"))
        .ok_or(AppError::ConfigDirectoryUnavailable)
}

#[cfg(test)]
mod tests {
    use super::{AppConfig, AudioQuality, FilenameTemplate, HistoryEntry, OutputFormat};
    use sagami_dlp_i18n::Language;
    use std::path::PathBuf;

    #[test]
    fn toml_round_trip_preserves_user_settings() {
        let settings = AppConfig {
            language: Language::Korean,
            video_quality: "720p".to_owned(),
            video_fps: "30 fps".to_owned(),
            trim_enabled: true,
            create_collection_folder: false,
            output_format: OutputFormat::Mp3,
            audio_quality: AudioQuality::Kbps192,
            audio_language: "en".to_owned(),
            subtitles_enabled: true,
            subtitle_language: "ak".to_owned(),
            filename_template: FilenameTemplate::ChannelTitle,
            history: vec![HistoryEntry {
                path: PathBuf::from("clip.mp3"),
                title: "clip.mp3".to_owned(),
            }],
            ..AppConfig::default()
        };
        let serialized = toml::to_string(&settings).expect("settings should serialize");
        let parsed: AppConfig = toml::from_str(&serialized).expect("settings should parse");

        assert_eq!(parsed.language, Language::Korean);
        assert_eq!(parsed.video_quality, "720p");
        assert_eq!(parsed.video_fps, "30 fps");
        assert!(parsed.trim_enabled);
        assert!(!parsed.create_collection_folder);
        assert_eq!(parsed.output_format, OutputFormat::Mp3);
        assert_eq!(parsed.audio_quality, AudioQuality::Kbps192);
        assert_eq!(parsed.audio_language, "en");
        assert!(parsed.subtitles_enabled);
        assert_eq!(parsed.subtitle_language, "ak");
        assert_eq!(parsed.filename_template, FilenameTemplate::ChannelTitle);
        assert_eq!(parsed.history.len(), 1);
    }

    #[test]
    fn missing_fields_use_the_current_ui_defaults() {
        let parsed: AppConfig = toml::from_str("").expect("empty config should use defaults");

        assert_eq!(parsed.language, Language::Japanese);
        assert_eq!(parsed.video_quality, "1080p");
        assert_eq!(parsed.video_fps, "60 fps");
        assert!(!parsed.trim_enabled);
        assert_eq!(parsed.filename_template, FilenameTemplate::Title);
        assert_eq!(parsed.audio_quality, AudioQuality::Kbps320);
        assert!(parsed.audio_language.is_empty());
        assert!(!parsed.subtitles_enabled);
        assert!(parsed.subtitle_language.is_empty());
        assert!(parsed.create_collection_folder);
        assert!(parsed.history.is_empty());
    }

    #[test]
    fn title_language_filename_template_uses_selected_format_language() {
        assert_eq!(
            FilenameTemplate::TitleLanguage.yt_dlp_template(),
            "%(title)s - %(requested_formats.1.language,language|不明)s.%(ext)s"
        );
        assert_eq!(
            FilenameTemplate::TitleLanguage.preview("mp3"),
            "例: 動画タイトル - 日本語.mp3"
        );
    }

    #[test]
    fn format_labels_round_trip() {
        for label in OutputFormat::LABELS {
            assert_eq!(
                OutputFormat::from_label(label).map(OutputFormat::label),
                Some(label)
            );
        }
        for label in AudioQuality::LABELS {
            assert_eq!(
                AudioQuality::from_label(label).map(AudioQuality::label),
                Some(label)
            );
        }

        for label in FilenameTemplate::LABELS {
            assert_eq!(
                FilenameTemplate::from_label(label).map(FilenameTemplate::label),
                Some(label)
            );
        }
    }
}
