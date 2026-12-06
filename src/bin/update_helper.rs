use std::{
    env,
    path::PathBuf,
    process::{Command, ExitCode},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--install-and-restart")) {
        eprintln!("invalid update-helper invocation");
        return ExitCode::FAILURE;
    }

    let Some(msi_path) = args.next().map(PathBuf::from) else {
        eprintln!("missing installer path");
        return ExitCode::FAILURE;
    };
    let Some(app_path) = args.next().map(PathBuf::from) else {
        eprintln!("missing application path");
        return ExitCode::FAILURE;
    };
    let Some(parent_pid) = args
        .next()
        .and_then(|value| value.to_string_lossy().parse::<u32>().ok())
    else {
        eprintln!("missing parent process ID");
        return ExitCode::FAILURE;
    };

    if !msi_path.is_file() || !app_path.is_file() {
        eprintln!("installer or application executable was not found");
        return ExitCode::FAILURE;
    }
    if !wait_for_parent_exit(parent_pid) {
        eprintln!("could not wait for the application to exit");
        return ExitCode::FAILURE;
    }

    let mut installer = Command::new("msiexec.exe");
    installer
        .args(["/i"])
        .arg(msi_path)
        .arg("/passive")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    installer.creation_flags(0x08000000);

    let status = match installer.status() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("could not start MSI installer: {error}");
            return ExitCode::FAILURE;
        }
    };
    if !matches!(status.code(), Some(0 | 3010)) {
        eprintln!("MSI installer failed with exit code {:?}", status.code());
        return ExitCode::FAILURE;
    }

    let mut app = Command::new(app_path);
    #[cfg(windows)]
    app.creation_flags(0x08000000);
    match app.spawn() {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("could not restart SagamiDLP: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
fn wait_for_parent_exit(pid: u32) -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, WAIT_OBJECT_0},
        System::Threading::{INFINITE, OpenProcess, WaitForSingleObject},
    };

    const PROCESS_SYNCHRONIZE: u32 = 0x0010_0000;

    // SAFETY: `OpenProcess` is called with a PID supplied by our parent app, and the returned
    // handle is checked before it is waited on and closed.
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if process.is_null() {
        // A missing PID means the parent already exited; permission errors are not safe to ignore.
        // SAFETY: `GetLastError` has no pointer arguments and only reads thread-local OS state.
        return unsafe { GetLastError() } == ERROR_INVALID_PARAMETER;
    }

    // SAFETY: `process` is a valid handle returned by `OpenProcess` and is closed below.
    let result = unsafe { WaitForSingleObject(process, INFINITE) };
    // SAFETY: `process` is the handle returned by `OpenProcess` above.
    unsafe { CloseHandle(process) };
    result == WAIT_OBJECT_0
}

#[cfg(not(windows))]
fn wait_for_parent_exit(_: u32) -> bool {
    true
}
