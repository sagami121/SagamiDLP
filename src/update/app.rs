use crate::{downloader::decode_process_output, error::AppError};
use std::{
    cmp::Ordering,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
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
    let exe_path = env::current_exe().ok();
    let script = r#"
$proc = Start-Process -FilePath 'msiexec.exe' -ArgumentList '/i', $env:SAGAMI_MSI_PATH, '/passive' -PassThru -Wait
if (($proc.ExitCode -eq 0 -or $proc.ExitCode -eq 3010) -and $env:SAGAMI_EXE_PATH -and (Test-Path -LiteralPath $env:SAGAMI_EXE_PATH)) {
    Start-Process -FilePath $env:SAGAMI_EXE_PATH
}
"#;
    let mut command = powershell_command(script);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env("SAGAMI_MSI_PATH", msi_path)
        .env(
            "SAGAMI_EXE_PATH",
            exe_path
                .as_deref()
                .map(|path| path.as_os_str())
                .unwrap_or_default(),
        );
    command.spawn().map_err(AppError::SpawnInstaller)?;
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
    let script = r#"
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$headers = @{ 'User-Agent' = "SagamiDLP/$($env:SAGAMI_APP_VERSION)" }
$release = Invoke-RestMethod -Uri $env:SAGAMI_RELEASE_API -Headers $headers -TimeoutSec 15
$msi = $release.assets | Where-Object { $_.name -like '*.msi' } | Select-Object -First 1
if (-not $msi) { throw 'Release does not contain an MSI installer asset.' }
$sha = $release.assets | Where-Object { $_.name -eq "$($msi.name).sha256" } | Select-Object -First 1
Write-Output "TAG=$($release.tag_name)"
Write-Output "MSI_NAME=$($msi.name)"
Write-Output "MSI_URL=$($msi.browser_download_url)"
if ($sha) { Write-Output "SHA_URL=$($sha.browser_download_url)" }
"#;

    let mut command = powershell_command(script);
    command
        .env("SAGAMI_RELEASE_API", LATEST_RELEASE_API)
        .env("SAGAMI_APP_VERSION", CURRENT_VERSION);

    let output = command
        .output()
        .map_err(|error| AppError::AppUpdateCheckFailed(error.to_string()))?;
    if !output.status.success() {
        let stderr = decode_process_output(&output.stderr);
        let stdout = decode_process_output(&output.stdout);
        let detail = [stderr.trim(), stdout.trim()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        return Err(AppError::AppUpdateCheckFailed(detail));
    }

    let stdout = decode_process_output(&output.stdout);
    let release = parse_release_output(&stdout)?;
    if is_newer_version(CURRENT_VERSION, &release.version)? {
        Ok(AppUpdateStatus::Available(release))
    } else {
        Ok(AppUpdateStatus::UpToDate {
            current_version: CURRENT_VERSION.to_owned(),
        })
    }
}

fn run_installer_download(release: &ReleaseInfo) -> Result<PathBuf, AppError> {
    let script = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$dir = Join-Path ([System.IO.Path]::GetTempPath()) 'SagamiDLP-update'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$msiPath = Join-Path $dir $env:SAGAMI_MSI_NAME
Invoke-WebRequest -Uri $env:SAGAMI_MSI_URL -OutFile $msiPath -TimeoutSec 120
if ($env:SAGAMI_SHA_URL) {
    $shaPath = "$msiPath.sha256"
    Invoke-WebRequest -Uri $env:SAGAMI_SHA_URL -OutFile $shaPath -TimeoutSec 30
    $expected = ((Get-Content -Path $shaPath -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
    $actual = (Get-FileHash -Path $msiPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($expected -ne $actual) {
        Remove-Item -Path $msiPath -Force -ErrorAction SilentlyContinue
        throw "SHA-256 verification failed (expected $expected, got $actual)"
    }
}
Write-Output $msiPath
"#;

    let mut command = powershell_command(script);
    command
        .env("SAGAMI_MSI_NAME", &release.msi_name)
        .env("SAGAMI_MSI_URL", &release.msi_url)
        .env("SAGAMI_SHA_URL", release.sha_url.as_deref().unwrap_or(""));

    let output = command
        .output()
        .map_err(|error| AppError::AppUpdateDownloadFailed(error.to_string()))?;
    if !output.status.success() {
        let stderr = decode_process_output(&output.stderr);
        let stdout = decode_process_output(&output.stdout);
        let detail = [stderr.trim(), stdout.trim()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        return Err(AppError::AppUpdateDownloadFailed(detail));
    }

    let path = decode_process_output(&output.stdout)
        .lines()
        .rfind(|line| !line.trim().is_empty())
        .map(|line| PathBuf::from(line.trim()))
        .ok_or_else(|| {
            AppError::AppUpdateDownloadFailed(
                "保存されたインストーラーのパスを取得できません".to_owned(),
            )
        })?;
    if !path.is_file() {
        return Err(AppError::AppUpdateDownloadFailed(format!(
            "インストーラーが見つかりません: {}",
            path.display()
        )));
    }
    Ok(path)
}

fn powershell_command(script: &str) -> Command {
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    command
}

fn parse_release_output(output: &str) -> Result<ReleaseInfo, AppError> {
    let mut tag = None;
    let mut msi_name = None;
    let mut msi_url = None;
    let mut sha_url = None;

    for line in output.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("TAG=") {
            tag = Some(value.trim().to_owned());
        } else if let Some(value) = line.strip_prefix("MSI_NAME=") {
            msi_name = Some(value.trim().to_owned());
        } else if let Some(value) = line.strip_prefix("MSI_URL=") {
            msi_url = Some(value.trim().to_owned());
        } else if let Some(value) = line.strip_prefix("SHA_URL=") {
            let value = value.trim();
            if !value.is_empty() {
                sha_url = Some(value.to_owned());
            }
        }
    }

    let tag = tag
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::AppUpdateCheckFailed("リリースタグを取得できません".to_owned()))?;
    let msi_name = msi_name.filter(|value| !value.is_empty()).ok_or_else(|| {
        AppError::AppUpdateCheckFailed("MSI ファイル名を取得できません".to_owned())
    })?;
    let msi_url = msi_url.filter(|value| !value.is_empty()).ok_or_else(|| {
        AppError::AppUpdateCheckFailed("MSI ダウンロード URL を取得できません".to_owned())
    })?;

    let version = tag.strip_prefix('v').unwrap_or(&tag).to_owned();
    Ok(ReleaseInfo {
        tag,
        version,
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
    use super::{is_newer_version, parse_release_output};

    #[test]
    fn compares_release_versions() {
        assert!(is_newer_version("0.1.0", "v0.2.0").unwrap());
        assert!(is_newer_version("0.2.0-rc.1", "v0.2.0").unwrap());
        assert!(is_newer_version("0.2.0-rc.2", "v0.2.0-rc.10").unwrap());
        assert!(!is_newer_version("0.2.0", "v0.2.0").unwrap());
        assert!(!is_newer_version("0.3.0", "v0.2.9").unwrap());
    }

    #[test]
    fn parses_release_metadata_output() {
        let release = parse_release_output(
            "TAG=v0.2.0\nMSI_NAME=SagamiDLP-0.2.0-Windows-Setup.msi\nMSI_URL=https://example.com/setup.msi\nSHA_URL=https://example.com/setup.msi.sha256\n",
        )
        .expect("valid release metadata should parse");

        assert_eq!(release.tag, "v0.2.0");
        assert_eq!(release.version, "0.2.0");
        assert_eq!(release.msi_name, "SagamiDLP-0.2.0-Windows-Setup.msi");
        assert_eq!(release.msi_url, "https://example.com/setup.msi");
        assert_eq!(
            release.sha_url.as_deref(),
            Some("https://example.com/setup.msi.sha256")
        );
    }

    #[test]
    fn rejects_release_metadata_without_msi_url() {
        let error = parse_release_output("TAG=v0.2.0\nMSI_NAME=setup.msi\n")
            .expect_err("missing MSI_URL should fail");
        assert!(error.to_string().contains("MSI ダウンロード URL"));
    }
}
