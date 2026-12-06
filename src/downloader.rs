use crate::{
    config::{AudioQuality, FilenameTemplate, OutputFormat},
    error::AppError,
};
use std::{
    collections::HashSet,
    env, fs,
    io::BufRead,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadSummary {
    pub path: PathBuf,
    pub count: usize,
}

#[derive(Debug)]
pub enum DownloadEvent {
    Progress(ProgressInfo),
    PlaylistProgress(PlaylistProgress),
    Finished(Result<DownloadSummary, AppError>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaylistProgress {
    pub current: usize,
    pub total: usize,
}

#[derive(Clone, Debug, Default)]
pub struct ProgressInfo {
    pub percent: u8,
    pub speed: String,
    pub eta: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioLanguageOption {
    pub code: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleLanguageOption {
    pub code: String,
    pub label: String,
    pub has_manual: bool,
    pub has_automatic: bool,
}

pub struct RunningDownload {
    pub child: Arc<Mutex<Child>>,
    pub cancel_requested: Arc<AtomicBool>,
}

impl RunningDownload {
    pub fn cancel(&self) -> Result<(), AppError> {
        self.cancel_requested.store(true, Ordering::Relaxed);
        let mut child = self
            .child
            .lock()
            .map_err(|_| AppError::ProcessStatePoisoned)?;
        terminate_process_tree(&mut child).map_err(AppError::TerminateProcess)
    }
}

fn terminate_process_tree(child: &mut Child) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let pid = child.id().to_string();
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
        let taskkill_path = PathBuf::from(system_root)
            .join("System32")
            .join("taskkill.exe");
        let executable = if taskkill_path.is_file() {
            taskkill_path.to_string_lossy().into_owned()
        } else {
            "taskkill".to_string()
        };

        let mut command = Command::new(&executable);
        command
            .args(["/PID", &pid, "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x08000000);
        if let Ok(status) = command.status()
            && status.success()
        {
            return Ok(());
        }
        if child.try_wait()?.is_some() {
            return Ok(());
        }
    }
    child.kill()
}

pub fn binaries_ready() -> bool {
    find_binary("yt-dlp").is_some() && find_binary("ffmpeg").is_some()
}

pub fn fetch_subtitle_languages(
    url: &str,
    events: Sender<Result<Vec<SubtitleLanguageOption>, AppError>>,
) -> Result<(), AppError> {
    let yt_dlp = find_binary("yt-dlp").ok_or(AppError::MissingBinary("yt-dlp.exe"))?;
    let url = url.to_owned();
    let mut command = Command::new(yt_dlp);
    command
        .args([
            "--no-warnings",
            "--no-colors",
            "--encoding",
            "utf-8",
            "--list-subs",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    for (runtime, path) in detect_js_runtimes() {
        command.args(["--js-runtimes", &format!("{runtime}:{}", path.display())]);
    }
    command.arg(&url);
    #[cfg(windows)]
    command.creation_flags(0x08000000);

    let child = command.spawn().map_err(AppError::SpawnDownloader)?;
    thread::spawn(move || {
        let result = match child.wait_with_output() {
            Ok(output) => {
                let stdout = decode_process_output(&output.stdout);
                let stderr = decode_process_output(&output.stderr);
                if output.status.success() {
                    Ok(parse_subtitle_languages(&format!("{stdout}\n{stderr}")))
                } else {
                    Err(AppError::DownloadFailed {
                        code: output.status.code(),
                        output: [stdout.trim(), stderr.trim()]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join("\n"),
                    })
                }
            }
            Err(error) => Err(AppError::WaitForDownloader(error)),
        };
        let _ = events.send(result);
    });

    Ok(())
}

pub fn fetch_audio_languages(
    url: &str,
    events: Sender<Result<Vec<AudioLanguageOption>, AppError>>,
) -> Result<(), AppError> {
    let yt_dlp = find_binary("yt-dlp").ok_or(AppError::MissingBinary("yt-dlp.exe"))?;
    let url = url.to_owned();
    let mut command = Command::new(yt_dlp);
    command
        .args(["--no-warnings", "--no-colors", "--encoding", "utf-8", "-F"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    for (runtime, path) in detect_js_runtimes() {
        command.args(["--js-runtimes", &format!("{runtime}:{}", path.display())]);
    }
    command.arg(&url);
    #[cfg(windows)]
    command.creation_flags(0x08000000);

    let child = command.spawn().map_err(AppError::SpawnDownloader)?;
    thread::spawn(move || {
        let result = match child.wait_with_output() {
            Ok(output) => {
                let stdout = decode_process_output(&output.stdout);
                let stderr = decode_process_output(&output.stderr);
                if output.status.success() {
                    Ok(parse_audio_languages(&format!("{stdout}\n{stderr}")))
                } else {
                    Err(AppError::DownloadFailed {
                        code: output.status.code(),
                        output: [stdout.trim(), stderr.trim()]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join("\n"),
                    })
                }
            }
            Err(error) => Err(AppError::WaitForDownloader(error)),
        };
        let _ = events.send(result);
    });

    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaylistSelection<'a> {
    None,
    All,
    Items(&'a str),
}

pub struct DownloadRequest<'a> {
    pub url: &'a str,
    pub folder: &'a Path,
    pub quality: &'a str,
    pub fps: &'a str,
    pub output_format: OutputFormat,
    pub audio_quality: AudioQuality,
    pub audio_language: &'a str,
    pub write_subtitles: bool,
    pub subtitle_language: &'a str,
    pub filename_template: FilenameTemplate,
    pub trim: Option<(&'a str, &'a str)>,
    pub playlist: PlaylistSelection<'a>,
}

pub fn start(
    request: DownloadRequest<'_>,
    events: Sender<DownloadEvent>,
) -> Result<RunningDownload, AppError> {
    let yt_dlp = find_binary("yt-dlp").ok_or(AppError::MissingBinary("yt-dlp.exe"))?;
    let ffmpeg = find_binary("ffmpeg").ok_or(AppError::MissingBinary("ffmpeg.exe"))?;

    fs::create_dir_all(request.folder).map_err(|source| AppError::CreateDirectory {
        path: request.folder.to_path_buf(),
        source,
    })?;
    if !request.folder.is_dir() {
        return Err(AppError::NotDirectory(request.folder.to_path_buf()));
    }
    let existing_files = snapshot_files(request.folder)?;

    let args = build_args(Some(ffmpeg.as_path()), &request);
    tracing::info!(
        quality = request.quality,
        fps = request.fps,
        format = request.output_format.as_str(),
        "Starting download"
    );
    let mut command = Command::new(&yt_dlp);
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    #[cfg(windows)]
    command.creation_flags(0x08000000);

    let mut child = command.spawn().map_err(AppError::SpawnDownloader)?;
    let Some(stdout) = child.stdout.take() else {
        child.kill().map_err(AppError::TerminateProcess)?;
        child.wait().map_err(AppError::WaitForDownloader)?;
        return Err(AppError::MissingStdout);
    };
    let stderr = child.stderr.take();
    let child = Arc::new(Mutex::new(child));
    let cancel_requested = Arc::new(AtomicBool::new(false));
    let worker_child = child.clone();
    let worker_cancel = cancel_requested.clone();
    let download_folder = request.folder.to_path_buf();

    thread::spawn(move || {
        let mut output_path: Option<(u8, PathBuf)> = None;
        let mut completed_paths: Vec<PathBuf> = Vec::new();
        let mut seen_completed: HashSet<PathBuf> = HashSet::new();
        let mut output_tail = Vec::new();
        let stderr_events = events.clone();
        let stderr_reader = stderr.map(|stderr| {
            thread::spawn(move || -> Result<String, AppError> {
                let mut reader = std::io::BufReader::new(stderr);
                let mut line_bytes = Vec::new();
                let mut lines = Vec::new();
                loop {
                    line_bytes.clear();
                    match reader.read_until(b'\n', &mut line_bytes) {
                        Ok(0) => break,
                        Ok(_) => {
                            if line_bytes.last() == Some(&b'\n') {
                                line_bytes.pop();
                            }
                            if line_bytes.last() == Some(&b'\r') {
                                line_bytes.pop();
                            }
                            let line = decode_process_output(&line_bytes);
                            if let Some(playlist_progress) = parse_playlist_item(&line) {
                                let _ = stderr_events
                                    .send(DownloadEvent::PlaylistProgress(playlist_progress));
                            }
                            if let Some(progress) =
                                line.strip_prefix("PROGRESS:").and_then(parse_progress_info)
                            {
                                let _ = stderr_events.send(DownloadEvent::Progress(progress));
                            }
                            lines.push(line);
                        }
                        Err(error) => return Err(AppError::ReadStderr(error)),
                    }
                }
                Ok(lines.join("\n"))
            })
        });

        let mut stdout_error = None;
        let mut stdout = std::io::BufReader::new(stdout);
        let mut line_bytes = Vec::new();
        loop {
            line_bytes.clear();
            match stdout.read_until(b'\n', &mut line_bytes) {
                Ok(0) => break,
                Ok(_) => {
                    if line_bytes.last() == Some(&b'\n') {
                        line_bytes.pop();
                    }
                    if line_bytes.last() == Some(&b'\r') {
                        line_bytes.pop();
                    }
                }
                Err(error) => {
                    stdout_error = Some(AppError::ReadStdout(error));
                    break;
                }
            }
            let line = decode_process_output(&line_bytes);
            if output_tail.len() == 20 {
                output_tail.remove(0);
            }
            output_tail.push(line.clone());

            if let Some(path) = parse_output_path(&line) {
                if path.0 == 3 {
                    let resolved = if path.1.is_absolute() {
                        path.1.clone()
                    } else {
                        download_folder.join(&path.1)
                    };
                    if seen_completed.insert(resolved.clone()) {
                        completed_paths.push(resolved);
                    }
                }
                if output_path
                    .as_ref()
                    .is_none_or(|(priority, _)| path.0 >= *priority)
                {
                    output_path = Some(path);
                }
            }

            if let Some(playlist_progress) = parse_playlist_item(&line) {
                let _ = events.send(DownloadEvent::PlaylistProgress(playlist_progress));
            }
            if let Some(progress) = line.strip_prefix("PROGRESS:").and_then(parse_progress_info) {
                let _ = events.send(DownloadEvent::Progress(progress));
            }
        }

        let status = match worker_child.lock() {
            Ok(mut child) => child.wait().map_err(AppError::WaitForDownloader),
            Err(_) => Err(AppError::ProcessStatePoisoned),
        };
        let stderr_text = match stderr_reader {
            Some(stderr_reader) => match stderr_reader.join() {
                Ok(result) => result,
                Err(_) => Err(AppError::StderrReaderPanicked),
            },
            None => Ok(String::new()),
        };

        let result = match (stdout_error, status, stderr_text) {
            (Some(error), _, _) => Err(error),
            (_, Err(error), _) => Err(error),
            (_, _, Err(error)) => Err(error),
            (None, Ok(status), Ok(stderr_text)) => {
                for line in stderr_text.lines() {
                    if let Some(path) = parse_output_path(line)
                        && output_path
                            .as_ref()
                            .is_none_or(|(priority, _)| path.0 >= *priority)
                    {
                        output_path = Some(path);
                    }
                }

                match status {
                    _ if worker_cancel.load(Ordering::Relaxed) => Err(AppError::Cancelled),
                    status if status.success() => {
                        let valid_completed: Vec<PathBuf> = completed_paths
                            .into_iter()
                            .filter(|path| is_nonempty_file(path))
                            .collect();
                        if let Some(last_path) = valid_completed.last().cloned() {
                            Ok(DownloadSummary {
                                path: last_path,
                                count: valid_completed.len(),
                            })
                        } else {
                            let reported_path = output_path.map(|(_, path)| {
                                if path.is_absolute() {
                                    path
                                } else {
                                    download_folder.join(path)
                                }
                            });
                            let path_result = if let Some(path) =
                                reported_path.filter(|path| is_nonempty_file(path))
                            {
                                Ok(Some(path))
                            } else {
                                find_new_output(&download_folder, &existing_files)
                            };
                            path_result.and_then(|path| {
                                path.map(|path| DownloadSummary { path, count: 1 })
                                    .ok_or_else(|| {
                                        AppError::OutputFileNotFound(download_folder.clone())
                                    })
                            })
                        }
                    }
                    status => {
                        output_tail.extend(stderr_text.lines().map(str::to_owned));
                        if needs_js_runtime_hint(&output_tail) {
                            output_tail.push(
                                "ヒント: YouTube のダウンロードには Node.js または Deno などの JavaScript ランタイムが必要です。"
                                    .to_owned(),
                            );
                        }
                        Err(AppError::DownloadFailed {
                            code: status.code(),
                            output: output_tail.join("\n"),
                        })
                    }
                }
            }
        };

        match &result {
            Ok(_) => tracing::info!("Download completed"),
            Err(error) => tracing::warn!(%error, "Download failed"),
        }
        let _ = events.send(DownloadEvent::Finished(result));
    });

    Ok(RunningDownload {
        child,
        cancel_requested,
    })
}

pub(crate) fn decode_process_output(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    #[cfg(windows)]
    if let Some(decoded) = decode_windows_ansi(bytes) {
        return decoded;
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(windows)]
fn decode_windows_ansi(bytes: &[u8]) -> Option<String> {
    use windows_sys::Win32::Globalization::{CP_ACP, MB_ERR_INVALID_CHARS, MultiByteToWideChar};

    let len = i32::try_from(bytes.len()).ok()?;
    if len == 0 {
        return Some(String::new());
    }
    // SAFETY: `bytes` is valid for `len` bytes and `wide_len` is checked before allocating.
    unsafe {
        let wide_len = MultiByteToWideChar(
            CP_ACP,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            len,
            std::ptr::null_mut(),
            0,
        );
        if wide_len <= 0 {
            return None;
        }
        let mut wide = vec![0u16; wide_len as usize];
        let written = MultiByteToWideChar(
            CP_ACP,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            len,
            wide.as_mut_ptr(),
            wide_len,
        );
        if written <= 0 {
            return None;
        }
        wide.truncate(written as usize);
        String::from_utf16(&wide).ok()
    }
}

fn parse_playlist_item(line: &str) -> Option<PlaylistProgress> {
    let rest = line.trim().strip_prefix("[download] Downloading item ")?;
    let (current_str, total_str) = rest.split_once(" of ")?;
    let current = current_str.trim().parse::<usize>().ok()?;
    let total = total_str.split_whitespace().next()?.parse::<usize>().ok()?;
    if current == 0 || total == 0 {
        return None;
    }
    Some(PlaylistProgress { current, total })
}

fn parse_progress_info(progress: &str) -> Option<ProgressInfo> {
    let mut parts = progress.splitn(4, '|');
    let percent = parts
        .next()?
        .trim()
        .trim_end_matches('%')
        .parse::<f32>()
        .ok()?;
    let field = |value: Option<&str>| {
        let value = value.unwrap_or_default().trim();
        if value == "NA" {
            String::new()
        } else {
            value.to_owned()
        }
    };

    Some(ProgressInfo {
        percent: percent.clamp(0.0, 100.0) as u8,
        speed: field(parts.next()),
        eta: field(parts.next()),
        title: field(parts.next()),
    })
}

fn parse_output_path(line: &str) -> Option<(u8, PathBuf)> {
    if let Some(path) = line.strip_prefix("FILEPATH:") {
        return Some((3, PathBuf::from(path.trim().trim_matches('"'))));
    }

    if let Some(path) = line.strip_prefix("[download] Destination:").map(str::trim) {
        return Some((1, PathBuf::from(path.trim_matches('"'))));
    }

    if let Some((_, rest)) = line.split_once("Merging formats into ")
        && let Some((_, path)) = rest.split_once('"')
        && let Some((path, _)) = path.split_once('"')
    {
        return Some((2, PathBuf::from(path)));
    }

    if let Some(path) = line
        .strip_prefix("[download]")
        .and_then(|line| line.trim().strip_suffix(" has already been downloaded"))
    {
        return Some((2, PathBuf::from(path.trim().trim_matches('"'))));
    }
    None
}

fn snapshot_files(folder: &Path) -> Result<HashSet<PathBuf>, AppError> {
    fs::read_dir(folder)
        .map_err(AppError::ReadDirectory)?
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(AppError::ReadDirectoryEntry)
        })
        .collect()
}

fn is_nonempty_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
}

fn find_new_output(
    folder: &Path,
    existing_files: &HashSet<PathBuf>,
) -> Result<Option<PathBuf>, AppError> {
    let mut candidates = Vec::new();
    for entry in fs::read_dir(folder).map_err(AppError::ReadOutputDirectory)? {
        let entry = entry.map_err(AppError::ReadOutputEntry)?;
        let path = entry.path();
        if existing_files.contains(&path) || !is_nonempty_file(&path) || !is_media_file(&path) {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .map_err(AppError::ReadOutputMetadata)?;
        candidates.push((modified, path));
    }
    candidates.sort_by_key(|(modified, _)| *modified);
    Ok(candidates.pop().map(|(_, path)| path))
}

fn is_media_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "mp3" | "m4a" | "wav"
            )
        })
}

pub fn parse_time(value: &str) -> Result<f64, AppError> {
    let parts: Vec<_> = value.trim().split(':').collect();
    if parts.is_empty() || parts.len() > 3 || parts.iter().any(|part| part.is_empty()) {
        return Err(AppError::InvalidTimeFormat(value.to_owned()));
    }

    let mut seconds = 0.0;
    for (index, part) in parts.iter().enumerate() {
        let number = part
            .parse::<f64>()
            .map_err(|_| AppError::InvalidTimeFormat(value.to_owned()))?;
        if !number.is_finite()
            || number < 0.0
            || (index + 1 < parts.len() && number.fract() != 0.0)
            || (index > 0 && number >= 60.0)
        {
            return Err(AppError::InvalidTimeValue(value.to_owned()));
        }
        seconds = seconds * 60.0 + number;
        if !seconds.is_finite() {
            return Err(AppError::TimeOverflow(value.to_owned()));
        }
    }
    Ok(seconds)
}

pub fn has_http_scheme(url: &str) -> bool {
    let scheme = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    scheme.starts_with("https://") || scheme.starts_with("http://")
}

fn normalize_language_code(code: &str) -> Option<&str> {
    let code = match code.trim().to_ascii_lowercase().as_str() {
        "auto" => return None,
        "japanese" => "ja",
        "english" => "en",
        "korean" => "ko",
        "chinese" => "zh",
        "french" => "fr",
        "spanish" => "es",
        "german" => "de",
        _ => code.trim(),
    };
    let mut parts = code.split('-');
    let primary = parts.next()?;
    (2..=3)
        .contains(&primary.len())
        .then_some(())
        .filter(|_| primary.bytes().all(|byte| byte.is_ascii_alphabetic()))?;
    if parts.all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric())) {
        Some(code)
    } else {
        None
    }
}

fn parse_subtitle_languages(output: &str) -> Vec<SubtitleLanguageOption> {
    let mut languages: Vec<SubtitleLanguageOption> = Vec::new();
    let mut automatic_section = None;
    for line in output.lines() {
        let lower = line.trim().to_ascii_lowercase();
        if lower.contains("available automatic captions") {
            automatic_section = Some(true);
            continue;
        }
        if lower.contains("available subtitles") {
            automatic_section = Some(false);
            continue;
        }
        let Some(is_automatic) = automatic_section else {
            continue;
        };
        let Some(code) = line.split_whitespace().next() else {
            continue;
        };
        if normalize_language_code(code).is_none() {
            continue;
        }
        let code = code.to_owned();
        let primary_code = code.split('-').next().unwrap_or(&code);
        if let Some(language) = languages.iter_mut().find(|language| language.code == code) {
            language.has_automatic |= is_automatic;
            language.has_manual |= !is_automatic;
        } else {
            languages.push(SubtitleLanguageOption {
                label: language_name_ja(primary_code),
                code,
                has_manual: !is_automatic,
                has_automatic: is_automatic,
            });
        }
    }
    languages.sort_by(|left, right| left.label.cmp(&right.label));
    languages
}

fn parse_audio_languages(output: &str) -> Vec<AudioLanguageOption> {
    let mut languages: Vec<AudioLanguageOption> = Vec::new();
    for line in output.lines() {
        let lower = line.to_ascii_lowercase();
        let is_audio_format = lower.contains("audio only")
            || [
                "mp4a", "opus", "vorbis", "aac", "flac", "alac", "ac-3", "eac3", "pcm_",
            ]
            .iter()
            .any(|codec| lower.contains(codec));
        if !is_audio_format {
            continue;
        }

        let mut remaining = line;
        while let Some((_, after_open)) = remaining.split_once('[') {
            let Some((tag, after_close)) = after_open.split_once(']') else {
                break;
            };
            remaining = after_close;
            let primary = tag.split('-').next().unwrap_or_default();
            if !(2..=3).contains(&primary.len())
                || !primary.bytes().all(|byte| byte.is_ascii_alphabetic())
            {
                continue;
            }
            let code = primary.to_ascii_lowercase();
            if languages.iter().any(|language| language.code == code) {
                continue;
            }
            languages.push(AudioLanguageOption {
                label: language_name_ja(&code),
                code,
            });
        }
    }
    languages.sort_by(|left, right| left.label.cmp(&right.label));
    languages
}

fn language_name_ja(code: &str) -> String {
    let name = match code {
        "ak" => "アカン語",
        "af" => "アフリカーンス語",
        "am" => "アムハラ語",
        "ar" => "アラビア語",
        "az" => "アゼルバイジャン語",
        "be" => "ベラルーシ語",
        "bg" => "ブルガリア語",
        "bn" => "ベンガル語",
        "ca" => "カタルーニャ語",
        "cs" => "チェコ語",
        "da" => "デンマーク語",
        "de" => "ドイツ語",
        "el" => "ギリシャ語",
        "en" => "英語",
        "es" => "スペイン語",
        "et" => "エストニア語",
        "fa" => "ペルシア語",
        "fi" => "フィンランド語",
        "fr" => "フランス語",
        "gu" => "グジャラート語",
        "ha" => "ハウサ語",
        "he" => "ヘブライ語",
        "hi" => "ヒンディー語",
        "hr" => "クロアチア語",
        "hu" => "ハンガリー語",
        "id" => "インドネシア語",
        "ig" => "イボ語",
        "is" => "アイスランド語",
        "it" => "イタリア語",
        "ja" => "日本語",
        "jv" => "ジャワ語",
        "ka" => "ジョージア語",
        "kk" => "カザフ語",
        "km" => "クメール語",
        "kn" => "カンナダ語",
        "ko" => "韓国語",
        "lo" => "ラオ語",
        "lt" => "リトアニア語",
        "lv" => "ラトビア語",
        "mi" => "マオリ語",
        "mk" => "マケドニア語",
        "ml" => "マラヤーラム語",
        "mn" => "モンゴル語",
        "mr" => "マラーティー語",
        "ms" => "マレー語",
        "my" => "ビルマ語",
        "ne" => "ネパール語",
        "nl" => "オランダ語",
        "no" | "nb" | "nn" => "ノルウェー語",
        "pa" => "パンジャーブ語",
        "pl" => "ポーランド語",
        "ps" => "パシュトー語",
        "pt" => "ポルトガル語",
        "ro" => "ルーマニア語",
        "ru" => "ロシア語",
        "si" => "シンハラ語",
        "sk" => "スロバキア語",
        "sl" => "スロベニア語",
        "so" => "ソマリ語",
        "sq" => "アルバニア語",
        "sr" => "セルビア語",
        "sv" => "スウェーデン語",
        "sw" => "スワヒリ語",
        "ta" => "タミル語",
        "te" => "テルグ語",
        "th" => "タイ語",
        "tl" => "タガログ語",
        "tr" => "トルコ語",
        "uk" => "ウクライナ語",
        "ur" => "ウルドゥー語",
        "uz" => "ウズベク語",
        "vi" => "ベトナム語",
        "yo" => "ヨルバ語",
        "zh" => "中国語",
        "zu" => "ズールー語",
        _ => return format!("{code}（言語コード）"),
    };
    name.to_owned()
}

fn build_args(ffmpeg: Option<&Path>, request: &DownloadRequest<'_>) -> Vec<String> {
    let js_runtimes = detect_js_runtimes();
    build_args_with_js_runtimes(ffmpeg, &js_runtimes, request)
}

fn build_args_with_js_runtimes(
    ffmpeg: Option<&Path>,
    js_runtimes: &[(String, PathBuf)],
    request: &DownloadRequest<'_>,
) -> Vec<String> {
    let mut args = vec![
        "-P".to_owned(),
        request.folder.to_string_lossy().into_owned(),
        "-o".to_owned(),
        request.filename_template.yt_dlp_template().to_owned(),
        "--newline".to_owned(),
        "--progress".to_owned(),
        "--no-colors".to_owned(),
        "--encoding".to_owned(),
        "utf-8".to_owned(),
        "--no-overwrites".to_owned(),
        "--print".to_owned(),
        "after_move:FILEPATH:%(filepath)s".to_owned(),
        "--progress-template".to_owned(),
        "download:PROGRESS:%(progress._percent_str)s|%(progress._speed_str)s|%(progress.eta)s|%(info.title)s"
            .to_owned(),
    ];

    for (runtime, path) in js_runtimes {
        args.extend([
            "--js-runtimes".to_owned(),
            format!("{runtime}:{}", path.display()),
        ]);
    }

    if let Some(ffmpeg) = ffmpeg {
        args.extend([
            "--ffmpeg-location".to_owned(),
            ffmpeg
                .parent()
                .unwrap_or(ffmpeg)
                .to_string_lossy()
                .into_owned(),
        ]);
    }

    if request.output_format.is_audio() {
        let audio_selector = match normalize_language_code(request.audio_language) {
            Some(language) => format!("ba[language^={language}]/ba/b"),
            None => "ba/b".to_owned(),
        };
        args.extend([
            "-f".to_owned(),
            audio_selector,
            "-x".to_owned(),
            "--audio-format".to_owned(),
            request.output_format.as_str().to_owned(),
        ]);
        if request.output_format.supports_audio_quality() {
            args.extend([
                "--audio-quality".to_owned(),
                request.audio_quality.yt_dlp_value().to_owned(),
            ]);
        }
    } else {
        let mut video_selector = "bv*".to_owned();
        if request.quality != "Best"
            && let Some(height) = request
                .quality
                .strip_suffix('p')
                .filter(|height| height.parse::<u32>().is_ok())
        {
            video_selector.push_str(&format!("[height<={height}]"));
        }
        if request.fps != "Any" && request.fps.parse::<u32>().is_ok() {
            video_selector.push_str(&format!("[fps<={}]", request.fps));
        }
        let format_selector = match normalize_language_code(request.audio_language) {
            Some(language) => {
                let language_video_selector = video_selector.replacen("bv*", "bv", 1);
                format!(
                    "{language_video_selector}+ba[language^={language}][acodec*=mp4a]/{language_video_selector}+ba[language^={language}][ext=m4a]/{language_video_selector}+ba[language^={language}]/{video_selector}+ba[acodec*=mp4a]/{video_selector}+ba[ext=m4a]/{video_selector}+ba/b[ext=mp4]/b"
                )
            }
            None => format!(
                "{video_selector}+ba[acodec*=mp4a]/{video_selector}+ba[ext=m4a]/{video_selector}+ba/b[ext=mp4]/b"
            ),
        };
        args.extend([
            "-f".to_owned(),
            format_selector,
            "--format-sort".to_owned(),
            "res,fps,vcodec:avc".to_owned(),
            "--merge-output-format".to_owned(),
            request.output_format.as_str().to_owned(),
        ]);
    }

    if request.write_subtitles
        && let Some(language) = normalize_language_code(request.subtitle_language)
    {
        args.extend([
            "--write-subs".to_owned(),
            "--write-auto-subs".to_owned(),
            "--sub-langs".to_owned(),
            language.to_owned(),
            "--sub-format".to_owned(),
            "best".to_owned(),
            "--convert-subs".to_owned(),
            "srt".to_owned(),
        ]);
    }

    if let Some((start, end)) = request.trim {
        args.extend([
            "--download-sections".to_owned(),
            format!("*{start}-{end}"),
            "--force-keyframes-at-cuts".to_owned(),
        ]);
    }

    match request.playlist {
        PlaylistSelection::None => {}
        PlaylistSelection::All => args.push("--yes-playlist".to_owned()),
        PlaylistSelection::Items(items) => {
            args.extend([
                "--yes-playlist".to_owned(),
                "--playlist-items".to_owned(),
                items.to_owned(),
            ]);
        }
    }

    args.push(request.url.to_owned());
    args
}

fn needs_js_runtime_hint(lines: &[String]) -> bool {
    let missing_runtime = lines
        .iter()
        .any(|line| line.contains("No supported JavaScript runtime could be found"));
    let forbidden = lines.iter().any(|line| line.contains("HTTP Error 403"));
    missing_runtime && forbidden
}

fn detect_js_runtimes() -> Vec<(String, PathBuf)> {
    let mut search_dirs = Vec::new();
    if let Some(bin_dir) = user_bin_dir() {
        search_dirs.push(bin_dir);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        search_dirs.push(dir.join("bin"));
        search_dirs.push(dir.to_path_buf());
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        search_dirs.extend(std::env::split_paths(&path_var));
    }
    #[cfg(windows)]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
            search_dirs.push(profile.join(".deno").join("bin"));
            search_dirs.push(profile.join(".bun").join("bin"));
        }
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            search_dirs.push(
                local_app_data
                    .join("Microsoft")
                    .join("WinGet")
                    .join("Links"),
            );
            search_dirs.push(local_app_data.join("Programs").join("nodejs"));
        }
        if let Some(program_files) = std::env::var_os("ProgramFiles").map(PathBuf::from) {
            search_dirs.push(program_files.join("nodejs"));
        }
        if let Some(program_files_x86) = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from) {
            search_dirs.push(program_files_x86.join("nodejs"));
        }
    }

    let candidates = [
        ("deno", "deno"),
        ("node", "node"),
        ("bun", "bun"),
        ("quickjs", "qjs"),
    ];
    let mut found = Vec::new();
    for (runtime, binary) in candidates {
        let filename = if cfg!(windows) {
            format!("{binary}.exe")
        } else {
            binary.to_owned()
        };
        if let Some(path) = search_dirs
            .iter()
            .map(|dir| dir.join(&filename))
            .find(|candidate| candidate.is_file())
        {
            found.push((runtime.to_owned(), path));
        }
    }
    found
}

pub(crate) fn user_bin_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join("SagamiDLP").join("bin"))
}

pub(crate) fn find_binary(name: &str) -> Option<PathBuf> {
    let executable = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let mut candidates = Vec::new();

    if let Some(directory) = user_bin_dir() {
        candidates.push(directory.join(&executable));
    }

    if let Ok(current_exe) = env::current_exe()
        && let Some(directory) = current_exe.parent()
    {
        candidates.push(directory.join(&executable));
        candidates.push(directory.join("bin").join(&executable));
        candidates.push(directory.join("lib").join(&executable));
    }

    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("bin")
            .join(&executable),
    );
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("lib")
            .join(&executable),
    );

    if let Some(paths) = env::var_os("PATH") {
        candidates.extend(env::split_paths(&paths).map(|path| path.join(&executable)));
    }

    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(test)]
mod tests {
    use super::{
        AudioLanguageOption, AudioQuality, DownloadRequest, FilenameTemplate, OutputFormat,
        PlaylistProgress, PlaylistSelection, SubtitleLanguageOption, build_args,
        build_args_with_js_runtimes, decode_process_output, find_new_output, has_http_scheme,
        is_media_file, needs_js_runtime_hint, parse_audio_languages, parse_output_path,
        parse_playlist_item, parse_progress_info, parse_subtitle_languages, parse_time,
    };
    use std::{
        collections::HashSet,
        fs,
        path::Path,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn parses_time_ranges_in_seconds() {
        assert_eq!(parse_time("1:02").unwrap(), 62.0);
        assert_eq!(parse_time("1:02:03.5").unwrap(), 3723.5);
        assert_eq!(parse_time("15").unwrap(), 15.0);
    }

    #[test]
    fn rejects_invalid_time_parts() {
        assert!(parse_time("1:60").is_err());
        assert!(parse_time("1::2").is_err());
        assert!(parse_time("-1").is_err());
        assert!(parse_time("1:2:3:4").is_err());
    }

    #[test]
    fn recognizes_supported_http_url_schemes() {
        assert!(has_http_scheme("https://www.youtube.com/watch?v=example"));
        assert!(has_http_scheme("HTTP://example.com/video"));
        assert!(!has_http_scheme("ftp://example.com/video"));
        assert!(!has_http_scheme("www.youtube.com/watch?v=example"));
    }

    #[test]
    fn parses_playlist_item_progress_lines() {
        assert_eq!(
            parse_playlist_item("[download] Downloading item 3 of 19"),
            Some(PlaylistProgress {
                current: 3,
                total: 19,
            })
        );
        assert_eq!(
            parse_playlist_item("  [download] Downloading item 1 of 5  "),
            Some(PlaylistProgress {
                current: 1,
                total: 5,
            })
        );
        assert_eq!(
            parse_playlist_item("[download] Downloading item 0 of 5"),
            None
        );
        assert_eq!(parse_playlist_item("[download] 42.8% of 10.0MiB"), None);
    }

    #[test]
    fn includes_detected_js_runtimes_in_ytdlp_arguments() {
        let runtimes = vec![(
            "node".to_owned(),
            Path::new("C:\\Program Files\\nodejs\\node.exe").to_path_buf(),
        )];
        let args = build_args_with_js_runtimes(
            None,
            &runtimes,
            &DownloadRequest {
                url: "https://youtu.be/example",
                folder: Path::new("C:\\Videos"),
                quality: "1080p",
                fps: "Any",
                output_format: OutputFormat::Mp4,
                audio_quality: AudioQuality::default(),
                audio_language: "",
                write_subtitles: false,
                subtitle_language: "",
                filename_template: FilenameTemplate::default(),
                trim: None,
                playlist: PlaylistSelection::None,
            },
        );
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--js-runtimes", "node:C:\\Program Files\\nodejs\\node.exe"])
        );
    }

    #[test]
    fn detects_missing_js_runtime_403_pattern() {
        assert!(needs_js_runtime_hint(&[
            "WARNING: [youtube] No supported JavaScript runtime could be found.".to_owned(),
            "ERROR: unable to download video data: HTTP Error 403: Forbidden".to_owned(),
        ]));
        assert!(!needs_js_runtime_hint(&[
            "ERROR: unable to download video data: HTTP Error 403: Forbidden".to_owned(),
        ]));
    }

    #[test]
    fn decodes_invalid_process_output_without_failing() {
        let decoded = decode_process_output(b"title \xff");
        assert!(decoded.starts_with("title "));
        assert_eq!(decoded.chars().count(), "title ".chars().count() + 1);
        assert_eq!(decode_process_output("動画".as_bytes()), "動画");
    }

    #[test]
    fn parses_progress_fields_for_the_ui() {
        let progress = parse_progress_info(" 42.8%|1.2MiB/s|00:12|Example video")
            .expect("valid progress should parse");

        assert_eq!(progress.percent, 42);
        assert_eq!(progress.speed, "1.2MiB/s");
        assert_eq!(progress.eta, "00:12");
        assert_eq!(progress.title, "Example video");
    }

    #[test]
    fn builds_video_quality_and_trim_arguments() {
        let args = build_args(
            Some(Path::new("C:\\tools\\ffmpeg.exe")),
            &DownloadRequest {
                url: "https://youtu.be/example",
                folder: Path::new("C:\\Videos"),
                quality: "1080p",
                fps: "60",
                output_format: OutputFormat::Mp4,
                audio_quality: AudioQuality::default(),
                audio_language: "",
                write_subtitles: false,
                subtitle_language: "",
                filename_template: FilenameTemplate::DateTitle,
                trim: Some(("0:10", "0:30")),
                playlist: PlaylistSelection::None,
            },
        );

        assert!(
            args.windows(2)
                .any(|pair| pair == ["--ffmpeg-location", "C:\\tools"])
        );
        assert!(
            args.iter()
                .any(|arg| arg.contains("[height<=1080][fps<=60]"))
        );
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--download-sections", "*0:10-0:30"])
        );
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--merge-output-format", "mp4"])
        );
        assert!(args.iter().any(|arg| arg == "--progress"));
        assert!(
            args.windows(2)
                .any(|pair| { pair == ["-o", FilenameTemplate::DateTitle.yt_dlp_template()] })
        );
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://youtu.be/example")
        );
    }

    #[test]
    fn builds_audio_extraction_arguments_without_merge_format() {
        for (format, label) in [
            (OutputFormat::Mp3, "mp3"),
            (OutputFormat::M4a, "m4a"),
            (OutputFormat::Wav, "wav"),
        ] {
            let args = build_args(
                Some(Path::new("C:\\tools\\ffmpeg.exe")),
                &DownloadRequest {
                    url: "https://youtu.be/example",
                    folder: Path::new("C:\\Videos"),
                    quality: "1080p",
                    fps: "60",
                    output_format: format,
                    audio_quality: AudioQuality::Kbps256,
                    audio_language: "",
                    write_subtitles: false,
                    subtitle_language: "",
                    filename_template: FilenameTemplate::default(),
                    trim: None,
                    playlist: PlaylistSelection::None,
                },
            );

            assert!(args.iter().any(|arg| arg == "-x"));
            assert!(
                args.windows(2)
                    .any(|pair| pair == ["--audio-format", label])
            );
            assert!(
                !args
                    .windows(2)
                    .any(|pair| pair[0] == "--merge-output-format")
            );
            assert_eq!(
                args.windows(2)
                    .any(|pair| pair == ["--audio-quality", "256K"]),
                format.supports_audio_quality()
            );
        }
    }

    #[test]
    fn parses_audio_languages_from_format_list() {
        let output = "\
ID EXT RESOLUTION FPS CH | FILESIZE TBR PROTO | VCODEC VBR ACODEC ABR ASR MORE INFO\n\
140 m4a audio only | 120MiB 129k https | audio only mp4a.40.2 129k 44k [en-US] medium\n\
251 webm audio only | 100MiB 110k https | audio only opus 110k 48k [ak] medium\
251-drc webm audio only | 110MiB 120k https | audio only opus 120k 48k [ak] medium, DRC\n\
137 mp4 1080p | 1GiB https | avc1.640028 video only [fr]\n";
        let languages = parse_audio_languages(output);

        assert_eq!(
            languages,
            vec![
                AudioLanguageOption {
                    code: "ak".to_owned(),
                    label: "アカン語".to_owned(),
                },
                AudioLanguageOption {
                    code: "en".to_owned(),
                    label: "英語".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn builds_subtitle_download_arguments_for_selected_language() {
        let args = build_args(
            Some(Path::new("C:\\tools\\ffmpeg.exe")),
            &DownloadRequest {
                url: "https://youtu.be/example",
                folder: Path::new("C:\\Videos"),
                quality: "1080p",
                fps: "Any",
                output_format: OutputFormat::Mp4,
                audio_quality: AudioQuality::default(),
                audio_language: "",
                write_subtitles: true,
                subtitle_language: "ak",
                filename_template: FilenameTemplate::default(),
                trim: None,
                playlist: PlaylistSelection::None,
            },
        );

        assert!(args.iter().any(|arg| arg == "--write-subs"));
        assert!(args.iter().any(|arg| arg == "--write-auto-subs"));
        assert!(args.windows(2).any(|pair| pair == ["--sub-langs", "ak"]));
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--convert-subs", "srt"])
        );
    }

    #[test]
    fn parses_manual_and_automatic_subtitle_languages() {
        let output = "\
Available subtitles for video:\n\
Language Name Formats\n\
en English vtt, ttml\n\
ak Akan vtt\n\
Available automatic captions for video:\n\
Language Name Formats\n\
ak Akan vtt\n\
fr French vtt\n";
        assert_eq!(
            parse_subtitle_languages(output),
            vec![
                SubtitleLanguageOption {
                    code: "ak".to_owned(),
                    label: "アカン語".to_owned(),
                    has_manual: true,
                    has_automatic: true,
                },
                SubtitleLanguageOption {
                    code: "fr".to_owned(),
                    label: "フランス語".to_owned(),
                    has_manual: false,
                    has_automatic: true,
                },
                SubtitleLanguageOption {
                    code: "en".to_owned(),
                    label: "英語".to_owned(),
                    has_manual: true,
                    has_automatic: false,
                },
            ]
        );
    }

    #[test]
    fn prefers_requested_audio_language_and_keeps_a_fallback() {
        for output_format in [OutputFormat::Mp4, OutputFormat::Mp3] {
            let args = build_args(
                Some(Path::new("C:\\tools\\ffmpeg.exe")),
                &DownloadRequest {
                    url: "https://youtu.be/example",
                    folder: Path::new("C:\\Videos"),
                    quality: "1080p",
                    fps: "Any",
                    output_format,
                    audio_quality: AudioQuality::default(),
                    audio_language: "ak",
                    write_subtitles: false,
                    subtitle_language: "",
                    filename_template: FilenameTemplate::default(),
                    trim: None,
                    playlist: PlaylistSelection::None,
                },
            );
            let selector = args
                .windows(2)
                .find(|pair| pair[0] == "-f")
                .map(|pair| pair[1].as_str())
                .expect("format selector should be present");

            assert!(selector.contains("ba[language^=ak]"));
            if output_format.is_audio() {
                assert!(selector.ends_with("/ba/b"));
            } else {
                assert!(selector.contains("+ba[acodec*=mp4a]"));
            }
        }
    }

    #[test]
    fn recognizes_audio_files_as_download_outputs() {
        assert!(is_media_file(Path::new("clip.mp3")));
        assert!(is_media_file(Path::new("clip.m4a")));
        assert!(is_media_file(Path::new("clip.wav")));
    }

    #[test]
    fn reads_output_paths_from_ytdlp_log_variants() {
        assert_eq!(
            parse_output_path("FILEPATH:C:\\Videos\\clip.mp4"),
            Some((3, Path::new("C:\\Videos\\clip.mp4").to_path_buf()))
        );
        assert_eq!(
            parse_output_path("[ffmpeg] Merging formats into \"C:\\Videos\\clip.mp4\""),
            Some((2, Path::new("C:\\Videos\\clip.mp4").to_path_buf()))
        );
        assert_eq!(
            parse_output_path("[download] Destination: C:\\Videos\\clip.mp4"),
            Some((1, Path::new("C:\\Videos\\clip.mp4").to_path_buf()))
        );
    }

    #[test]
    fn finds_new_video_when_ytdlp_does_not_report_a_path() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder = std::env::temp_dir().join(format!("sagami-dlp-test-{unique}"));
        fs::create_dir(&folder).unwrap();
        let output = folder.join("clip.mp4");
        fs::write(&output, b"video").unwrap();

        assert_eq!(
            find_new_output(&folder, &HashSet::new()).unwrap(),
            Some(output.clone())
        );

        fs::remove_dir_all(folder).unwrap();
    }
}
