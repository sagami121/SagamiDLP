mod app;
mod yt_dlp;

pub use app::{
    AppUpdateStatus, ReleaseInfo, check_for_update, download_and_prepare_installer,
    launch_installer,
};
pub use yt_dlp::{UpdateResult, start_update};
