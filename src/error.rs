use std::{io, path::PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0} が見つかりません。")]
    MissingBinary(&'static str),

    #[error("保存先フォルダを作成できません: {path} ({source})")]
    CreateDirectory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("保存先がフォルダではありません: {0}")]
    NotDirectory(PathBuf),

    #[error("保存先を読み取れません: {0}")]
    ReadDirectory(#[source] io::Error),

    #[error("保存先の項目を確認できません: {0}")]
    ReadDirectoryEntry(#[source] io::Error),

    #[error("yt-dlp を起動できません: {0}")]
    SpawnDownloader(#[source] io::Error),

    #[error("更新用 yt-dlp を準備できません ({path}): {source}")]
    PrepareUpdater {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("yt-dlp の出力を読み取れません。")]
    MissingStdout,

    #[error("yt-dlp プロセスを終了できません: {0}")]
    TerminateProcess(#[source] io::Error),

    #[error("yt-dlp の標準出力を読み取れません: {0}")]
    ReadStdout(#[source] io::Error),

    #[error("yt-dlp の標準エラーを読み取れません: {0}")]
    ReadStderr(#[source] io::Error),

    #[error("yt-dlp のエラー出力スレッドが異常終了しました。")]
    StderrReaderPanicked,

    #[error("ダウンロードプロセスの状態を取得できません。")]
    ProcessStatePoisoned,

    #[error("ダウンロード結果を取得できません: {0}")]
    WaitForDownloader(#[source] io::Error),

    #[error("yt-dlp の更新結果を取得できません: {0}")]
    WaitForUpdater(#[source] io::Error),

    #[error("yt-dlp の更新に失敗しました (終了コード {code:?})。\n{output}")]
    UpdateFailed { code: Option<i32>, output: String },

    #[error("アプリの更新確認に失敗しました: {0}")]
    AppUpdateCheckFailed(String),

    #[error("アップデータのダウンロードに失敗しました: {0}")]
    AppUpdateDownloadFailed(String),

    #[error("インストーラーを起動できません: {0}")]
    SpawnInstaller(#[source] io::Error),

    #[error("更新ヘルパーを準備できません ({path}): {source}")]
    PrepareUpdateHelper {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("出力先を読み取れません: {0}")]
    ReadOutputDirectory(#[source] io::Error),

    #[error("出力先の項目を読み取れません: {0}")]
    ReadOutputEntry(#[source] io::Error),

    #[error("出力ファイルの更新日時を取得できません: {0}")]
    ReadOutputMetadata(#[source] io::Error),

    #[error("保存先に新しい動画ファイルが見つかりません: {0}")]
    OutputFileNotFound(PathBuf),

    #[error("ダウンロードをキャンセルしました。")]
    Cancelled,

    #[error("yt-dlp の実行に失敗しました (終了コード {code:?})。\n{output}")]
    DownloadFailed { code: Option<i32>, output: String },

    #[error("時間の形式が正しくありません: {0}")]
    InvalidTimeFormat(String),

    #[error("時間の値が正しくありません: {0}")]
    InvalidTimeValue(String),

    #[error("時間の値が大きすぎます: {0}")]
    TimeOverflow(String),

    #[error("アプリケーションウィンドウを開けません: {0}")]
    WindowOpen(String),

    #[error("この環境の設定ディレクトリを特定できません。")]
    ConfigDirectoryUnavailable,

    #[error("設定ファイルのパスが不正です: {0}")]
    InvalidConfigPath(PathBuf),

    #[error("設定ファイルを読み込めません ({path}): {source}")]
    ReadConfig {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("設定ファイルを解析できません ({path}): {source}")]
    ParseConfig {
        path: PathBuf,
        #[source]
        source: Box<toml::de::Error>,
    },

    #[error("設定ディレクトリを作成できません ({path}): {source}")]
    CreateConfigDirectory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("設定をTOMLに変換できません: {0}")]
    SerializeConfig(#[source] Box<toml::ser::Error>),

    #[error("設定ファイルを書き込めません ({path}): {source}")]
    WriteConfig {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}
