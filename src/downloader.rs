use crate::{config::OutputFormat, error::AppError};
use std::{
    collections::HashSet,
    env, fs,
    io::{BufRead, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread,
};

#[derive(Debug)]
pub enum DownloadEvent {
    Progress(ProgressInfo),
    Finished(Result<PathBuf, AppError>),
}

#[derive(Clone, Debug, Default)]
pub struct ProgressInfo {
    pub percent: u8,
    pub speed: String,
    pub eta: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateResult {
    pub updated: bool,
    pub message: String,
}

pub struct RunningDownload {
    pub child: Arc<Mutex<Child>>,
    pub cancel_requested: Arc<AtomicBool>,
}

pub fn binaries_ready() -> bool {
    find_binary("yt-dlp").is_some() && find_binary("ffmpeg").is_some()
}

pub fn start_update(events: Sender<Result<UpdateResult, AppError>>) -> Result<(), AppError> {
    let yt_dlp = find_binary("yt-dlp").ok_or(AppError::MissingBinary("yt-dlp.exe"))?;
    tracing::info!("Starting yt-dlp update");

    let mut command = Command::new(&yt_dlp);
    command
        .arg("-U")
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
                parse_update_output(
                    &stdout,
                    &stderr,
                    output.status.success(),
                    output.status.code(),
                )
            }
            Err(error) => Err(AppError::WaitForUpdater(error)),
        };

        match &result {
            Ok(outcome) => tracing::info!(updated = outcome.updated, "yt-dlp update finished"),
            Err(error) => tracing::warn!(%error, "yt-dlp update failed"),
        }
        let _ = events.send(result);
    });

    Ok(())
}

fn parse_update_output(
    stdout: &str,
    stderr: &str,
    success: bool,
    code: Option<i32>,
) -> Result<UpdateResult, AppError> {
    let combined = [stdout.trim(), stderr.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n");

    if !success {
        return Err(AppError::UpdateFailed {
            code,
            output: combined,
        });
    }

    if let Some(line) = combined.lines().find(|line| line.contains("is up to date")) {
        return Ok(UpdateResult {
            updated: false,
            message: format!("yt-dlp はすでに最新です ({})", line.trim()),
        });
    }

    if let Some(line) = combined
        .lines()
        .rfind(|line| line.contains("Updated yt-dlp"))
    {
        return Ok(UpdateResult {
            updated: true,
            message: format!("yt-dlp を更新しました ({})", line.trim()),
        });
    }

    Ok(UpdateResult {
        updated: true,
        message: "yt-dlp の更新が完了しました".to_owned(),
    })
}

pub fn start(
    url: &str,
    folder: &Path,
    quality: &str,
    fps: &str,
    output_format: OutputFormat,
    trim: Option<(&str, &str)>,
    events: Sender<DownloadEvent>,
) -> Result<RunningDownload, AppError> {
    let yt_dlp = find_binary("yt-dlp").ok_or(AppError::MissingBinary("yt-dlp.exe"))?;
    let ffmpeg = find_binary("ffmpeg").ok_or(AppError::MissingBinary("ffmpeg.exe"))?;

    fs::create_dir_all(folder).map_err(|source| AppError::CreateDirectory {
        path: folder.to_path_buf(),
        source,
    })?;
    if !folder.is_dir() {
        return Err(AppError::NotDirectory(folder.to_path_buf()));
    }
    let existing_files = snapshot_files(folder)?;

    let args = build_args(
        Some(ffmpeg.as_path()),
        url,
        folder,
        quality,
        fps,
        output_format,
        trim,
    );
    tracing::info!(
        quality,
        fps,
        format = output_format.as_str(),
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
    let download_folder = folder.to_path_buf();

    thread::spawn(move || {
        let mut output_path: Option<(u8, PathBuf)> = None;
        let mut output_tail = Vec::new();
        let stderr_reader = stderr.map(|stderr| {
            thread::spawn(move || -> Result<String, AppError> {
                let mut bytes = Vec::new();
                std::io::BufReader::new(stderr)
                    .read_to_end(&mut bytes)
                    .map_err(AppError::ReadStderr)?;
                Ok(decode_process_output(&bytes))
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

            if let Some(path) = parse_output_path(&line)
                && output_path
                    .as_ref()
                    .is_none_or(|(priority, _)| path.0 >= *priority)
            {
                output_path = Some(path);
            }

            if let Some(progress) = line.strip_prefix("download:").and_then(parse_progress_info) {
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
                            path.ok_or_else(|| {
                                AppError::OutputFileNotFound(download_folder.clone())
                            })
                        })
                    }
                    status => {
                        output_tail.extend(stderr_text.lines().map(str::to_owned));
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

fn decode_process_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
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
                "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "mp3" | "m4a"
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

fn build_args(
    ffmpeg: Option<&Path>,
    url: &str,
    folder: &Path,
    quality: &str,
    fps: &str,
    output_format: OutputFormat,
    trim: Option<(&str, &str)>,
) -> Vec<String> {
    let mut args = vec![
        "-P".to_owned(),
        folder.to_string_lossy().into_owned(),
        "-o".to_owned(),
        "%(title)s.%(ext)s".to_owned(),
        "--newline".to_owned(),
        "--no-colors".to_owned(),
        "--no-overwrites".to_owned(),
        "--print".to_owned(),
        "after_move:FILEPATH:%(filepath)s".to_owned(),
        "--progress-template".to_owned(),
        "download:%(progress._percent_str)s|%(progress._speed_str)s|%(progress.eta)s|%(info.title)s"
            .to_owned(),
    ];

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

    if output_format.is_audio() {
        args.extend([
            "-f".to_owned(),
            "ba/b".to_owned(),
            "-x".to_owned(),
            "--audio-format".to_owned(),
            output_format.as_str().to_owned(),
        ]);
        if matches!(output_format, OutputFormat::Mp3) {
            args.extend(["--audio-quality".to_owned(), "320K".to_owned()]);
        }
    } else {
        let mut video_selector = "bv*".to_owned();
        if quality != "Best"
            && let Some(height) = quality
                .strip_suffix('p')
                .filter(|height| height.parse::<u32>().is_ok())
        {
            video_selector.push_str(&format!("[height<={height}]"));
        }
        if fps != "Any" && fps.parse::<u32>().is_ok() {
            video_selector.push_str(&format!("[fps<={fps}]"));
        }
        args.extend([
            "-f".to_owned(),
            format!("{video_selector}+ba[acodec*=mp4a]/{video_selector}+ba[ext=m4a]/{video_selector}+ba/b[ext=mp4]/b"),
            "--format-sort".to_owned(),
            "res,fps,vcodec:avc".to_owned(),
            "--merge-output-format".to_owned(),
            output_format.as_str().to_owned(),
        ]);
    }

    if let Some((start, end)) = trim {
        args.extend([
            "--download-sections".to_owned(),
            format!("*{start}-{end}"),
            "--force-keyframes-at-cuts".to_owned(),
        ]);
    }

    args.push(url.to_owned());
    args
}

fn find_binary(name: &str) -> Option<PathBuf> {
    let executable = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let mut candidates = Vec::new();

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
        OutputFormat, build_args, decode_process_output, find_new_output, has_http_scheme,
        is_media_file, parse_output_path, parse_progress_info, parse_time, parse_update_output,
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
    fn decodes_invalid_process_output_without_failing() {
        assert_eq!(decode_process_output(b"title \xff"), "title \u{fffd}");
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
            "https://youtu.be/example",
            Path::new("C:\\Videos"),
            "1080p",
            "60",
            OutputFormat::Mp4,
            Some(("0:10", "0:30")),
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
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://youtu.be/example")
        );
    }

    #[test]
    fn builds_audio_extraction_arguments_without_merge_format() {
        for (format, label) in [(OutputFormat::Mp3, "mp3"), (OutputFormat::M4a, "m4a")] {
            let args = build_args(
                Some(Path::new("C:\\tools\\ffmpeg.exe")),
                "https://youtu.be/example",
                Path::new("C:\\Videos"),
                "1080p",
                "60",
                format,
                None,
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
                    .any(|pair| pair == ["--audio-quality", "320K"]),
                matches!(format, OutputFormat::Mp3)
            );
        }
    }

    #[test]
    fn recognizes_audio_files_as_download_outputs() {
        assert!(is_media_file(Path::new("clip.mp3")));
        assert!(is_media_file(Path::new("clip.m4a")));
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

    #[test]
    fn parses_up_to_date_yt_dlp_output() {
        let outcome = parse_update_output(
            "yt-dlp is up to date (stable@2025.01.01 from yt-dlp/yt-dlp)\n",
            "",
            true,
            Some(0),
        )
        .expect("up-to-date output should succeed");
        assert!(!outcome.updated);
        assert!(outcome.message.contains("すでに最新です"));
    }

    #[test]
    fn parses_updated_yt_dlp_output() {
        let outcome = parse_update_output(
            "Current version: stable@2025.01.01\nUpdated yt-dlp to stable@2025.02.01\n",
            "",
            true,
            Some(0),
        )
        .expect("updated output should succeed");
        assert!(outcome.updated);
        assert!(outcome.message.contains("更新しました"));
    }

    #[test]
    fn reports_failed_yt_dlp_update_output() {
        let error = parse_update_output("", "ERROR: Permission denied", false, Some(1))
            .expect_err("non-zero exit code should fail");
        let text = error.to_string();
        assert!(text.contains("終了コード Some(1)"));
        assert!(text.contains("Permission denied"));
    }
}
