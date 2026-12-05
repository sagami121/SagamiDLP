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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateResult {
    pub updated: bool,
    pub message: String,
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

#[cfg(test)]
mod tests {
    use super::parse_update_output;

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
