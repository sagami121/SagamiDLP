use crate::{
    downloader::{decode_process_output, find_binary},
    error::AppError,
};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    process::{Command, Stdio},
    sync::mpsc::Sender,
    thread,
};

const PLAYLIST_FETCH_LIMIT: usize = 4000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub index: usize,
    pub title: String,
    pub upload_date: String,
    pub view_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistInfo {
    pub normalized_url: String,
    pub is_channel: bool,
    pub source_name: String,
    pub entries: Vec<PlaylistEntry>,
}

pub fn looks_like_playlist_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("list=")
        || lower.contains("/playlist")
        || lower.contains("music.youtube.com/playlist")
}

pub fn looks_like_channel_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("youtube.com/channel/")
        || lower.contains("youtube.com/@")
        || lower.contains("youtube.com/user/")
        || lower.contains("youtube.com/c/")
}

pub fn is_collection_url(url: &str) -> bool {
    looks_like_playlist_url(url) || looks_like_channel_url(url)
}

pub fn normalize_channel_videos_url(url: &str) -> String {
    let raw = url.trim();
    if raw.is_empty() {
        return String::new();
    }

    let (base_and_path, suffix) = match raw.find(['?', '#']) {
        Some(pos) => (&raw[..pos], &raw[pos..]),
        None => (raw, ""),
    };
    let lower_path = base_and_path.to_ascii_lowercase();
    if ["/videos", "/streams", "/live", "/shorts"]
        .iter()
        .any(|token| lower_path.contains(token))
    {
        return raw.to_owned();
    }

    let trimmed = base_and_path.trim_end_matches('/');
    format!("{trimmed}/videos{suffix}")
}

pub fn fetch_playlist(
    url: &str,
    events: Sender<Result<PlaylistInfo, AppError>>,
) -> Result<(), AppError> {
    let yt_dlp = find_binary("yt-dlp").ok_or(AppError::MissingBinary("yt-dlp.exe"))?;
    let is_playlist = looks_like_playlist_url(url);
    let is_channel = looks_like_channel_url(url);
    let normalized_url = if is_channel && !is_playlist {
        normalize_channel_videos_url(url)
    } else {
        url.trim().to_owned()
    };

    tracing::info!(
        is_playlist,
        is_channel,
        url = %normalized_url,
        "Fetching playlist/channel entries"
    );

    let mut command = Command::new(&yt_dlp);
    command
        .args([
            "--flat-playlist",
            "--no-warnings",
            "--no-colors",
            "--encoding",
            "utf-8",
            "--ignore-errors",
            "--playlist-end",
            &PLAYLIST_FETCH_LIMIT.to_string(),
            "--print",
            "ENTRY:%(playlist_index)s\t%(upload_date)s\t%(view_count)s\t%(playlist_title)s\t%(channel)s\t%(uploader)s\t%(title)s",
            &normalized_url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    #[cfg(windows)]
    command.creation_flags(0x08000000);

    let child = command.spawn().map_err(AppError::SpawnDownloader)?;
    thread::spawn(move || {
        let result = match child.wait_with_output() {
            Ok(output) => {
                let stdout = decode_process_output(&output.stdout);
                let stderr = decode_process_output(&output.stderr);
                let info =
                    parse_playlist_output(&stdout, &normalized_url, is_channel && !is_playlist);
                if info.entries.is_empty() && !output.status.success() {
                    Err(AppError::DownloadFailed {
                        code: output.status.code(),
                        output: [stdout.trim(), stderr.trim()]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join("\n"),
                    })
                } else {
                    Ok(info)
                }
            }
            Err(error) => Err(AppError::WaitForDownloader(error)),
        };

        match &result {
            Ok(info) => tracing::info!(count = info.entries.len(), "Playlist/channel fetched"),
            Err(error) => tracing::warn!(%error, "Playlist/channel fetch failed"),
        }
        let _ = events.send(result);
    });

    Ok(())
}

fn clean_field(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed == "NA" || trimmed == "None" {
        String::new()
    } else {
        trimmed.to_owned()
    }
}

fn parse_playlist_output(stdout: &str, normalized_url: &str, is_channel: bool) -> PlaylistInfo {
    let mut entries = Vec::new();
    let mut source_name = String::new();

    for line in stdout.lines() {
        let Some(payload) = line.strip_prefix("ENTRY:") else {
            continue;
        };
        let mut parts = payload.splitn(7, '\t');
        let raw_index = parts.next().unwrap_or_default();
        let raw_date = parts.next().unwrap_or_default();
        let raw_views = parts.next().unwrap_or_default();
        let raw_playlist_title = parts.next().unwrap_or_default();
        let raw_channel = parts.next().unwrap_or_default();
        let raw_uploader = parts.next().unwrap_or_default();
        let raw_title = parts.next().unwrap_or_default();

        if source_name.is_empty() {
            let candidate = if is_channel {
                [raw_channel, raw_uploader, raw_playlist_title]
            } else {
                [raw_playlist_title, raw_channel, raw_uploader]
            };
            if let Some(name) = candidate
                .into_iter()
                .map(clean_field)
                .find(|name| !name.is_empty())
            {
                source_name = name;
            }
        }

        let fallback_index = entries.len() + 1;
        let index = raw_index.trim().parse::<usize>().unwrap_or(fallback_index);
        let upload_date = clean_field(raw_date);
        let view_count = raw_views.trim().parse::<u64>().unwrap_or(0);
        let title = clean_field(raw_title);
        let title = if title.is_empty() {
            "(タイトル未取得)".to_owned()
        } else {
            title
        };

        entries.push(PlaylistEntry {
            index,
            title,
            upload_date,
            view_count,
        });
    }

    PlaylistInfo {
        normalized_url: normalized_url.to_owned(),
        is_channel,
        source_name,
        entries,
    }
}

/// プレイリスト名やチャンネル名を Windows で安全なフォルダ名に整形する。
pub fn sanitize_folder_name(name: &str) -> Option<String> {
    let mut sanitized: String = name
        .trim()
        .chars()
        .map(|ch| {
            if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control()
            {
                '_'
            } else {
                ch
            }
        })
        .collect();

    while sanitized.ends_with([' ', '.']) {
        sanitized.pop();
    }
    let sanitized = sanitized.trim_start().to_owned();
    if sanitized.is_empty() {
        return None;
    }

    let stem = sanitized
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    let is_reserved = matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if is_reserved {
        Some(format!("_{sanitized}"))
    } else {
        Some(sanitized)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        looks_like_channel_url, looks_like_playlist_url, normalize_channel_videos_url,
        parse_playlist_output, sanitize_folder_name,
    };

    #[test]
    fn detects_playlist_and_channel_urls() {
        assert!(looks_like_playlist_url(
            "https://www.youtube.com/playlist?list=PL123"
        ));
        assert!(looks_like_playlist_url(
            "https://www.youtube.com/watch?v=abc&list=PL123"
        ));
        assert!(!looks_like_playlist_url(
            "https://www.youtube.com/watch?v=abc"
        ));

        assert!(looks_like_channel_url("https://www.youtube.com/@example"));
        assert!(looks_like_channel_url(
            "https://www.youtube.com/channel/UC123"
        ));
        assert!(!looks_like_channel_url(
            "https://www.youtube.com/watch?v=abc"
        ));
    }

    #[test]
    fn normalizes_channel_urls_to_videos_tab() {
        assert_eq!(
            normalize_channel_videos_url("https://www.youtube.com/@example"),
            "https://www.youtube.com/@example/videos"
        );
        assert_eq!(
            normalize_channel_videos_url("https://www.youtube.com/@example/"),
            "https://www.youtube.com/@example/videos"
        );
        assert_eq!(
            normalize_channel_videos_url("https://www.youtube.com/@example/streams"),
            "https://www.youtube.com/@example/streams"
        );
    }

    #[test]
    fn parses_flat_playlist_entries() {
        let stdout = "\
ENTRY:1\t20250101\t1200\tMy Playlist\tChannelA\tUploaderA\tFirst Video\n\
ENTRY:2\tNA\tNA\tMy Playlist\tChannelA\tUploaderA\tSecond\tVideo\n";
        let info =
            parse_playlist_output(stdout, "https://www.youtube.com/playlist?list=PL123", false);
        assert_eq!(info.source_name, "My Playlist");
        assert_eq!(info.entries.len(), 2);
        assert_eq!(info.entries[0].index, 1);
        assert_eq!(info.entries[0].title, "First Video");
        assert_eq!(info.entries[0].upload_date, "20250101");
        assert_eq!(info.entries[0].view_count, 1200);
        assert_eq!(info.entries[1].index, 2);
        assert_eq!(info.entries[1].title, "Second\tVideo");
        assert_eq!(info.entries[1].upload_date, "");
    }

    #[test]
    fn sanitizes_folder_names_for_windows() {
        assert_eq!(
            sanitize_folder_name("  My: Playlist / Test?  "),
            Some("My_ Playlist _ Test_".to_owned())
        );
        assert_eq!(
            sanitize_folder_name("Channel Name... "),
            Some("Channel Name".to_owned())
        );
        assert_eq!(sanitize_folder_name("CON"), Some("_CON".to_owned()));
        assert_eq!(sanitize_folder_name("   ...  "), None);
        assert_eq!(sanitize_folder_name(""), None);
    }
}
