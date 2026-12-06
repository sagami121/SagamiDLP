use crate::error::AppError;
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::Sender,
    thread,
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/sagami121/SagamiDLP/releases/latest";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub msi_name: String,
    pub msi_url: String,
    pub sha_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppUpdateStatus {
    UpToDate { current_version: String },
    Available(ReleaseInfo),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    prerelease: Option<String>,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.prerelease, &other.prerelease) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(left), Some(right)) => compare_prerelease(left, right),
            })
    }
}

fn compare_prerelease(left: &str, right: &str) -> Ordering {
    let mut left_parts = left.split('.');
    let mut right_parts = right.split('.');
    loop {
        match (left_parts.next(), right_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(l), Some(r)) => {
                let ord = match (l.parse::<u64>(), r.parse::<u64>()) {
                    (Ok(ln), Ok(rn)) => ln.cmp(&rn),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => l.cmp(r),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn check_for_update(events: Sender<Result<AppUpdateStatus, AppError>>) {
    thread::spawn(move || {
        cleanup_update_dir();
        let result = run_update_check();
        match &result {
            Ok(AppUpdateStatus::UpToDate { current_version }) => {
                tracing::info!(version = %current_version, "SagamiDLP is up to date");
            }
            Ok(AppUpdateStatus::Available(release)) => {
                tracing::info!(tag = %release.tag, "New SagamiDLP release available");
            }
            Err(error) => tracing::warn!(%error, "SagamiDLP update check failed"),
        }
        let _ = events.send(result);
    });
}

pub fn download_and_prepare_installer(
    release: ReleaseInfo,
    events: Sender<Result<PathBuf, AppError>>,
) {
    thread::spawn(move || {
        let result = run_installer_download(&release);
        match &result {
            Ok(path) => tracing::info!(path = %path.display(), "Installer ready"),
            Err(error) => tracing::warn!(%error, "Installer download failed"),
        }
        let _ = events.send(result);
    });
}

pub fn launch_installer(msi_path: &Path) -> Result<(), AppError> {
    tracing::info!(path = %msi_path.display(), "Launching MSI installer");

    if let Ok(app_path) = env::current_exe()
        && let Some(app_dir) = app_path.parent()
    {
        let installed_helper = app_dir.join("sagami-update-helper.exe");
        if installed_helper.is_file() {
            return launch_installer_with_helper(msi_path, &app_path, &installed_helper);
        }
    }

    tracing::warn!("Update helper not found; starting MSI directly without restart support");
    let mut command = Command::new("msiexec.exe");
    command
        .args(["/i"])
        .arg(msi_path)
        .arg("/passive")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    command.spawn().map_err(AppError::SpawnInstaller)?;
    Ok(())
}

fn launch_installer_with_helper(
    msi_path: &Path,
    app_path: &Path,
    installed_helper: &Path,
) -> Result<(), AppError> {
    let staging_dir = env::temp_dir().join("SagamiDLP-update");
    fs::create_dir_all(&staging_dir).map_err(|source| AppError::PrepareUpdateHelper {
        path: staging_dir.clone(),
        source,
    })?;
    let staged_helper =
        staging_dir.join(format!("sagami-update-helper-{}.exe", std::process::id()));
    fs::copy(installed_helper, &staged_helper).map_err(|source| AppError::PrepareUpdateHelper {
        path: staged_helper.clone(),
        source,
    })?;

    let mut command = Command::new(&staged_helper);
    command
        .arg("--install-and-restart")
        .arg(msi_path)
        .arg(app_path)
        .arg(std::process::id().to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    if let Err(source) = command.spawn() {
        let _ = fs::remove_file(&staged_helper);
        return Err(AppError::SpawnInstaller(source));
    }
    Ok(())
}

fn cleanup_update_dir() {
    let dir = env::temp_dir().join("SagamiDLP-update");
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let _ = fs::remove_file(path);
        }
    }
}

fn run_update_check() -> Result<AppUpdateStatus, AppError> {
    let response = curl_get(LATEST_RELEASE_API, 15).map_err(AppError::AppUpdateCheckFailed)?;
    let release = parse_release_json(&response)?;
    if is_newer_version(CURRENT_VERSION, &release.version)? {
        Ok(AppUpdateStatus::Available(release))
    } else {
        Ok(AppUpdateStatus::UpToDate {
            current_version: CURRENT_VERSION.to_owned(),
        })
    }
}

fn run_installer_download(release: &ReleaseInfo) -> Result<PathBuf, AppError> {
    if !release.msi_url.starts_with("https://github.com/")
        || release.msi_name.chars().any(|ch| matches!(ch, '/' | '\\'))
        || !release.msi_name.to_ascii_lowercase().ends_with(".msi")
    {
        return Err(AppError::AppUpdateDownloadFailed(
            "リリースのインストーラー情報が不正です".to_owned(),
        ));
    }
    if release
        .sha_url
        .as_deref()
        .is_some_and(|url| !url.starts_with("https://github.com/"))
    {
        return Err(AppError::AppUpdateDownloadFailed(
            "SHA-256 ファイルの URL が不正です".to_owned(),
        ));
    }

    let dir = env::temp_dir().join("SagamiDLP-update");
    fs::create_dir_all(&dir)
        .map_err(|error| AppError::AppUpdateDownloadFailed(error.to_string()))?;
    let path = dir.join(&release.msi_name);
    if let Err(error) = download_to_file(&release.msi_url, &path, 120) {
        let _ = fs::remove_file(&path);
        return Err(AppError::AppUpdateDownloadFailed(error));
    }
    if !path.is_file() || fs::metadata(&path).is_ok_and(|metadata| metadata.len() == 0) {
        let _ = fs::remove_file(&path);
        return Err(AppError::AppUpdateDownloadFailed(
            "ダウンロードしたインストーラーが空です".to_owned(),
        ));
    }

    if let Some(sha_url) = &release.sha_url {
        let verification = curl_get(sha_url, 30).and_then(|checksum| {
            fs::read(&path)
                .map_err(|error| error.to_string())
                .and_then(|installer| verify_sha256(&installer, &checksum))
        });
        if let Err(error) = verification {
            let _ = fs::remove_file(&path);
            return Err(AppError::AppUpdateDownloadFailed(error));
        }
    }
    Ok(path)
}

fn curl_get(url: &str, timeout_secs: u64) -> Result<Vec<u8>, String> {
    let mut command = curl_command();
    let output = command
        .args([
            "--disable",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--silent",
            "--show-error",
            "--max-time",
            &timeout_secs.to_string(),
            "--user-agent",
            &format!("SagamiDLP/{CURRENT_VERSION}"),
            url,
        ])
        .output()
        .map_err(|error| format!("curl.exe を起動できません: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(output.stdout)
}

fn download_to_file(url: &str, path: &Path, timeout_secs: u64) -> Result<(), String> {
    let timeout = timeout_secs.to_string();
    let output = curl_command()
        .args([
            "--disable",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--silent",
            "--show-error",
            "--max-time",
            &timeout,
            "--user-agent",
            &format!("SagamiDLP/{CURRENT_VERSION}"),
            "--output",
        ])
        .arg(path)
        .arg(url)
        .output()
        .map_err(|error| format!("curl.exe を起動できません: {error}"))?;
    if !output.status.success() {
        let _ = fs::remove_file(path);
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            format!(
                "curl.exe が終了コード {:?} で失敗しました",
                output.status.code()
            )
        } else {
            detail
        });
    }
    Ok(())
}

fn verify_sha256(installer: &[u8], checksum_file: &[u8]) -> Result<(), String> {
    let checksum = std::str::from_utf8(checksum_file).map_err(|error| error.to_string())?;
    let expected = checksum
        .split_whitespace()
        .next()
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| "SHA-256 の形式が不正です".to_owned())?;
    let actual = Sha256::digest(installer)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join("");
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err("SHA-256 の検証に失敗しました".to_owned())
    }
}

fn curl_command() -> Command {
    let mut command = Command::new("curl.exe");
    command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    command
}

fn parse_release_json(contents: &[u8]) -> Result<ReleaseInfo, AppError> {
    let value: serde_json::Value = serde_json::from_slice(contents).map_err(|error| {
        AppError::AppUpdateCheckFailed(format!("GitHub の応答を解析できません: {error}"))
    })?;
    let tag = value
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::AppUpdateCheckFailed("リリースタグを取得できません".to_owned()))?;
    let assets = value
        .get("assets")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            AppError::AppUpdateCheckFailed("リリースファイルを取得できません".to_owned())
        })?;
    let asset_url = |asset: &serde_json::Value| {
        asset
            .get("browser_download_url")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let msi = assets
        .iter()
        .find(|asset| {
            asset
                .get("name")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|name| name.to_ascii_lowercase().ends_with(".msi"))
        })
        .ok_or_else(|| {
            AppError::AppUpdateCheckFailed("MSI インストーラーがありません".to_owned())
        })?;
    let msi_name = msi
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let msi_url = asset_url(msi).ok_or_else(|| {
        AppError::AppUpdateCheckFailed("MSI ダウンロード URL を取得できません".to_owned())
    })?;
    let sha_name = format!("{msi_name}.sha256");
    let sha_url = assets
        .iter()
        .find(|asset| {
            asset.get("name").and_then(serde_json::Value::as_str) == Some(sha_name.as_str())
        })
        .and_then(asset_url);

    Ok(ReleaseInfo {
        tag: tag.to_owned(),
        version: tag.strip_prefix('v').unwrap_or(tag).to_owned(),
        msi_name,
        msi_url,
        sha_url,
    })
}

fn parse_semver(raw: &str) -> Result<SemVer, AppError> {
    let trimmed = raw.trim();
    let trimmed = trimmed.strip_prefix('v').unwrap_or(trimmed);
    let without_build = trimmed.split('+').next().unwrap_or(trimmed);
    let (core, prerelease) = match without_build.split_once('-') {
        Some((core, pre)) => (core, Some(pre.to_owned())),
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let parse_part = |part: Option<&str>| -> Result<u64, AppError> {
        part.and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| {
                AppError::AppUpdateCheckFailed(format!("不正なバージョン表記です: {raw}"))
            })
    };
    let major = parse_part(parts.next())?;
    let minor = parse_part(parts.next())?;
    let patch = parse_part(parts.next())?;
    if parts.next().is_some() {
        return Err(AppError::AppUpdateCheckFailed(format!(
            "不正なバージョン表記です: {raw}"
        )));
    }
    Ok(SemVer {
        major,
        minor,
        patch,
        prerelease,
    })
}

fn is_newer_version(current: &str, latest: &str) -> Result<bool, AppError> {
    let current = parse_semver(current)?;
    let latest = parse_semver(latest)?;
    Ok(latest > current)
}

#[cfg(test)]
mod tests {
    use super::{is_newer_version, parse_release_json, verify_sha256};

    #[test]
    fn compares_release_versions() {
        assert!(is_newer_version("0.1.0", "v0.2.0").unwrap());
        assert!(is_newer_version("0.2.0-rc.1", "v0.2.0").unwrap());
        assert!(is_newer_version("0.2.0-rc.2", "v0.2.0-rc.10").unwrap());
        assert!(!is_newer_version("0.2.0", "v0.2.0").unwrap());
        assert!(!is_newer_version("0.3.0", "v0.2.9").unwrap());
    }

    #[test]
    fn parses_github_release_json() {
        let release = parse_release_json(
            br#"{"tag_name":"v0.2.0","assets":[{"name":"SagamiDLP-0.2.0-Windows-Setup.msi","browser_download_url":"https://github.com/sagami121/SagamiDLP/releases/download/v0.2.0/setup.msi"},{"name":"SagamiDLP-0.2.0-Windows-Setup.msi.sha256","browser_download_url":"https://github.com/sagami121/SagamiDLP/releases/download/v0.2.0/setup.msi.sha256"}]}"#,
        )
        .expect("valid release metadata should parse");

        assert_eq!(release.tag, "v0.2.0");
        assert_eq!(release.version, "0.2.0");
        assert_eq!(release.msi_name, "SagamiDLP-0.2.0-Windows-Setup.msi");
        assert_eq!(
            release.msi_url,
            "https://github.com/sagami121/SagamiDLP/releases/download/v0.2.0/setup.msi"
        );
        assert_eq!(
            release.sha_url.as_deref(),
            Some(
                "https://github.com/sagami121/SagamiDLP/releases/download/v0.2.0/setup.msi.sha256"
            )
        );
    }

    #[test]
    fn verifies_release_sha256_checksum() {
        verify_sha256(
            b"abc",
            b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  setup.msi",
        )
        .expect("valid checksum should pass");
        assert!(
            verify_sha256(
                b"not abc",
                b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            )
            .is_err()
        );
        assert!(verify_sha256(b"abc", b"not-a-hash").is_err());
    }

    #[test]
    fn rejects_release_metadata_without_msi_url() {
        let error = parse_release_json(br#"{"tag_name":"v0.2.0","assets":[{"name":"setup.msi"}]}"#)
            .expect_err("missing MSI URL should fail");
        assert!(error.to_string().contains("MSI ダウンロード URL"));
    }
}
