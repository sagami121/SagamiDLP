//! Small, standalone translations for SagamiDLP's Japanese UI strings.
//!
//! Japanese strings are the translation keys. Unknown keys are returned unchanged.

use serde::{Deserialize, Serialize};

/// A supported application language.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Japanese is the default language.
    #[default]
    Japanese,
    English,
    ChineseSimplified,
    Korean,
}

impl Language {
    /// All supported languages in selector order.
    pub const ALL: [Self; 4] = [
        Self::Japanese,
        Self::English,
        Self::ChineseSimplified,
        Self::Korean,
    ];

    /// The language's native name, suitable for a language selector.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Japanese => "日本語",
            Self::English => "English",
            Self::ChineseSimplified => "简体中文",
            Self::Korean => "한국어",
        }
    }
}

/// Translate a Japanese UI key, returning the key unchanged if it is unknown.
///
/// The result borrows `japanese_key` so arbitrary, non-static fallback text can
/// be returned safely. Known translations are string literals and therefore
/// remain valid for the full program lifetime.
pub fn translate<'a>(language: Language, japanese_key: &'a str) -> &'a str {
    if language == Language::Japanese {
        return japanese_key;
    }

    let Some((english, chinese, korean)) = translated(japanese_key) else {
        return japanese_key;
    };

    match language {
        Language::Japanese => japanese_key,
        Language::English => english,
        Language::ChineseSimplified => chinese,
        Language::Korean => korean,
    }
}

fn translated(key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match key {
        // Language selector and general actions
        "言語" => ("Language", "语言", "언어"),
        "日本語" => ("Japanese", "日语", "일본어"),
        "English" => ("English", "英语", "영어"),
        "简体中文" => ("Simplified Chinese", "简体中文", "중국어(간체)"),
        "한국어" => ("Korean", "韩语", "한국어"),
        "自動" => ("Auto", "自动", "자동"),
        "選択 ▾" => ("Select ▾", "选择 ▾", "선택 ▾"),
        "貼り付け" => ("Paste", "粘贴", "붙여넣기"),
        "クリア" => ("Clear", "清除", "지우기"),
        "参照" => ("Browse", "浏览", "찾아보기"),
        "開く" => ("Open", "展开", "열기"),
        "閉じる" => ("Close", "关闭", "닫기"),
        "キャンセル" => ("Cancel", "取消", "취소"),
        "消去" => ("Clear", "清空", "지우기"),
        "全部選択" => ("Select all", "全选", "모두 선택"),
        "選択反転" => ("Invert selection", "反选", "선택 반전"),
        "全解除" => ("Deselect all", "全部取消", "모두 선택 해제"),
        "保存先を開く" => ("Open download folder", "打开保存文件夹", "저장 폴더 열기"),
        "ファイルの場所を開く" => {
            ("Show file location", "打开文件所在位置", "파일 위치 열기")
        }
        "詳細を見る" => ("View details", "查看详情", "세부 정보 보기"),
        "ログをコピー" => ("Copy log", "复制日志", "로그 복사"),
        "動画選択" => ("Select videos", "选择视频", "동영상 선택"),
        "並び順" => ("Sort", "排序", "정렬"),
        "タイトルで検索..." => ("Search by title...", "按标题搜索...", "제목으로 검색..."),

        // Main download screen and settings
        "yt-dlp / ffmpeg 準備完了" => (
            "yt-dlp / ffmpeg ready",
            "yt-dlp / ffmpeg 已就绪",
            "yt-dlp / ffmpeg 준비 완료",
        ),
        "yt-dlp / ffmpeg が見つかりません" => (
            "yt-dlp or ffmpeg not found",
            "未找到 yt-dlp 或 ffmpeg",
            "yt-dlp 또는 ffmpeg를 찾을 수 없습니다",
        ),
        "yt-dlp または ffmpeg が見つかりません" => (
            "yt-dlp or ffmpeg not found",
            "未找到 yt-dlp 或 ffmpeg",
            "yt-dlp 또는 ffmpeg를 찾을 수 없습니다",
        ),
        "準備完了" => ("Ready", "准备就绪", "준비 완료"),
        "更新中..." => ("Updating...", "正在更新...", "업데이트 중..."),
        "yt-dlp 更新" => ("Update yt-dlp", "更新 yt-dlp", "yt-dlp 업데이트"),
        "アプリ更新中..." => ("Updating app...", "正在更新应用...", "앱 업데이트 중..."),
        "確認中..." => ("Checking...", "正在检查...", "확인 중..."),
        "アプリ更新" => ("Update app", "更新应用", "앱 업데이트"),
        "動画をダウンロード" => ("Download video", "下载视频", "동영상 다운로드"),
        "URLを貼り付けて、形式・画質・音声を設定" => (
            "Paste a URL and choose the format, quality, and audio",
            "粘贴 URL 并设置格式、画质和音频",
            "URL을 붙여넣고 형식, 화질, 오디오를 설정하세요",
        ),
        "動画URL" => ("Video URL", "视频 URL", "동영상 URL"),
        "http:// または https:// で始まるURLを入力してください" => (
            "Enter a URL beginning with http:// or https://",
            "请输入以 http:// 或 https:// 开头的 URL",
            "http:// 또는 https://로 시작하는 URL을 입력하세요",
        ),
        "トリミング（カット）" => ("Trim", "裁剪", "자르기"),
        "指定した範囲だけをダウンロードします" => (
            "Download only the specified section",
            "仅下载指定片段",
            "지정한 구간만 다운로드합니다",
        ),
        "開始 (例 0:00)" => ("Start (e.g. 0:00)", "开始（例如 0:00）", "시작 (예: 0:00)"),
        "終了 (例 0:15)" => ("End (e.g. 0:15)", "结束（例如 0:15）", "끝 (예: 0:15)"),
        "保存先フォルダ" => ("Download folder", "保存文件夹", "저장 폴더"),
        "詳細設定" => ("Advanced settings", "高级设置", "고급 설정"),
        "出力設定" => ("Output settings", "输出设置", "출력 설정"),
        "形式" => ("Format", "格式", "형식"),
        "解像度" => ("Resolution", "分辨率", "해상도"),
        "解像度（音声のみでは無効）" => (
            "Resolution (unavailable for audio-only)",
            "分辨率（仅音频时不可用）",
            "해상도 (오디오 전용에서는 비활성화)",
        ),
        "フレームレート" => ("Frame rate", "帧率", "프레임 레이트"),
        "音声品質（MP3 / M4A）" => (
            "Audio quality (MP3 / M4A)",
            "音频质量（MP3 / M4A）",
            "오디오 품질 (MP3 / M4A)",
        ),
        "最高" => ("Best", "最佳", "최고"),
        "指定なし" => ("Any", "不限", "제한 없음"),
        "WAV は非圧縮のため品質設定は適用されません" => (
            "WAV is uncompressed, so quality settings do not apply",
            "WAV 为未压缩格式，不适用质量设置",
            "WAV는 무압축 형식이므로 품질 설정이 적용되지 않습니다",
        ),
        "ビットレートが高いほど音質・ファイルサイズが大きくなります" => {
            (
                "Higher bitrates increase audio quality and file size",
                "比特率越高，音质和文件体积越大",
                "비트레이트가 높을수록 음질과 파일 크기가 커집니다",
            )
        }
        "音声形式を選択すると設定できます" => (
            "Available when an audio format is selected",
            "选择音频格式后即可设置",
            "오디오 형식을 선택하면 설정할 수 있습니다",
        ),
        "音声言語" => ("Audio language", "音频语言", "오디오 언어"),
        "字幕" => ("Subtitles", "字幕", "자막"),
        "ファイル名" => ("File name", "文件名", "파일 이름"),
        "タイトル" => ("Title", "标题", "제목"),
        "[投稿日] タイトル" => (
            "[Upload date] Title",
            "[上传日期] 标题",
            "[업로드 날짜] 제목",
        ),
        "チャンネル - タイトル" => ("Channel - Title", "频道 - 标题", "채널 - 제목"),
        "番号 - タイトル" => ("Number - Title", "序号 - 标题", "번호 - 제목"),
        "タイトル - 言語" => ("Title - Language", "标题 - 语言", "제목 - 언어"),
        "例: 動画タイトル.{ext}" => (
            "Example: Video title.{ext}",
            "示例：视频标题.{ext}",
            "예: 동영상 제목.{ext}",
        ),
        "例: [2026-01-01] 動画タイトル.{ext}" => (
            "Example: [2026-01-01] Video title.{ext}",
            "示例：[2026-01-01] 视频标题.{ext}",
            "예: [2026-01-01] 동영상 제목.{ext}",
        ),
        "例: チャンネル名 - 動画タイトル.{ext}" => (
            "Example: Channel name - Video title.{ext}",
            "示例：频道名 - 视频标题.{ext}",
            "예: 채널 이름 - 동영상 제목.{ext}",
        ),
        "例: 01 - 動画タイトル.{ext}" => (
            "Example: 01 - Video title.{ext}",
            "示例：01 - 视频标题.{ext}",
            "예: 01 - 동영상 제목.{ext}",
        ),
        "例: 動画タイトル - 日本語.{ext}" => (
            "Example: Video title - Japanese.{ext}",
            "示例：视频标题 - 日语.{ext}",
            "예: 동영상 제목 - 일본어.{ext}",
        ),
        "音声品質" => ("Audio quality", "音频质量", "오디오 품질"),

        // Audio and subtitle language selection
        "候補取得中..." => (
            "Loading options...",
            "正在获取选项...",
            "항목 불러오는 중...",
        ),
        "候補を取得（-F）" => ("Load options (-F)", "获取选项（-F）", "항목 가져오기 (-F)"),
        "候補を取得" => ("Load options", "获取选项", "항목 가져오기"),
        "候補は yt-dlp -F の音声形式から取得します。検出されない場合は自動選択になります。" => {
            (
                "Options come from audio formats reported by yt-dlp -F. Auto is used if none are found.",
                "选项来自 yt-dlp -F 检测到的音频格式。未检测到时将自动选择。",
                "항목은 yt-dlp -F의 오디오 형식에서 가져옵니다. 찾지 못하면 자동으로 선택됩니다.",
            )
        }
        "字幕を SRT ファイルで保存" => (
            "Save subtitles as SRT files",
            "将字幕保存为 SRT 文件",
            "자막을 SRT 파일로 저장",
        ),
        "手動字幕・自動生成字幕に対応" => (
            "Supports manual and auto-generated subtitles",
            "支持手动字幕和自动生成字幕",
            "수동 자막 및 자동 생성 자막 지원",
        ),
        "手動・自動字幕" => (
            "Manual and automatic subtitles",
            "手动和自动字幕",
            "수동 및 자동 자막",
        ),
        "手動字幕" => ("Manual subtitles", "手动字幕", "수동 자막"),
        "自動字幕" => ("Auto-generated subtitles", "自动生成字幕", "자동 생성 자막"),
        "言語を選択してください" => {
            ("Select a language", "请选择语言", "언어를 선택하세요")
        }
        "選択した言語の字幕を動画と同じフォルダに .srt で保存します" => (
            "Save subtitles in the selected language as .srt files beside the video",
            "将所选语言的字幕以 .srt 格式保存到视频所在文件夹",
            "선택한 언어의 자막을 동영상과 같은 폴더에 .srt 파일로 저장합니다",
        ),

        // Download controls, progress, completion, and history
        "ダウンロードを開始" => ("Start download", "开始下载", "다운로드 시작"),
        "ダウンロードを停止" => ("Stop download", "停止下载", "다운로드 중지"),
        "動画一覧を取得中..." => (
            "Loading video list...",
            "正在获取视频列表...",
            "동영상 목록 불러오는 중...",
        ),
        "接続中…" => ("Connecting…", "正在连接…", "연결 중…"),
        "ダウンロード中" => ("Downloading", "下载中", "다운로드 중"),
        "残り" => ("Remaining", "剩余", "남음"),
        "速度" => ("Speed", "速度", "속도"),
        "ダウンロードが完了しました" => {
            ("Download complete", "下载完成", "다운로드 완료")
        }
        "所要時間: " => ("Elapsed time: ", "耗时：", "소요 시간: "),
        "最近のダウンロード" => ("Recent downloads", "最近下载", "최근 다운로드"),
        "完了したダウンロードがここに表示されます" => (
            "Completed downloads will appear here",
            "已完成的下载会显示在这里",
            "완료된 다운로드가 여기에 표시됩니다",
        ),
        "ダウンロードに失敗しました" => {
            ("Download failed", "下载失败", "다운로드 실패")
        }
        "エラーの詳細" => ("Error details", "错误详情", "오류 세부 정보"),
        "全部ダウンロード" => ("Download all", "全部下载", "모두 다운로드"),

        "動画が見つかりませんでした" => {
            ("No videos found", "未找到视频", "동영상을 찾을 수 없습니다")
        }
        "ダウンロードする動画を選択してください。" => (
            "Select the videos to download.",
            "请选择要下载的视频。",
            "다운로드할 동영상을 선택하세요.",
        ),
        "一致する動画がありません" => (
            "No matching videos",
            "没有匹配的视频",
            "일치하는 동영상이 없습니다",
        ),
        "チャンネル" => ("Channel", "频道", "채널"),
        "プレイリスト" => ("Playlist", "播放列表", "재생목록"),
        "フォルダを作成して保存（名前を取得できませんでした）" => (
            "Create a folder to save downloads (name unavailable)",
            "创建文件夹保存（无法获取名称）",
            "폴더를 만들어 저장 (이름을 가져올 수 없음)",
        ),

        // Common status and validation messages
        "URLを貼り付けました" => ("URL pasted", "已粘贴 URL", "URL을 붙여넣었습니다"),
        "クリップボードのURLを自動入力しました" => (
            "URL filled in from the clipboard",
            "已从剪贴板自动填入 URL",
            "클립보드의 URL을 자동으로 입력했습니다",
        ),
        "クリップボードにテキストがありません" => (
            "No text in the clipboard",
            "剪贴板中没有文本",
            "클립보드에 텍스트가 없습니다",
        ),
        "保存先フォルダを選択" => {
            ("Select download folder", "选择保存文件夹", "저장 폴더 선택")
        }
        "保存先フォルダを選択してください" => (
            "Select a download folder",
            "请选择保存文件夹",
            "저장 폴더를 선택하세요",
        ),
        "保存先を更新しました" => (
            "Download folder updated",
            "保存文件夹已更新",
            "저장 폴더를 업데이트했습니다",
        ),
        "保存先フォルダを開きました" => (
            "Opened download folder",
            "已打开保存文件夹",
            "저장 폴더를 열었습니다",
        ),
        "保存先フォルダを開けません" => (
            "Could not open download folder",
            "无法打开保存文件夹",
            "저장 폴더를 열 수 없습니다",
        ),
        "ファイルの場所を開けません" => (
            "Could not open file location",
            "无法打开文件所在位置",
            "파일 위치를 열 수 없습니다",
        ),
        "フォルダ選択に失敗しました" => (
            "Could not select a folder",
            "选择文件夹失败",
            "폴더를 선택하지 못했습니다",
        ),
        "フォルダ選択の応答を取得できません" => (
            "Could not receive the folder selection result",
            "无法获取文件夹选择结果",
            "폴더 선택 결과를 받을 수 없습니다",
        ),
        "音声言語を取得する動画URLを入力してください" => (
            "Enter a video URL to load audio languages",
            "请输入视频 URL 以获取音频语言",
            "오디오 언어를 가져올 동영상 URL을 입력하세요",
        ),
        "音声言語を取得中（yt-dlp -F）..." => (
            "Loading audio languages (yt-dlp -F)...",
            "正在获取音频语言（yt-dlp -F）...",
            "오디오 언어 가져오는 중 (yt-dlp -F)...",
        ),
        "URLが変更されたため、取得した音声言語を破棄しました" => (
            "Discarded audio languages because the URL changed",
            "URL 已更改，已丢弃获取的音频语言",
            "URL이 변경되어 가져온 오디오 언어를 폐기했습니다",
        ),
        "音声言語を検出できませんでした（候補から自動を選択してください）" => {
            (
                "No audio languages found (select Auto from the options)",
                "未检测到音频语言（请从选项中选择“自动”）",
                "오디오 언어를 찾지 못했습니다 (항목에서 자동을 선택하세요)",
            )
        }
        "音声言語の取得が予期せず終了しました" => (
            "Loading audio languages ended unexpectedly",
            "获取音频语言时意外结束",
            "오디오 언어 가져오기가 예기치 않게 종료되었습니다",
        ),
        "字幕候補を取得する動画URLを入力してください" => (
            "Enter a video URL to load subtitle options",
            "请输入视频 URL 以获取字幕选项",
            "자막 항목을 가져올 동영상 URL을 입력하세요",
        ),
        "字幕候補を取得中（yt-dlp --list-subs）..." => (
            "Loading subtitle options (yt-dlp --list-subs)...",
            "正在获取字幕选项（yt-dlp --list-subs）...",
            "자막 항목 가져오는 중 (yt-dlp --list-subs)...",
        ),
        "URLが変更されたため、取得した字幕候補を破棄しました" => (
            "Discarded subtitle options because the URL changed",
            "URL 已更改，已丢弃获取的字幕选项",
            "URL이 변경되어 가져온 자막 항목을 폐기했습니다",
        ),
        "字幕候補が見つかりませんでした" => (
            "No subtitle options found",
            "未找到字幕选项",
            "자막 항목을 찾지 못했습니다",
        ),
        "字幕候補の取得が予期せず終了しました" => (
            "Loading subtitle options ended unexpectedly",
            "获取字幕选项时意外结束",
            "자막 항목 가져오기가 예기치 않게 종료되었습니다",
        ),
        "開始時間" => ("Start", "开始时间", "시작 시간"),
        "終了時間" => ("End", "结束时间", "종료 시간"),
        "時間の形式が正しくありません: {value}" => (
            "Invalid time format: {value}",
            "时间格式无效：{value}",
            "시간 형식이 잘못되었습니다: {value}",
        ),
        "時間の値が正しくありません: {value}" => (
            "Invalid time value: {value}",
            "时间值无效：{value}",
            "시간 값이 잘못되었습니다: {value}",
        ),
        "時間の値が大きすぎます: {value}" => (
            "Time value is too large: {value}",
            "时间值过大：{value}",
            "시간 값이 너무 큽니다: {value}",
        ),
        "終了時間は開始時間より後にしてください" => (
            "End time must be after start time",
            "结束时间必须晚于开始时间",
            "종료 시간은 시작 시간보다 뒤여야 합니다",
        ),
        "URLを入力してください" => ("Enter a URL", "请输入 URL", "URL을 입력하세요"),
        "有効な動画URLを入力してください（https:// または http://）" => (
            "Enter a valid video URL (https:// or http://)",
            "请输入有效的视频 URL（https:// 或 http://）",
            "유효한 동영상 URL을 입력하세요 (https:// 또는 http://)",
        ),
        "保存先フォルダを指定してください" => (
            "Choose a download folder",
            "请选择保存文件夹",
            "저장 폴더를 지정하세요",
        ),
        "yt-dlp を更新中です" => (
            "yt-dlp is updating",
            "yt-dlp 正在更新",
            "yt-dlp 업데이트 중입니다",
        ),
        "アプリを更新中です" => (
            "The app is updating",
            "应用正在更新",
            "앱을 업데이트 중입니다",
        ),
        "動画一覧を取得中です" => (
            "The video list is loading",
            "正在获取视频列表",
            "동영상 목록을 가져오는 중입니다",
        ),
        "音声言語を取得中です" => (
            "Audio languages are loading",
            "正在获取音频语言",
            "오디오 언어를 가져오는 중입니다",
        ),
        "字幕候補を取得中です" => (
            "Subtitle options are loading",
            "正在获取字幕选项",
            "자막 항목을 가져오는 중입니다",
        ),
        "字幕を保存するには言語を選択してください" => (
            "Select a language to save subtitles",
            "请选择字幕语言",
            "자막을 저장할 언어를 선택하세요",
        ),
        "チャンネルの動画一覧を取得中..." => (
            "Loading channel videos...",
            "正在获取频道视频列表...",
            "채널 동영상 목록 불러오는 중...",
        ),
        "プレイリストの動画一覧を取得中..." => (
            "Loading playlist videos...",
            "正在获取播放列表视频...",
            "재생목록 동영상 목록 불러오는 중...",
        ),
        "動画一覧の取得が予期せず終了しました" => (
            "Loading the video list ended unexpectedly",
            "获取视频列表时意外结束",
            "동영상 목록 가져오기가 예기치 않게 종료되었습니다",
        ),
        "ダウンロード処理が予期せず終了しました" => (
            "The download ended unexpectedly",
            "下载过程意外结束",
            "다운로드 작업이 예기치 않게 종료되었습니다",
        ),
        "ダウンロードをキャンセルしました" => {
            ("Download canceled", "已取消下载", "다운로드를 취소했습니다")
        }
        "ダウンロードを停止しています" => (
            "Stopping download...",
            "正在停止下载...",
            "다운로드 중지 중...",
        ),
        "停止できませんでした" => ("Could not stop", "无法停止", "중지할 수 없습니다"),

        // Labels and dynamic messages added by the localized screens
        "{version} に更新" => (
            "Update to {version}",
            "更新至 {version}",
            "{version}(으)로 업데이트",
        ),
        "未検出" => ("not found", "未检测到", "감지되지 않음"),
        "選択のみダウンロード" => {
            ("Download selected", "下载所选项目", "선택 항목 다운로드")
        }
        "元の順" => ("Original order", "原始顺序", "기본 순서"),
        "最新順" => ("Newest first", "最新优先", "최신순"),
        "人気順" => ("Most popular", "最受欢迎", "인기순"),
        "古い順" => ("Oldest first", "最早优先", "오래된순"),
        "選択のみダウンロード ({count})" => (
            "Download selected ({count})",
            "下载所选项目（{count}）",
            "선택 항목 다운로드 ({count})",
        ),
        "全 {count} 件" => ("All {count}", "共 {count} 项", "전체 {count}개"),
        "{current} / {total} 件目" => (
            "{current} / {total}",
            "{current} / {total}",
            "{current} / {total}번째",
        ),
        "残り {count} 件" => ("{count} remaining", "剩余 {count} 项", "{count}개 남음"),
        "{count} 件の動画をダウンロードしました" => (
            "Downloaded {count} videos",
            "已下载 {count} 个视频",
            "동영상 {count}개 다운로드 완료",
        ),
        "{source}を検出しました（{count} 件）。" => (
            "Found {count} items in {source}",
            "在{source}中找到 {count} 项",
            "{source}에서 {count}개 항목을 찾았습니다",
        ),
        "{source}「{name}」を検出しました（{count} 件）。" => (
            "Found {count} items in {source} ‘{name}’",
            "在{source}“{name}”中找到 {count} 项",
            "{source} ‘{name}’에서 {count}개 항목을 찾았습니다",
        ),
        "フォルダを作成して保存（{name}）" => (
            "Create a folder and save ({name})",
            "创建文件夹并保存（{name}）",
            "폴더를 만들어 저장 ({name})",
        ),
        "表示: {visible} 件 / 選択中: {selected} / {total} 件" => (
            "Showing {visible} · Selected {selected} / {total}",
            "显示 {visible} 项 · 已选 {selected} / {total} 项",
            "표시 {visible}개 · 선택 {selected} / {total}개",
        ),
        "音声言語を検出しました: {count}" => (
            "Found {count} audio languages",
            "检测到 {count} 种音频语言",
            "오디오 언어 {count}개를 찾았습니다",
        ),
        "字幕言語を検出しました: {count}" => (
            "Found {count} subtitle languages",
            "检测到 {count} 种字幕语言",
            "자막 언어 {count}개를 찾았습니다",
        ),
        "動画を検出しました: {count}" => (
            "Found {count} videos",
            "检测到 {count} 个视频",
            "동영상 {count}개를 찾았습니다",
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{Language, translate};
    use serde_json;

    #[test]
    fn native_language_labels_are_in_selector_order() {
        assert_eq!(
            Language::ALL.map(Language::label),
            ["日本語", "English", "简体中文", "한국어"]
        );
    }

    #[test]
    fn unknown_keys_fall_back_to_the_original_text() {
        let dynamic_key = String::from("アプリ固有の未登録ラベル");
        assert_eq!(translate(Language::English, &dynamic_key), dynamic_key);
        assert_eq!(translate(Language::ChineseSimplified, "未登録"), "未登録");
        assert_eq!(translate(Language::Korean, "未登録"), "未登録");
    }

    #[test]
    fn common_terms_are_translated_in_all_locales() {
        assert_eq!(
            translate(Language::Japanese, "ダウンロードを開始"),
            "ダウンロードを開始"
        );
        assert_eq!(
            translate(Language::English, "ダウンロードを開始"),
            "Start download"
        );
        assert_eq!(
            translate(Language::ChineseSimplified, "ダウンロードを開始"),
            "开始下载"
        );
        assert_eq!(
            translate(Language::Korean, "ダウンロードを開始"),
            "다운로드 시작"
        );
        assert_eq!(translate(Language::Japanese, "指定なし"), "指定なし");
        assert_eq!(translate(Language::English, "指定なし"), "Any");
        assert_eq!(translate(Language::ChineseSimplified, "指定なし"), "不限");
        assert_eq!(translate(Language::Korean, "指定なし"), "제한 없음");
        assert_eq!(
            translate(Language::English, "全部ダウンロード"),
            "Download all"
        );
    }

    #[test]
    fn dynamic_ui_templates_preserve_values_in_each_locale() {
        let template = "{count} 件の動画をダウンロードしました";
        assert_eq!(
            translate(Language::Japanese, template).replace("{count}", "3"),
            "3 件の動画をダウンロードしました"
        );
        assert_eq!(
            translate(Language::English, template).replace("{count}", "3"),
            "Downloaded 3 videos"
        );
        assert_eq!(
            translate(Language::ChineseSimplified, template).replace("{count}", "3"),
            "已下载 3 个视频"
        );
        assert_eq!(
            translate(Language::Korean, template).replace("{count}", "3"),
            "동영상 3개 다운로드 완료"
        );
    }

    #[test]
    fn language_serialization_uses_stable_lowercase_identifiers() {
        assert_eq!(
            serde_json::to_string(&Language::Japanese).unwrap(),
            "\"japanese\""
        );
        assert_eq!(
            serde_json::to_string(&Language::ChineseSimplified).unwrap(),
            "\"chinese_simplified\""
        );
        assert_eq!(
            serde_json::from_str::<Language>("\"korean\"").unwrap(),
            Language::Korean
        );
    }
}
