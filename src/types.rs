use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::controls::{ButtonEvent, ToggleSwitchEvent};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct DiscoveredDevice {
    pub id: String,
    pub name: String,
    pub rssi: Option<i16>,
}

/// Persist Wi-Fi firmware version in nRF52840 local Flash KV (`setting_lib`, max key 31 / value 63).
/// Does not match `wifi_*` / `*_wifi`, so `CONFIG_GET` / `CONFIG_SET` stay on BLE without waking ESP32.
pub const BLE_WIFI_VERSION_CONFIG_KEY: &str = "ble_wver";

/// Cached or live ESP32 Wi-Fi firmware version pair (`version` + `versionCode`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiFirmwareVersion {
    pub version: String,
    pub version_code: u32,
}

impl WifiFirmwareVersion {
    /// Builds a validated version descriptor (`!version.is_empty()`, `version_code > 0`).
    pub fn new(version: impl Into<String>, version_code: u32) -> Option<Self> {
        let trimmed = version.into().trim().to_owned();
        if trimmed.is_empty() || trimmed.len() > 32 || version_code == 0 {
            return None;
        }
        if !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        {
            return None;
        }
        Some(Self {
            version: trimmed,
            version_code,
        })
    }

    /// Encodes as `"<version>:<version_code>"` for nRF52840 `CONFIG_SET` (≤ 63 bytes).
    pub fn encode_ble_kv(&self) -> String {
        format!("{}:{}", self.version, self.version_code)
    }

    /// Parses `"<version>:<version_code>"` read back from nRF52840 `CONFIG_GET`.
    pub fn parse_ble_kv(raw: &str) -> Option<Self> {
        let (version, code_str) = raw.trim().rsplit_once(':')?;
        let version_code = code_str.trim().parse::<u32>().ok()?;
        Self::new(version, version_code)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub version: String,
    pub version_code: u32,
    pub device_id: String,
    pub device_name: String,
    pub timestamp: i64,
    pub wifi_version: Option<String>,
    pub wifi_version_code: Option<u32>,
    /// 设备端声明的录音采样率（Hz，固件支持后携带；旧固件为 `None`）。
    #[serde(default, alias = "sample_rate")]
    pub sample_rate: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeviceState {
    pub auth_state: bool,
    pub record_realtime_enabled: bool,
    pub wifi_open: bool,
    pub boot_type: String,
    pub low_power_mode: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct BatteryInfo {
    pub level: u8,
    #[serde(rename = "levelText")]
    pub level_text: String,
    #[serde(rename = "isCharging")]
    pub is_charging: bool,
    pub voltage: u32,
    pub adc_raw: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct StorageInfo {
    /// SD 卡总容量，单位 MB（固件 handler_base.c 以 MB 上报；8GB 卡约 7373）
    pub total: u32,
    /// 已用容量，单位 MB
    pub used: u32,
}

/// 录音状态变化的来源（`RECORD_STATUS` 推送的 `reason` 字段）。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(from = "String", into = "String")]
pub enum RecordReason {
    /// 上位机命令（`RECORD_START/STOP/RECORD`）。
    App,
    /// 按键绑定的动作。
    Button,
    /// 侧边开关绑定的动作。
    Switch,
    /// 设备自动行为，例如录满 10 分钟自动分段。
    Auto,
    /// 充电边沿（`charge_on`/`charge_off`）绑定的动作（主控 0.3.9 起）。
    Charge,
    /// 设备自动行为之外的未知来源。
    Unknown,
    /// 未来固件新增的来源，原字符串保留。
    Other(String),
}

impl RecordReason {
    pub fn wire_name(&self) -> &str {
        match self {
            Self::App => "app",
            Self::Button => "button",
            Self::Switch => "switch",
            Self::Auto => "auto",
            Self::Charge => "charge",
            Self::Unknown => "unknown",
            Self::Other(name) => name,
        }
    }

    pub fn parse(text: &str) -> Self {
        match text {
            "app" => Self::App,
            "button" => Self::Button,
            "switch" => Self::Switch,
            "auto" => Self::Auto,
            "charge" => Self::Charge,
            "unknown" => Self::Unknown,
            other => Self::Other(other.to_owned()),
        }
    }
}

impl From<String> for RecordReason {
    fn from(text: String) -> Self {
        Self::parse(&text)
    }
}

impl From<RecordReason> for String {
    fn from(reason: RecordReason) -> Self {
        match reason {
            RecordReason::Other(name) => name,
            known => known.wire_name().to_owned(),
        }
    }
}

impl std::fmt::Display for RecordReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.wire_name())
    }
}

/// 录音状态。既是 `RECORD_STATUS` 查询的响应，也是设备在录音开始/停止/出错时的推送。
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RecordStatus {
    #[serde(rename = "isRecording")]
    pub is_recording: bool,
    #[serde(rename = "realtimeEnabled")]
    pub realtime_enabled: bool,
    /// 仅推送携带：这次状态变化是谁触发的。主动查询的响应里为 `None`。
    pub reason: Option<RecordReason>,
    /// 仅录音出错的推送携带：固件错误码（此时 `is_recording == false`）。
    pub error: Option<u32>,
    /// 本次录音的会话编号（主控 0.3.8 起 started/stopped 推送携带）。
    /// 按键/开关触发录音时，App 靠它拿到设备生成的会话编号；旧固件为 `None`。
    pub session: Option<String>,
}

/// `RECORD_MARK` 的结果：在当前录音文件的第 `offset_secs` 秒打了一个标记。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Default)]
pub struct RecordMark {
    /// 设备上正在写的录音文件名。
    pub filename: String,
    /// 标记相对录音开始的秒数（固件字段名 `timestamp`）。
    #[serde(alias = "timestamp")]
    pub offset_secs: u64,
}

/// `LED` 命令的目标状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LedState {
    On,
    Off,
    Toggle,
}

impl LedState {
    pub const fn wire_name(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
            Self::Toggle => "toggle",
        }
    }
}

impl std::fmt::Display for LedState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.wire_name())
    }
}

impl std::str::FromStr for LedState {
    type Err = crate::SdkError;

    fn from_str(text: &str) -> std::result::Result<Self, Self::Err> {
        match text {
            "on" => Ok(Self::On),
            "off" => Ok(Self::Off),
            "toggle" => Ok(Self::Toggle),
            other => Err(crate::SdkError::InvalidCommand(format!(
                "LED state must be on/off/toggle, got `{other}`"
            ))),
        }
    }
}

/// 电源管理通知。0.3.7 前固件把它们当**无命令封装**的裸 JSON 直接写到 BLE 上
/// （`{"type":"shutdown_imminent","seconds":5}`）；0.3.7 起按标准事件框架发送
/// （`POWER:{json}`）。SDK 同时接受两种形态，映射成同一个事件。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PowerEvent {
    /// 设备将在 `seconds` 秒后关机——`SHUTDOWN` 命令响应之后紧跟着就是它，
    /// 随后 BLE 会断开；应用据此展示"设备正在关机"而不是报连接错误。
    ShutdownImminent { seconds: u32 },
    /// 从深度睡眠唤醒。
    DeviceWakeup,
    /// 开机流程完成。
    StartupComplete,
    /// 充电状态变化（0.3.7 新增：插入/拔出时推送，`level` 为当时电量百分比）。
    Charging { charging: bool, level: Option<u8> },
    /// 低电量（主控 ≥0.3.20）：未插 USB 且电量 ≤10% 时推送，每 60 秒最多一条。
    /// `critical=true`（≤5% 或 <3300mV）表示设备已同时优雅停录并拒绝新开录。
    LowBattery {
        critical: bool,
        /// 电量百分比。
        level: u8,
        /// 电池电压（mV）。
        voltage: u16,
    },
    /// 电池已充满但充电器仍插着（主控 ≥0.3.20）：满电后长期浮置会鼓包，设备提醒拔充电器。
    /// 进入该状态时推一条，之后每 4 小时重复一条；拔电或恢复充电后不再推送。
    ChargeFull {
        /// 电量百分比。
        level: u8,
        /// 电池电压（mV）。
        voltage: u16,
    },
}

/// 一键同步的状态（`SYNC_STATUS` 事件的 `state` 字段）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    /// WiFi 模块上电 / SD 切换中。
    Opening,
    /// 已存凭据自动连接中（`WIFI_AUTOCONNECT`）。
    Connecting,
    /// 批量上传中（`UPLOAD_ALL` / `UPLOAD_PROGRESS`）。
    Uploading,
    /// 收尾中：断模块电、SD 切回主控、恢复被暂停的录音。
    Closing,
    /// 全部完成。
    Done,
    /// 失败（`error` 字段给原因；失败文件保留在卡上，下次再传）。
    Error,
    /// 仅 `sync_status()` 查询返回：当前没有同步在跑。
    Idle,
}

impl SyncState {
    pub const fn wire_name(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Connecting => "connecting",
            Self::Uploading => "uploading",
            Self::Closing => "closing",
            Self::Done => "done",
            Self::Error => "error",
            Self::Idle => "idle",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "opening" => Self::Opening,
            "connecting" => Self::Connecting,
            "uploading" => Self::Uploading,
            "closing" => Self::Closing,
            "done" => Self::Done,
            "error" => Self::Error,
            "idle" => Self::Idle,
            _ => return None,
        })
    }
}

/// 一键同步的触发来源（`SYNC_STATUS` 事件的 `trigger` 字段）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncTrigger {
    App,
    Button,
    Switch,
    Charge,
}

impl SyncTrigger {
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "app" => Self::App,
            "button" => Self::Button,
            "switch" => Self::Switch,
            "charge" => Self::Charge,
            _ => return None,
        })
    }
}

/// 一键同步的进度/结果事件。
///
/// 同一结构承载三种来源（都归入 [`DeviceEvent::Sync`](crate::types::DeviceEvent::Sync)）：
/// - `SYNC_STATUS` 状态推送与 `sync_status()` 查询响应（全字段）；
/// - `UPLOAD_PROGRESS`（state 恒为 [`SyncState::Uploading`]，current/done/total）；
/// - `WIFI_AUTOCONNECT` 结果帧（state 恒为 [`SyncState::Connecting`]，成功时 `message`
///   为已连 SSID、`code` 为 0；失败时 `error` 为 `no_credentials`/`all_failed`）。
///
/// 旧字段一律缺席为 `None`：`current` 是正在上传的**卡上文件名**（8.3 名），
/// `error` 的取值见固件 `docs/SYNC_UPLOAD.md`
/// （`sd_switch_failed`/`wifi_open_timeout`/`no_credentials`/`connect_failed`/
/// `upload_url_missing`/`upload_failed`）。`last_state`/`last_error` 仅在查询
/// 响应且设备空闲时出现，是上一次同步的结果。
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize, Serialize)]
pub struct SyncEvent {
    pub state: Option<SyncState>,
    pub trigger: Option<SyncTrigger>,
    pub current: Option<String>,
    pub done: Option<u32>,
    pub total: Option<u32>,
    /// 0 = 正常推进，1 = 出错（与协议 `code` 字段一致）。
    pub code: Option<u32>,
    pub error: Option<String>,
    pub message: Option<String>,
    pub last_state: Option<SyncState>,
    pub last_error: Option<String>,
    /// 连接成功的热点名（0.3.12 起的 `connecting` 推送 / `WIFI_AUTOCONNECT_TRY`）。
    pub ssid: Option<String>,
    /// 连接成功拿到的 IP（0.3.12 起的 `connecting` 推送）。
    pub ip: Option<String>,
    /// 正在处理的序号（1 起算）：`UPLOAD_START` 第 N 个文件 / `WIFI_AUTOCONNECT_TRY` 第 N 个凭据。
    pub index: Option<u32>,
    /// 总数：待上传文件数 / 已保存凭据数。
    pub count: Option<u32>,
    /// `UPLOAD_ALL` 总结帧：成功上传的文件数。
    pub uploaded: Option<u32>,
    /// `UPLOAD_ALL` 总结帧：失败的文件数（>0 时失败文件保留在卡上）。
    pub failed: Option<u32>,
    /// 空闲查询响应的错误补充说明（`lastMessage`，0.3.12 起）。
    pub last_message: Option<String>,
}

impl SyncEvent {
    pub(crate) fn from_payload(payload: &Value) -> Self {
        let state = payload
            .get("state")
            .and_then(Value::as_str)
            .and_then(SyncState::parse);
        let trigger = payload
            .get("trigger")
            .and_then(Value::as_str)
            .and_then(SyncTrigger::parse);
        let last_state = payload
            .get("lastState")
            .and_then(Value::as_str)
            .and_then(SyncState::parse);
        Self {
            state,
            trigger,
            current: payload
                .get("current")
                .and_then(Value::as_str)
                .map(str::to_owned),
            done: payload
                .get("done")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            total: payload
                .get("total")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            code: payload
                .get("code")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            error: payload
                .get("error")
                .and_then(Value::as_str)
                .map(str::to_owned),
            message: payload
                .get("message")
                .and_then(Value::as_str)
                .map(str::to_owned),
            last_state,
            last_error: payload
                .get("lastError")
                .and_then(Value::as_str)
                .map(str::to_owned),
            ssid: payload
                .get("ssid")
                .and_then(Value::as_str)
                .map(str::to_owned),
            ip: payload.get("ip").and_then(Value::as_str).map(str::to_owned),
            index: payload
                .get("index")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            count: payload
                .get("count")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            uploaded: payload
                .get("uploaded")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            failed: payload
                .get("failed")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            last_message: payload
                .get("lastMessage")
                .and_then(Value::as_str)
                .map(str::to_owned),
        }
    }
}

/// 设备上已保存的 WiFi 凭据（`WIFI_CRED_LIST` 条目）。
///
/// 固件**不返回密码**——凭据密码不出 WiFi 模块。`last_used` 是最近一次成功
/// 连接的 Unix 秒（WiFi 0.1.3 起；此前固件用 uptime 秒、跨断电无意义），
/// `None`/`Some(0)` 表示时间未知（当时设备时钟未同步）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiCredential {
    pub ssid: String,
    #[serde(default)]
    pub last_used: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct FileEntry {
    pub index: i32,
    pub name: Option<String>,
    pub size: Option<u64>,
    #[serde(rename = "is_dir")]
    pub is_dir: Option<u8>,
    pub created_at: Option<i64>,
    /// 录音会话编号（8 位大写十六进制；主控 0.3.8 起，`.apm` 条目带同名 `.txt` 时携带）。
    /// 旧固件 / 旧文件为 `None`，调用方按时间启发式兜底。
    pub session: Option<String>,
    /// 该会话内的段序号，从 1 递增（每 10 分钟自动切片、暂停恢复都会递增；手动停止再开始是新会话）。
    pub seq: Option<u32>,
    /// 段开始时间的 Unix 秒（来自同名 `.txt` 的 `timestamp`）。`created_at` 是 FAT 修改时间
    ///（`.apm` 即切片结束时间），需要开始时间时用这个。
    pub start_at: Option<i64>,
    /// 录音时设备时钟是否已同步（与 `start_at` 同时携带；`false` 时时间不是真实日期）。
    pub synced: Option<bool>,
    /// 录音段实际采样率（Hz，来自同名 `.txt` 元数据或固件列表；如 `16000` 或历史固件 `15578`）。
    #[serde(default, alias = "sampleRate")]
    pub sample_rate: Option<u32>,
}

impl FileEntry {
    /// 本条目的录音会话标记 `(session, seq)`；旧固件或旧文件（无标记）返回 `None`。
    pub fn recording_marker(&self) -> Option<(&str, u32)> {
        Some((self.session.as_deref()?, self.seq?))
    }

    /// 派生的录音显示名，与固件上传/下载时生成的名字同规则：
    /// `synced_<unix>_<会话>_<段序号2位>.apm`（无会话标记时退回 `synced_<unix>.apm`）。
    /// 列表里的 [`FileEntry::name`] 始终是卡上原始名（上传/删除请求用），
    /// 展示用这个；旧文件（无 `start_at`/`synced`）返回 `None`。
    pub fn recording_name(&self) -> Option<String> {
        Some(generated_recording_name(
            self.synced?,
            self.start_at?,
            self.session.as_deref(),
            self.seq,
        ))
    }
}

/// 按固件同款规则拼出录音生成名：`<synced|nosync>_<unix秒>.apm`，
/// 带会话标记时 `<前缀>_<unix秒>_<会话>_<段序号2位>.apm`（段序号补零 2 位便于排序）。
pub fn generated_recording_name(
    synced: bool,
    timestamp: i64,
    session: Option<&str>,
    seq: Option<u32>,
) -> String {
    let prefix = if synced { "synced" } else { "nosync" };
    match (session, seq) {
        (Some(session), Some(seq)) => {
            format!("{prefix}_{timestamp}_{session}_{seq:02}.apm")
        }
        _ => format!("{prefix}_{timestamp}.apm"),
    }
}

/// 经时间轴重建辅助处理后的文件列表条目。
///
/// 正常单调递增会话或无会话标记的条目保持 `effective_start_at = entry.start_at` 且
/// `reconstructed = false`；若同 `session` 下检测到 24-bit RTC 1024s 回绕等时间戳倒退/折叠异常，
/// 则以首段可信 `start_at` 为锚点，按段字节长度推算后续各段 `effective_start_at` 并置
/// `reconstructed = true`。
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReconstructedFileEntry {
    pub entry: FileEntry,
    pub effective_start_at: Option<i64>,
    pub reconstructed: bool,
}

fn segment_duration_secs(entry: &FileEntry) -> i64 {
    // 16kHz 4-bit IMA ADPCM ≈ 8000 B/s，每段至少按 1 秒步进保证严格递增。
    i64::try_from((entry.size.unwrap_or(0) / 8_000).max(1)).unwrap_or(i64::MAX)
}

fn normalized_session_key(entry: &FileEntry) -> Option<String> {
    let session = entry.session.as_deref()?;
    let _seq = entry.seq?;
    if !is_valid_session_id(session) {
        return None;
    }
    Some(session.to_ascii_uppercase())
}

fn has_timeline_anomaly(group: &[&FileEntry]) -> bool {
    group.windows(2).any(|pair| {
        let prev = pair[0];
        let curr = pair[1];
        let (Some(prev_seq), Some(curr_seq)) = (prev.seq, curr.seq) else {
            return false;
        };
        if curr_seq <= prev_seq {
            return false;
        }
        let (Some(prev_start), Some(curr_start)) = (prev.start_at, curr.start_at) else {
            return false;
        };
        let prev_dur = segment_duration_secs(prev);
        curr_start < prev_start || curr_start < prev_start.saturating_add(prev_dur / 2)
    })
}

/// 按录音会话重建时间轴，修复旧固件 24-bit RTC 1024s 回绕导致的长会议时间戳折叠。
///
/// - 按 `session`（8 位 hex，大小写无关归一）分组，同组严格按 `seq` 升序；
/// - 若同组存在 `seq` 严格递增但 `start_at` 倒退（`< prev_start_at`）或前后折叠异常
///   （`start_at < prev_start_at + prev_duration_secs / 2`），且首段具备可信 `start_at` 锚点，
///   则按每段 `size / 8000` 秒（至少 1 秒）累加推算后续各段 `effective_start_at`，并标记
///   `reconstructed = true`；
/// - 正常单调递增会话与无有效 `(session, seq)` 的条目保持原 `start_at` 且 `reconstructed = false`。
pub fn reconstruct_session_timeline(entries: &[FileEntry]) -> Vec<ReconstructedFileEntry> {
    use std::collections::HashMap;

    let mut groups: HashMap<String, Vec<(usize, &FileEntry)>> = HashMap::new();
    for (idx, entry) in entries.iter().enumerate() {
        if let Some(key) = normalized_session_key(entry) {
            groups.entry(key).or_default().push((idx, entry));
        }
    }

    let mut rebuilt_groups: HashMap<String, Vec<ReconstructedFileEntry>> =
        HashMap::with_capacity(groups.len());
    for (key, mut members) in groups {
        members.sort_by_key(|(idx, entry)| (entry.seq.unwrap_or(u32::MAX), *idx));
        let ordered: Vec<&FileEntry> = members.iter().map(|(_, entry)| *entry).collect();
        let anomaly = has_timeline_anomaly(&ordered);
        let anchor = ordered.first().and_then(|first| first.start_at);

        let rebuilt = if anomaly && let Some(mut cursor) = anchor {
            ordered
                .into_iter()
                .enumerate()
                .map(|(pos, entry)| {
                    let item = ReconstructedFileEntry {
                        entry: entry.clone(),
                        effective_start_at: Some(cursor),
                        reconstructed: pos > 0,
                    };
                    cursor = cursor.saturating_add(segment_duration_secs(entry));
                    item
                })
                .collect()
        } else {
            ordered
                .into_iter()
                .map(|entry| ReconstructedFileEntry {
                    entry: entry.clone(),
                    effective_start_at: entry.start_at,
                    reconstructed: false,
                })
                .collect()
        };
        rebuilt_groups.insert(key, rebuilt);
    }

    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        if let Some(key) = normalized_session_key(entry) {
            if let Some(group_items) = rebuilt_groups.remove(&key) {
                out.extend(group_items);
            }
        } else {
            out.push(ReconstructedFileEntry {
                entry: entry.clone(),
                effective_start_at: entry.start_at,
                reconstructed: false,
            });
        }
    }
    out
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct WifiNetwork {
    pub index: i32,
    pub ssid: Option<String>,
    pub rssi: Option<i16>,
    pub encryption: Option<String>,
}

/// `WIFI_STATUS`。三个必填字段加 `serde(default)`：旧 WiFi 固件的响应可能缺字段。
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct WifiStatus {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub connected: bool,
    pub mode: Option<String>,
    pub ssid: Option<String>,
    pub ip: Option<String>,
    pub rssi: Option<i16>,
    /// 模块固件实时版本（WiFi 0.1.0 起 `WIFI_STATUS` 自带；旧固件为 `None`，
    /// 那时只能看 `BASE_INFO.wifiVersion`——那是主控的缓存）。
    pub version: Option<String>,
    #[serde(default, rename = "versionCode")]
    pub version_code: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AccessPointInfo {
    pub status: Option<String>,
    pub active: Option<bool>,
    pub ssid: Option<String>,
    pub password: Option<String>,
    pub ip: Option<String>,
    pub clients: Option<u32>,
    pub uptime: Option<u64>,
    #[serde(rename = "webServerRunning")]
    pub web_server_running: Option<bool>,
    #[serde(rename = "webPort")]
    pub web_port: Option<u16>,
    pub code: Option<i32>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AccessPointFileEntry {
    pub name: String,
    pub size: u64,
    #[serde(rename = "sizeFormatted")]
    pub size_formatted: Option<String>,
    pub timestamp: Option<i64>,
    pub date: Option<String>,
    /// 录音会话编号（语义同 [`FileEntry::session`]；WiFi 0.1.2 起 `/api/files` 携带）。
    pub session: Option<String>,
    /// 该会话内的段序号（语义同 [`FileEntry::seq`]）。
    pub seq: Option<u32>,
    /// 段开始时间的 Unix 秒（来自同名 `.txt`；仅当条目带标记时有意义）。
    #[serde(rename = "startAt")]
    pub start_at: Option<i64>,
    /// 录音时设备时钟是否已同步（WiFi 0.1.2 起 `/api/files` 携带）。
    pub synced: Option<bool>,
}

impl AccessPointFileEntry {
    /// 本条目的录音会话标记 `(session, seq)`；旧固件或旧文件（无标记）返回 `None`。
    pub fn recording_marker(&self) -> Option<(&str, u32)> {
        Some((self.session.as_deref()?, self.seq?))
    }

    /// 派生的录音显示名，规则与语义同 [`FileEntry::recording_name`]。
    pub fn recording_name(&self) -> Option<String> {
        Some(generated_recording_name(
            self.synced?,
            self.start_at?,
            self.session.as_deref(),
            self.seq,
        ))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccessPointFilePage {
    pub total: u32,
    pub page: u32,
    pub page_size: u32,
    pub total_pages: u32,
    pub files: Vec<AccessPointFileEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccessPointDeviceInfo {
    pub version: String,
    pub version_code: u32,
    pub chip_model: String,
    pub free_heap: u64,
    pub uptime: u64,
    pub current_time: String,
    pub timestamp: i64,
    pub sd_card: AccessPointSdCardStatus,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AccessPointSdCardStatus {
    pub available: bool,
}

/// `GET /api/ota/check`：AP 模式下 ESP32 当前固件信息（设备无外网，不含最新版本）。
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccessPointOtaStatus {
    pub current_version: String,
    pub current_version_code: u32,
    pub chip_model: String,
    pub free_heap: u64,
    pub ota_ready: bool,
}

/// `POST /api/ota/upload` 的响应。成功时 ESP32 在回复后 3 秒自行重启（热点随之重启）。
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AccessPointOtaUpload {
    pub success: bool,
    pub message: Option<String>,
    /// 写入的固件字节数。
    pub size: Option<u64>,
    /// 设备侧对写入数据计算的 sha256（WiFi 0.1.1 起；与本地固件哈希对账）。
    pub sha256: Option<String>,
    pub restart: Option<bool>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessPointDownloadedFile {
    pub requested_path: String,
    pub bytes_written: u64,
    pub content_type: Option<String>,
    /// 固件在 `Content-Disposition` 里给出的建议文件名（有同名 `.txt` 时为
    /// `synced_<timestamp>.apm` / `nosync_<timestamp>.apm`，否则为原名）。
    pub suggested_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ModuleCheck {
    pub key: String,
    pub result: bool,
}

/// `OTA_WIFI_CHECK` 的结果：ESP32 向 `api_url` + `ota_path`
/// 拉取版本信息后，告知是否有新固件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WifiOtaCheck {
    pub update_available: bool,
}

/// [`crate::DyjDevice::check_and_update_wifi_firmware`] 的结果。
#[derive(Debug, Clone)]
pub enum WifiOnlineOtaOutcome {
    /// 设备已是最新（服务器 versionCode 不高于设备），未发起升级。
    UpToDate,
    /// 升级已走到终态：`Success` 后 ESP32 自行重启进新固件。
    Finished(OtaProgress),
}

/// WiFi 模块 OTA 状态机（`OTA_WIFI_STATUS` 响应与 `OTA_WIFI_PROCESS` 推送共用）。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize, Default)]
#[serde(from = "String", into = "String")]
pub enum OtaStatus {
    #[default]
    Idle,
    Checking,
    UpdateAvailable,
    Downloading,
    /// 下载并写入成功；ESP32 随即自行重启（AP 会重新启动）。
    Success,
    Failed,
    /// 未来固件新增的状态，原字符串保留。
    Other(String),
}

impl OtaStatus {
    pub fn wire_name(&self) -> &str {
        match self {
            Self::Idle => "IDLE",
            Self::Checking => "CHECKING",
            Self::UpdateAvailable => "UPDATE_AVAILABLE",
            Self::Downloading => "DOWNLOADING",
            Self::Success => "SUCCESS",
            Self::Failed => "FAILED",
            Self::Other(name) => name,
        }
    }

    pub fn parse(text: &str) -> Self {
        match text {
            "IDLE" => Self::Idle,
            "CHECKING" => Self::Checking,
            "UPDATE_AVAILABLE" => Self::UpdateAvailable,
            "DOWNLOADING" => Self::Downloading,
            "SUCCESS" => Self::Success,
            "FAILED" => Self::Failed,
            other => Self::Other(other.to_owned()),
        }
    }

    /// 升级流程是否已结束（成功或失败）。
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Success | Self::Failed)
    }
}

impl From<String> for OtaStatus {
    fn from(text: String) -> Self {
        Self::parse(&text)
    }
}

impl From<OtaStatus> for String {
    fn from(status: OtaStatus) -> Self {
        match status {
            OtaStatus::Other(name) => name,
            known => known.wire_name().to_owned(),
        }
    }
}

impl std::fmt::Display for OtaStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.wire_name())
    }
}

/// OTA 进度。下载阶段 `progress`/`total` 为字节数，`percentage` 0–100；
/// 固件每满 5% 推一条 `OTA_WIFI_PROCESS`。
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct OtaProgress {
    pub status: OtaStatus,
    pub progress: u64,
    pub total: u64,
    pub percentage: u8,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct CommandResponse {
    pub code: Option<i32>,
    pub message: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakenFile {
    pub name: String,
    pub bytes_written: u64,
}

/// 设备主动上报的事件，经 [`crate::DyjDevice::subscribe_events`] 广播。
#[derive(Debug, Clone)]
pub enum DeviceEvent {
    /// 按键完成了一个手势（`BTN_CLICK`）。
    Button(ButtonEvent),
    /// 侧边开关被拨动（`TOGGLE_SWITCH`）。
    ToggleSwitch(ToggleSwitchEvent),
    /// 录音开始/停止/出错（`RECORD_STATUS` 推送，带 `reason`）。
    /// 主动查询 `record_status()` 的响应同样会经此广播，但没有 `reason`。
    RecordStatus(RecordStatus),
    WifiNetwork(WifiNetwork),
    WifiOff(CommandResponse),
    UploadComplete(CommandResponse),
    WifiOtaProgress(OtaProgress),
    AccessPointReady(CommandResponse),
    /// 电源管理通知（关机倒计时等），见 [`PowerEvent`]。
    Power(PowerEvent),
    /// 一键同步进度/结果（`SYNC_STATUS` / `UPLOAD_PROGRESS` /
    /// `WIFI_AUTOCONNECT` 三种帧统一映射，主控 0.3.9 / WiFi 0.1.3 起）。
    Sync(SyncEvent),
    /// 认得命令名但载荷无法按已知结构解析（如未来固件新增的按键手势），
    /// 或无命令封装且 `type` 未知的裸 JSON——后者 `command` 为空字符串。
    Unhandled {
        command: String,
        payload: Value,
    },
}

/// 固件按同名 `.txt` 的时间戳给录音起的名字：`synced_<unix秒>.apm` / `nosync_<unix秒>.apm`。
///
/// BLE 取走时 `FILE_UPLOAD` 的 start 帧 `name`、AP 下载时 `Content-Disposition` 的
/// filename 都遵循该规则（`.txt` 缺失时固件退回原名，此时解析得到 `None`）。
/// `synced == false` 表示录音时设备时钟未同步，`timestamp` 不能当真实日期用。
///
/// 主控 0.3.8 起，`.txt` 带会话标记时名字扩展为
/// `synced_<unix秒>_<会话8hex>_<段序号>.apm`；[`RecordingStamp::parse`] 忽略尾部标记仍然可用，
/// 完整解析见 [`RecordingSegmentName`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingStamp {
    pub timestamp: i64,
    pub synced: bool,
}

/// 拆出 `synced_` / `nosync_` 前缀后的时间戳与剩余尾部（如 `A1B2C3D4_02`）。
fn split_recording_name(name: &str) -> Option<(bool, i64, &str)> {
    let stem = name.rsplit('/').next().unwrap_or(name);
    let stem = stem
        .strip_suffix(".apm")
        .or_else(|| stem.strip_suffix(".APM"))
        .unwrap_or(stem);
    let (synced, rest) = if let Some(rest) = stem.strip_prefix("synced_") {
        (true, rest)
    } else {
        (false, stem.strip_prefix("nosync_")?)
    };
    let digits_end = rest.find('_').unwrap_or(rest.len());
    let timestamp = rest[..digits_end].parse::<i64>().ok()?;
    Some((synced, timestamp, &rest[digits_end..]))
}

impl RecordingStamp {
    /// 从固件文件名解析；不符合规则（如原始 `XXXXXXXX.APM`）返回 `None`。
    /// 带会话标记的扩展名也能解析（尾部标记被忽略，完整解析用 [`RecordingSegmentName::parse`]）。
    pub fn parse(name: &str) -> Option<Self> {
        let (synced, timestamp, _) = split_recording_name(name)?;
        Some(Self { timestamp, synced })
    }
}

/// 带会话标记的录音名解析结果：`(session, seq)` + 基础时间戳。
///
/// 兼容两种格式：
/// - `synced_<unix秒>.apm`（旧固件）→ `session`/`seq` 为 `None`
/// - `synced_<unix秒>_<会话8hex>_<段序号>.apm`（主控 0.3.8 / WiFi 0.1.2 起）
///
/// 尾部不符合标记格式时同样降级为 `None`（不整体失败），便于对旧文件宽松处理。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingSegmentName {
    pub stamp: RecordingStamp,
    pub session: Option<String>,
    pub seq: Option<u32>,
}

impl RecordingSegmentName {
    pub fn parse(name: &str) -> Option<Self> {
        let (synced, timestamp, tail) = split_recording_name(name)?;
        let stamp = RecordingStamp { timestamp, synced };

        let Some(tail) = tail.strip_prefix('_') else {
            // 旧格式没有尾部标记
            return Some(Self {
                stamp,
                session: None,
                seq: None,
            });
        };
        let mut parts = tail.splitn(2, '_');
        let session = parts.next()?;
        let seq = parts.next();

        // 会话编号：8 位十六进制（大小写均可，规范输出为大写）
        if session.len() != 8 || !session.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(Self {
                stamp,
                session: None,
                seq: None,
            });
        }
        let seq = match seq {
            Some(seq) if !seq.is_empty() => match seq.parse::<u32>() {
                Ok(seq) => Some(seq),
                Err(_) => {
                    return Some(Self {
                        stamp,
                        session: None,
                        seq: None,
                    });
                }
            },
            _ => None,
        };
        Some(Self {
            stamp,
            session: Some(session.to_ascii_uppercase()),
            seq,
        })
    }
}

/// 校验会话编号格式：恰好 8 位十六进制（发送给固件前使用；固件对非法值直接拒绝）。
pub fn is_valid_session_id(session: &str) -> bool {
    session.len() == 8 && session.chars().all(|c| c.is_ascii_hexdigit())
}

/// 生成一个新的会话编号（8 位大写十六进制，取自 UUID v4）。
///
/// 用 [`crate::DyjDevice::start_recording_with_session`] 发起录音时由调用方生成传入；
/// 不传则固件自行随机生成，实际值以后续 `RECORD_STATUS` 推送为准。
pub fn new_session_id() -> String {
    let bytes = uuid::Uuid::new_v4().into_bytes();
    format!(
        "{:08X}",
        u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    )
}

#[cfg(test)]
mod recording_stamp_tests {
    use super::{
        AccessPointFileEntry, FileEntry, RecordingSegmentName, RecordingStamp, is_valid_session_id,
        new_session_id, reconstruct_session_timeline,
    };

    #[test]
    fn parses_firmware_timestamp_names() {
        assert_eq!(
            RecordingStamp::parse("synced_1792392529.apm"),
            Some(RecordingStamp {
                timestamp: 1792392529,
                synced: true
            })
        );
        assert_eq!(
            RecordingStamp::parse("/nosync_42.APM"),
            Some(RecordingStamp {
                timestamp: 42,
                synced: false
            })
        );
    }

    #[test]
    fn rejects_raw_device_names() {
        assert_eq!(RecordingStamp::parse("059F19DF.APM"), None);
        assert_eq!(RecordingStamp::parse("synced_abc.apm"), None);
        assert_eq!(RecordingStamp::parse("recording.wav"), None);
    }

    #[test]
    fn parses_extended_segment_names() {
        // 新格式：synced_<ts>_<session8>_<seq>.apm（主控 0.3.8 起）
        let name = RecordingSegmentName::parse("synced_1792392529_A1B2C3D4_02.apm").unwrap();
        assert_eq!(name.stamp.timestamp, 1792392529);
        assert!(name.stamp.synced);
        assert_eq!(name.session.as_deref(), Some("A1B2C3D4"));
        assert_eq!(name.seq, Some(2));

        // 小写会话编号规范成大写
        let name = RecordingSegmentName::parse("/nosync_42_a1b2c3d4_1.apm").unwrap();
        assert!(!name.stamp.synced);
        assert_eq!(name.session.as_deref(), Some("A1B2C3D4"));
        assert_eq!(name.seq, Some(1));

        // 旧格式：session/seq 为 None，但整体解析成功
        let name = RecordingSegmentName::parse("synced_1792392529.apm").unwrap();
        assert_eq!(name.session, None);
        assert_eq!(name.seq, None);

        // 尾部不是合法标记：降级为 None 而不是失败
        let name = RecordingSegmentName::parse("synced_1792392529_hello.apm").unwrap();
        assert_eq!(name.session, None);
        assert_eq!(name.seq, None);

        // 原始设备名仍然整体失败
        assert_eq!(RecordingSegmentName::parse("059F19DF.APM"), None);
    }

    #[test]
    fn file_entry_marker_requires_both_fields() {
        let entry: FileEntry = serde_json::from_str(
            r#"{"index":0,"name":"A1B2C3D4.APM","session":"A1B2C3D4","seq":3}"#,
        )
        .unwrap();
        assert_eq!(entry.recording_marker(), Some(("A1B2C3D4", 3)));

        // 旧固件条目（无新字段）→ None；start_at 缺省也为 None
        let entry: FileEntry =
            serde_json::from_str(r#"{"index":0,"name":"059F19DF.APM","size":10,"is_dir":0}"#)
                .unwrap();
        assert_eq!(entry.recording_marker(), None);
        assert_eq!(entry.session, None);
        assert_eq!(entry.start_at, None);
    }

    #[test]
    fn recording_name_matches_firmware_rule() {
        // 完整条目 → 与固件上传名一致
        let entry: FileEntry = serde_json::from_str(
            r#"{"index":0,"name":"A1B2C3D4.APM","start_at":1792392529,"synced":true,"session":"A1B2C3D4","seq":1}"#,
        )
        .unwrap();
        assert_eq!(
            entry.recording_name().as_deref(),
            Some("synced_1792392529_A1B2C3D4_01.apm")
        );

        // 未同步时钟 → nosync 前缀；seq 补零 2 位
        let entry: FileEntry = serde_json::from_str(
            r#"{"index":1,"name":"059F19DF.APM","start_at":42,"synced":false,"session":"059F19DF","seq":12}"#,
        )
        .unwrap();
        assert_eq!(
            entry.recording_name().as_deref(),
            Some("nosync_42_059F19DF_12.apm")
        );

        // 旧 txt（有时间戳无会话标记）→ 旧格式名
        let entry: FileEntry = serde_json::from_str(
            r#"{"index":2,"name":"059F19DF.APM","start_at":1792392529,"synced":true}"#,
        )
        .unwrap();
        assert_eq!(
            entry.recording_name().as_deref(),
            Some("synced_1792392529.apm")
        );

        // 缺 synced / start_at → None（不给猜测的前缀）
        let entry: FileEntry = serde_json::from_str(
            r#"{"index":3,"name":"059F19DF.APM","start_at":42,"session":"059F19DF","seq":1}"#,
        )
        .unwrap();
        assert_eq!(entry.recording_name(), None);

        // AP 条目同样可派生
        let ap: AccessPointFileEntry = serde_json::from_str(
            r#"{"name":"A1B2C3D4.APM","size":1,"startAt":1792392529,"synced":true,"session":"A1B2C3D4","seq":3}"#,
        )
        .unwrap();
        assert_eq!(
            ap.recording_name().as_deref(),
            Some("synced_1792392529_A1B2C3D4_03.apm")
        );
    }

    #[test]
    fn session_id_helpers() {
        assert!(is_valid_session_id("A1B2C3D4"));
        assert!(is_valid_session_id("00000000"));
        assert!(!is_valid_session_id("A1B2C3D")); // 7 位
        assert!(!is_valid_session_id("A1B2C3D4X")); // 9 位
        assert!(!is_valid_session_id("A1B2C3D4 ")); // 含空格
        let id = new_session_id();
        assert!(is_valid_session_id(&id), "生成的编号应可通过校验: {id}");
    }

    #[test]
    fn normal_monotonic_session_is_untouched_by_timeline_reconstruction() {
        let base = 1_792_392_500_i64;
        let entries = vec![
            FileEntry {
                index: 2,
                name: Some("SEG002.APM".into()),
                size: Some(4_800_000),
                is_dir: Some(0),
                session: Some("A1B2C3D4".into()),
                seq: Some(2),
                start_at: Some(base + 600),
                synced: Some(true),
                ..Default::default()
            },
            FileEntry {
                index: 1,
                name: Some("SEG001.APM".into()),
                size: Some(4_800_000),
                is_dir: Some(0),
                session: Some("a1b2c3d4".into()),
                seq: Some(1),
                start_at: Some(base),
                synced: Some(true),
                ..Default::default()
            },
            FileEntry {
                index: 3,
                name: Some("LEGACY.APM".into()),
                size: Some(16_000),
                is_dir: Some(0),
                start_at: Some(base - 1_000),
                ..Default::default()
            },
        ];

        let rebuilt = reconstruct_session_timeline(&entries);
        assert_eq!(rebuilt.len(), 3);
        assert_eq!(rebuilt[0].entry.seq, Some(1));
        assert_eq!(rebuilt[1].entry.seq, Some(2));
        assert_eq!(rebuilt[0].effective_start_at, Some(base));
        assert_eq!(rebuilt[1].effective_start_at, Some(base + 600));
        assert_eq!(rebuilt[2].effective_start_at, Some(base - 1_000));
        assert!(rebuilt.iter().all(|item| !item.reconstructed));
    }

    #[test]
    fn parses_sample_rate_metadata_with_snake_and_camel_aliases() {
        let entry_snake: FileEntry =
            serde_json::from_str(r#"{"index":0,"name":"A.APM","sample_rate":15578}"#).unwrap();
        assert_eq!(entry_snake.sample_rate, Some(15_578));

        let entry_camel: FileEntry =
            serde_json::from_str(r#"{"index":1,"name":"B.APM","sampleRate":16000}"#).unwrap();
        assert_eq!(entry_camel.sample_rate, Some(16_000));

        let entry_none: FileEntry = serde_json::from_str(r#"{"index":2,"name":"C.APM"}"#).unwrap();
        assert_eq!(entry_none.sample_rate, None);

        let info_camel: super::DeviceInfo = serde_json::from_str(
            r#"{"version":"0.3.20","versionCode":320,"deviceId":"id","deviceName":"DYJV2","timestamp":1,"sampleRate":16000}"#,
        )
        .unwrap();
        assert_eq!(info_camel.sample_rate, Some(16_000));

        let info_snake: super::DeviceInfo = serde_json::from_str(
            r#"{"version":"0.3.19","versionCode":319,"deviceId":"id","deviceName":"DYJV2","timestamp":1,"sample_rate":15578}"#,
        )
        .unwrap();
        assert_eq!(info_snake.sample_rate, Some(15_578));
    }

    #[test]
    fn reconstructs_25_segment_1024s_wrapped_meeting_strictly_increasing() {
        let anchor = 1_792_372_020_i64; // 09:07:00
        let segment_secs = 600_u64;
        let segment_bytes = segment_secs * 8_000;

        // 构造 25 段（4 小时+）会议，固件 24-bit RTC 每 1024s 回绕折叠，且目录顺序打乱
        let mut entries: Vec<FileEntry> = (1_u32..=25)
            .map(|seq| {
                let elapsed = i64::from(seq - 1) * segment_secs as i64;
                let wrapped_start = anchor + (elapsed % 1024);
                FileEntry {
                    index: seq as i32,
                    name: Some(format!("SEG_{seq:02}.APM")),
                    size: Some(segment_bytes),
                    is_dir: Some(0),
                    session: Some(if seq % 2 == 0 { "abcd1234" } else { "ABCD1234" }.into()),
                    seq: Some(seq),
                    start_at: Some(wrapped_start),
                    synced: Some(true),
                    ..Default::default()
                }
            })
            .collect();
        entries.reverse();

        let rebuilt = reconstruct_session_timeline(&entries);
        assert_eq!(rebuilt.len(), 25);
        assert!(!rebuilt[0].reconstructed);
        assert_eq!(rebuilt[0].effective_start_at, Some(anchor));

        let mut prev_ts = rebuilt[0].effective_start_at.unwrap();
        for (idx, item) in rebuilt.iter().enumerate().skip(1) {
            assert_eq!(item.entry.seq, Some((idx + 1) as u32));
            assert!(
                item.reconstructed,
                "segment {} should be marked reconstructed",
                idx + 1
            );
            let ts = item.effective_start_at.unwrap();
            assert!(
                ts > prev_ts,
                "segment {} timestamp {ts} must strictly exceed prev {prev_ts}",
                idx + 1
            );
            assert_eq!(ts, anchor + (idx as i64) * segment_secs as i64);
            prev_ts = ts;
        }
    }
}

#[cfg(test)]
mod ota_status_tests {
    use super::{OtaStatus, WifiFirmwareVersion};

    #[test]
    fn parses_firmware_vocabulary_and_keeps_unknown_values() {
        assert_eq!(OtaStatus::parse("DOWNLOADING"), OtaStatus::Downloading);
        assert_eq!(
            OtaStatus::parse("UPDATE_AVAILABLE"),
            OtaStatus::UpdateAvailable
        );
        assert_eq!(
            OtaStatus::parse("VERIFYING"),
            OtaStatus::Other("VERIFYING".into())
        );
        assert!(OtaStatus::Success.is_terminal());
        assert!(OtaStatus::Failed.is_terminal());
        assert!(!OtaStatus::Downloading.is_terminal());
        assert_eq!(
            serde_json::from_str::<OtaStatus>("\"FAILED\"").unwrap(),
            OtaStatus::Failed
        );
        assert_eq!(
            serde_json::to_string(&OtaStatus::Checking).unwrap(),
            "\"CHECKING\""
        );
    }

    #[test]
    fn wifi_firmware_version_ble_kv_roundtrip() {
        let ver = WifiFirmwareVersion::new("0.1.4", 104).unwrap();
        let encoded = ver.encode_ble_kv();
        assert_eq!(encoded, "0.1.4:104");
        assert_eq!(WifiFirmwareVersion::parse_ble_kv(&encoded), Some(ver));
        assert_eq!(WifiFirmwareVersion::parse_ble_kv(""), None);
        assert_eq!(WifiFirmwareVersion::parse_ble_kv("0.1.4:0"), None);
        assert_eq!(WifiFirmwareVersion::parse_ble_kv(":104"), None);
        assert_eq!(WifiFirmwareVersion::new(" ", 104), None);
    }
}
