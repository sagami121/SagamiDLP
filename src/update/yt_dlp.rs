use crate::{
    downloader::{decode_process_output, find_binary, user_bin_dir},
    error::AppError,
};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::mpsc::Sender,
    thread,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateResult {
    pub updated: bool,
    pub message: String,
}

pub fn start_update(events: Sender<Result<UpdateResult, AppError>>) -> Result<(), AppError> {
    let yt_dlp = find_binary("yt-dlp").ok_or(AppError::MissingBinary("yt-dlp.exe"))?;
    let yt_dlp = ensure_writable_yt_dlp(&yt_dlp)?;
    tracing::info!(path = %yt_dlp.display(), "Starting yt-dlp update");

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

fn ensure_writable_yt_dlp(current: &Path) -> Result<PathBuf, AppError> {
    if current.parent().is_some_and(is_dir_writable) {
        return Ok(current.to_path_buf());
    }

    let Some(target_dir) = user_bin_dir() else {
        return Ok(current.to_path_buf());
    };
    fs::create_dir_all(&target_dir).map_err(|source| AppError::CreateDirectory {
        path: target_dir.clone(),
        source,
    })?;
    let file_name = current
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new("yt-dlp.exe"));
    let target = target_dir.join(file_name);
    copy_updater_safely(current, &target)?;
    tracing::info!(
        source = %current.display(),
        target = %target.display(),
        "Copied yt-dlp to user-writable directory for update"
    );
    Ok(target)
}

fn copy_updater_safely(source: &Path, target: &Path) -> Result<(), AppError> {
    let temporary = target.with_extension(format!("{}.tmp", process::id()));
    fs::copy(source, &temporary).map_err(|source| AppError::PrepareUpdater {
        path: temporary.clone(),
        source,
    })?;
    let copied_is_valid =
        fs::metadata(&temporary).is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0);
    if !copied_is_valid {
        let _ = fs::remove_file(&temporary);
        return Err(AppError::PrepareUpdater {
            path: temporary,
            source: std::io::Error::other("コピーした実行ファイルが空です"),
        });
    }

    let backup = target.with_extension(format!("{}.bak", process::id()));
    let had_target = target.exists();
    if had_target {
        if backup.exists() {
            fs::remove_file(&backup).map_err(|source| AppError::PrepareUpdater {
                path: backup.clone(),
                source,
            })?;
        }
        fs::rename(target, &backup).map_err(|source| AppError::PrepareUpdater {
            path: target.to_path_buf(),
            source,
        })?;
    }

    if let Err(source) = fs::rename(&temporary, target) {
        if had_target {
            let _ = fs::rename(&backup, target);
        }
        let _ = fs::remove_file(&temporary);
        return Err(AppError::PrepareUpdater {
            path: target.to_path_buf(),
            source,
        });
    }
    if had_target {
        fs::remove_file(&backup).map_err(|source| AppError::PrepareUpdater {
            path: backup,
            source,
        })?;
    }
    Ok(())
}

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".sagami-write-test-{}", process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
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

#[cfg(test)]
mod tests {
    use super::{copy_updater_safely, parse_update_output};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn safely_replaces_an_existing_user_writable_copy() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be valid")
            .as_nanos();
        let folder = std::env::temp_dir().join(format!("sagami-updater-copy-{unique}"));
        fs::create_dir(&folder).expect("temporary test directory should be created");
        let source = folder.join("source.exe");
        let target = folder.join("yt-dlp.exe");
        fs::write(&source, b"new executable").expect("source should be written");
        fs::write(&target, b"old executable").expect("old target should be written");

        copy_updater_safely(&source, &target).expect("copy should succeed");
        assert_eq!(
            fs::read(&target).expect("target should exist"),
            b"new executable"
        );
        assert_eq!(
            fs::read_dir(&folder)
                .expect("directory should be readable")
                .count(),
            2
        );
        fs::remove_dir_all(folder).expect("temporary directory should be removed");
    }

    #[test]
    fn leaves_existing_updater_intact_if_source_copy_fails() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be valid")
            .as_nanos();
        let folder = std::env::temp_dir().join(format!("sagami-updater-failure-{unique}"));
        fs::create_dir(&folder).expect("temporary test directory should be created");
        let source = folder.join("missing.exe");
        let target = folder.join("yt-dlp.exe");
        fs::write(&target, b"old executable").expect("old target should be written");

        assert!(copy_updater_safely(&source, &target).is_err());
        assert_eq!(
            fs::read(&target).expect("old target should remain"),
            b"old executable"
        );
        fs::remove_dir_all(folder).expect("temporary directory should be removed");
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
