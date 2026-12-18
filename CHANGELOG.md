# reai-card-sdk 更新日志

版本号独立于主控固件（nRF `v0.3.x` / WiFi `v0.0.x`）；SDK 与固件的协议对应关系见
[`docs/protocol-support.md`](docs/protocol-support.md)。

## 0.0.12（2026-12-18）

- 二代卡改用主站正式 OTA 清单。新增 `OtaInfo::latest`，下载前重新核对，拒绝旧站、重定向、版本不匹配和跨模块文件。
- `fetch`、`fetch_with_path` 保留原签名，非主站 URL 和自定义 OTA 路径会返回错误。旧卡可在本地控制台显式配置主站。录音上传由用户指定接收地址。

## 0.0.11（2026-11-26）

配套固件 **主控 0.3.20 + WiFi 0.1.5**（已真机验证）。**新增两个事件变体，其余 API 无变化**；对 `PowerEvent` 做穷尽 `match` 的代码需要补分支。

**新增**：

- `PowerEvent::LowBattery { critical, level, voltage }`：主控 0.3.20 未在充电且电量 ≤10% 时推送；`critical=true` 表示设备已优雅停录并拒绝新开录。
- `PowerEvent::ChargeFull { level, voltage }`：主控 0.3.20 每次充电结束时推送（电量已高，提示拔充电器）。

**与 0.0.10 里类型化配置的对应关系（固件侧已调整，2026-11-26 真机验证后）**：

- `set_mic_gain` / `mic_gain`：固件仍支持，但**默认是 0 dB，且不建议设成非 0 dB**——实测所有非 0 dB 档位都带固定的直流偏移（+8 dB 时直流占满刻度 77%），会削顶。
- `set_silence_stop_minutes` / `silence_stop_minutes`：固件 **0.3.20 已移除静音自动停录**（固定阈值判断不了静音），这两个接口写进去的配置不再有任何效果。
- `local_only` / `set_local_only`（全局开关）：固件改为**按单次录音**打标记——`RECORD` / `RECORD_START` 带 `local_only:true`（该次录音的分片旁车写 `local_only:true`，WiFi 不上传、不删除，蓝牙取走不受限），全局开关不再生效；SDK 尚无发送该参数的方法。

**内部**：

- 测试工具：连接/扫描默认时长 5s → 15s，`dyj_web` 连接前扫描 2s → 12s（主控 ≥0.3.19 空闲广播间隔 1s，短窗口在 macOS 上经常扫不到）。
- 修复 `cargo fmt` / `cargo clippy -D warnings` 在测试工具示例里的报错（`dyj_segment_test` 的通过/失败计数改为收尾按汇总统计）。
- `server-protocol.md` §3.2：上传回执校验契约（`x-sha256` 头、2xx 且回执校验通过才删源、失败重发说明）。

## 0.0.10（2026-11-26）

配套固件：兼容历史主控 `<=0.3.19`（支持频偏与 1024s 回绕补偿），推荐搭配主控 `0.3.20` + Wi-Fi `0.1.5`。

**修复与新增**：

- **Windows 11 BLE 扫描修复**：`DeviceManager::scan` / `scan_dfu_targets` 统一使用 `ScanFilter::default()` + `adapter.events()` 聚合与纯函数匹配（`match_card_candidate` / `match_dfu_candidate`），解决 Windows WinRT 按 UUID 过滤丢弃广播名导致返回 0 台的问题。
- **音频预处理、历史采样率重采样与元数据透传**：`DeviceInfo` 与 `FileEntry` 新增 `sample_rate: Option<u32>`；新增 `AudioProcessOptions`、`condition_speech_samples`（去直流 + 噪声门控语音增益 + 软限幅）、`resample_linear_i16`、`process_pcm_samples`、`apm_to_wav_with_options`。
- **24-bit RTC 1024s 回绕时间轴重建**：新增 `reconstruct_session_timeline` 与 `ReconstructedFileEntry`，按 `session` + `seq` 修复倒退切片的 `effective_start_at`。
- **类型化设备配置**：`DyjDevice` 新增 `mic_gain` / `set_mic_gain`、`silence_stop_minutes` / `set_silence_stop_minutes`、`local_only` / `set_local_only`。
- **`dyj_cli --json` 与 `decode` 增强**：支持全局 `--json` 结构化输出，以及 `decode --normalize --source-rate <hz>`。
- **官方 Python 绑定子包 `python/`**：基于 PyO3 `abi3-py310` + `maturin`，暴露扫描、连接、文件/时间轴重建、音频转码调理与 AP 快传客户端。

## 0.0.9（2026-11-12）

配套固件不变（主控 ≥0.3.13 / WiFi 0.1.4）。**纯工具与诊断增强，库 API 无变化**，0.0.8 消费方无需升级。

**新增**：

- `dyj_cli` 新增 `take-oldest [output]` 命令——`FILE_UPLOAD_OLDEST` 的命令行验证入口（设备自选最旧的（非正在录的）`.APM` 传回并删除）。
- 新增 `dyj_take_probe` 探针示例：取最旧超时后于同一连接内探测链路/设备存活，用于 BLE 丢帧排查。
- take 传输异常时打印**收尾诊断**：已收/预期字节差额——一行日志即可区分「数据缺失」与「仅 end 帧丢失」（0.3.17 `NRF_ERROR_RESOURCES` 丢帧根因即由此法定位，方法论见固件仓 `docs/updates/v0.3.17-wifi0.1.4.md`）。

## 0.0.8（2026-11-12）

配套固件 **主控 0.3.13（录音分片时长可配 + FILE_UPLOAD_OLDEST）+ WiFi 0.1.4（无改动）**；固件分支 `feature/segment-upload-oldest`。
**面向消费方的说明见 [`docs/release-0.0.8.md`](docs/release-0.0.8.md)**。**真机回归通过**（60s 切片精确、录音中取最旧不影响录音、传完即删；回归脚本沉淀为 `examples/dyj_segment_test.rs` / `dyj_record_watch.rs`）。

**新增**：

- **录音分片时长可配**（主控 ≥0.3.13）：`start_recording_with_duration(secs)` → `RECORD_START {"duration":<秒>}`；固件下限 10 秒（更低钳到 10），成功响应 `extra.duration` 带实际生效值。不带参数的 `start_recording` / `start_recording_with_session` 维持固件当前值（默认 600 秒）；旧固件忽略该参数，行为不变。
- **蓝牙取最旧文件**（主控 ≥0.3.13）：`take_oldest_file_to(writer)` / `take_oldest_file_to_dir(dir)` → `FILE_UPLOAD_OLDEST`（无参帧）——设备自选 SD 上最旧的（跳过正在录写的）`.APM` 传回并删除源 `.APM/.TXT`，传输流程与 `take_file_to` 一致（start/binary/end + 字节校验 + 改名跟随）。SD 无可传文件时设备回 fail，源文件保留可重试；上传节奏完全由调用方控制。
- **内部**：`take_file_to`/`take_file_to_dir` 的传输与落盘逻辑抽为 `take_file_core`/`take_to_dir_core`（帧匹配跟随命令字），新旧指令共用同一套状态机。
- dyj_web：录音区新增分片秒数输入（RECORD_START 自动携带）、文件区新增「取最旧（0.3.13+）」按钮（`/api/take-oldest`）。

## 0.0.7（2026-11-11）

配套固件 **主控 0.3.12 + WiFi 0.1.4（一键同步过程事件细化）**；协议设计见固件仓 `docs/SYNC_UPLOAD.md`。
**面向消费方的详细说明（事件序列示例/字段表/兼容性矩阵/升级清单）见 [`docs/release-0.0.7.md`](docs/release-0.0.7.md)**。

**新增**：

- **一键同步过程事件细化**（主控 ≥0.3.12 / WiFi ≥0.1.4；均为可选字段/新帧，旧固件互配不炸）：
  - `SyncEvent` 新增可选字段 `ssid` / `ip` / `index` / `count` / `uploaded` / `failed` / `last_message`——连接成功的 `connecting` 推送带热点名与 IP；空闲查询响应带 `lastMessage`。
  - 新帧映射：`WIFI_AUTOCONNECT_TRY`（正在试第 N/M 个已存 WiFi，消除逐凭据尝试盲等）→ Connecting + `message`/`done`/`total`；`UPLOAD_START`（第 N/M 个文件开始上传）→ Uploading + `current`/`done`/`total`；`UPLOAD_ALL` 总结帧（此前被 SDK 静默丢弃）→ Closing + `uploaded`/`failed`/`total`。
  - `WIFI_AUTOCONNECT` 成功事件补 `ssid`/`ip` 字段（`message` 仍带 SSID，旧消费方式不变）。
  - `SYNC_STATUS` 的 `uploading` 帧透传失败原因细分（`message`：`HTTP 500` / `网络错误(-1)` 等，WiFi 0.1.4 起），`error`/`closing` 帧带失败细节 `message`（如 `autoconnect_timeout`，主控 0.3.12 起）。

## 0.0.6（2026-11-07）

配套固件 **主控 0.3.9 + WiFi 0.1.3（事件绑定扩展 + 设备侧一键同步 + WiFi 凭据管理）**。
固件 issue：ReAI-com/dyj-hd-v2#9；协议设计见固件仓 `docs/SYNC_UPLOAD.md` / `docs/ACTION_CONFIG.md`。

配套固件分支 `feature/sync-upload-bindings`（主控 0.3.9 / WiFi 0.1.3，编译通过，待真机验收）。

**新增**：

- **绑定输入扩展**（主控 ≥0.3.9）：`ControlInput` 新增 `Charge(ChargeEdge::{On, Off})` → KV 键 `charge_on` / `charge_off`（充电插拔边沿，5 秒采样；开机即插充电器判一次 charge_on 边沿），`ALL` 6 → 8；`ControlBindings` 新增 `charge_on` / `charge_off` 字段与预设 `auto_sync()`（仅 `charge_on: SyncUpload`，示例性质）；`RecordReason` 新增 `charge`。
- **新动作 `sync_upload`**：`ControlAction` 新增 `SyncUpload`——设备侧一键同步（开 WiFi → 自动连已存凭据 → 上传全部待传文件 → 关 WiFi，无需上位机在线），可绑定到任意输入。
- **同步事件**：`SYNC_STATUS` / `UPLOAD_PROGRESS` / `WIFI_AUTOCONNECT` 三种帧映射为 `DeviceEvent::Sync(SyncEvent)`（状态 `opening/connecting/uploading/closing/done/error` + 触发来源 + 逐文件进度 + 错误码）；`sync_status()` 查询（idle 时带 `lastState`/`lastError`，中途重连用）。
- **`start_sync()`**：触发设备侧同步，响应仅表示受理（busy → 错误）；进度走事件订阅。同步期间勿并发调用 WiFi/上传方法（ESP32 被 `UPLOAD_ALL` 阻塞）。
- **WiFi 凭据管理**（WiFi ≥0.1.3）：`list_wifi_credentials()`（流式，**不含密码**，`WifiCredential { ssid, last_used }`，0.1.3 起为真实 Unix 秒）/ `delete_wifi_credential(ssid)`。
- dyj_cli：`sync start|status`、`creds list|del <ssid>`，`controls` 接受充电输入与 `sync_upload`；dyj_web：绑定下拉 + 充电输入与 `sync_upload`、一键同步按钮与进度、已保存 WiFi 列表、**上传基址管理**（06 组「读设备配置」/「保存到设备」读写 `upload_url`，连接后自动显示设备已存值；预填改为短形式 `https://dyj2.dev.reai.com/api/upload`——服务端 `/upload/<文件名>` 按 `x-device-id` 头落盘，带 27 位设备 ID 的长 URL 会超 CONFIG 值 63 字节上限）。

## 0.0.5（2026-10-21）

配套固件 **主控 0.3.8 + WiFi 0.1.2（录音会话标记）**，同一次录音的各切片可被上位机识别与合并。tag `v0.0.5`。

**真机验证状态**：会话标记核心链路已验证（FILE_LIST 条目带 `session`/`seq`/`start_at`/`synced`、显示名与上传名解析正确；首版固件"session 键名被当值提取"的解析 bug 已修并复验）。待完整回归：跨 10 分钟切片 seq 递增、按键触发推送拿编号、STA 云上传命名、`FILE_DELETE` 成对删除。

**新增**：

- **录音会话标记**（主控 ≥0.3.8 / WiFi ≥0.1.2）：每次录音有 8 位十六进制会话编号 + 段序号（1 起，10 分钟切片、暂停恢复递增；手动停止再开始是新会话）。`FileEntry` / `AccessPointFileEntry` 新增 `session` / `seq` / `start_at`（段开始 Unix 秒；BLE `created_at` 是切片结束的 FAT 时间）/ `synced` 四个可选字段，旧固件 / 旧文件为 `None`（按时间启发式兜底）；`recording_marker()` 返回 `(session, seq)`；**`recording_name()` 派生显示名**——按固件同款规则从条目字段拼出 `synced_<unix>_<会话>_<段序号2位>.apm`（旧文件退回 `synced_<unix>.apm`，无标记返回 `None`），列表 `name` 保持卡上原始名供上传/删除请求使用。
- **`RECORD_START` 可指定会话编号**：`start_recording_with_session(session)`（8 位十六进制，本地与固件双重校验，非法直接报错不静默换随机值；`new_session_id()` 生成）。不带参数的 `start_recording` 及按键/开关触发由固件随机生成；`RECORD_START` 成功响应与 `RECORD_STATUS` started/stopped 推送都带实际生效的 `session`（`RecordStatus.session`，按键触发时 App 靠它拿到编号）。
- **上传名带会话标记**：`.txt` 带标记时生成名扩展为 `synced_<unix>_<会话>_<段序号>.apm`（BLE `FILE_UPLOAD` start 帧、AP 下载 `Content-Disposition`、STA 云上传同名规则），云接收端可按名分组；`RecordingSegmentName::parse` 解析新旧两种格式（旧格式降级 `session`/`seq` 为 `None`，`RecordingStamp::parse` 不受影响）。
- **流式文件列表**：`list_files_stream(folder, on_entry)` 每收到一条立即回调（边读边显示），固件发完（`index:-1`）才返回；`list_files` 基于它实现，行为不变。注意固件总是发完整列表，流式不能提前取消。
- **`FILE_DELETE` 成对删除**（主控 ≥0.3.8）：删 `.APM` 时同步删同名 `.TXT`，不再留孤儿旁车文件（`.mrk` 暂不处理）。
- **BLE `FILE_LIST` 不再返回 `.TXT` 旁车文件**（主控 ≥0.3.8）：其内容已并入 `.APM` 条目字段，列表里只剩录音文件（与 AP 列表一致）；按名 `take_file`/`delete_file` 仍可操作 `.TXT`。

## 0.0.4（2026-10-21）

配套固件 **WiFi 0.1.0（HTTP POST 上传）+ 主控 0.3.7（屏幕点阵显示）**，云上传启用、屏幕开放自定义内容。

**⚠️ 不兼容变更**（0.0.x 阶段、driver-v2 尚未接入）：

- ESP32 配置短键随固件 0.1.0 重命名（旧长键因 NVS 15 字符限制**从来写不进去**，无数据可迁移）：`set_sta_api_base_url`/`sta_api_base_url` 改写 `api_url`；`set_wifi_ota_info_path`/`wifi_ota_info_path` 改写 `ota_path`；**删除** `set_sta_websocket_base_url`/`sta_websocket_base_url`、`set_sta_upload_path`/`sta_upload_path`（对应固件键与 WS 上传一并移除）。
- `upload_all_via_sta(url)` 返回 `Vec<(String, Result<CommandResponse>)>`（逐文件结果，单个失败不中断）。

**新增**：

- **STA 上传启用**：`upload_file_via_sta_to(name, url)` 把 `url` 直接放进 `UPLOAD_FILE` 请求（WiFi 0.1.0 改为标准 HTTP POST 流式上传到 `<url>/<生成的文件名>`，头带 `x-filename`/`x-filesize`/`x-format: adpcm`，已激活附 `x-device-id`/`authorization`；2xx 后设备删源文件；旧固件忽略 `url` 字段）；`set_wifi_upload_url`/`wifi_upload_url` 持久化默认基址（短键 `upload_url`，需主控 ≥0.3.7 透传）；`upload_all_via_sta` 一键传完待传列表。
- **屏幕自定义内容**（主控 ≥0.3.7）：`display_show(DisplayShowRequest)` / `display_clear()`。文本模式走设备 5×8 字体（可打印 ASCII，12 字符 × 5 行，本地校验）；点阵模式接受 72×40 单色位图（360 字节，按列字节 bit0=页顶，base64 一帧传输——固件接收缓冲/命令队列 256→1024 字节就是为它扩的）。`persistent`/`timeoutMs` 控制常显与自动清屏；充电/录音等系统界面照常覆盖。中文/图形由调用方渲染成点阵（dyj_web「屏幕画布」支持手绘与中文 `fillText`，所见即所得）。导出 `DISPLAY_BITMAP_BYTES`/`DISPLAY_MAX_LINES`/`DISPLAY_LINE_CHARS`/`DISPLAY_TIMEOUT_MAX_MS`。
- `config_key_routes_to_wifi_module` 增加 `upload_url`/`api_url`/`ota_path` 精确匹配（与固件 `strip_wifi_key` 同步）。
- **`UPLOAD_FILE` 文件名统一补前导 `/`**：ESP32 的 `SD.exists` 直接拼 mountpoint 不补斜杠（`a.APM` → `/sda.APM`），而 `UPLOAD_LIST` 回的名字不带 `/`，按列表名上传在 ≤0.1.0 固件上必回"文件不存在"（真机复现）。SDK 发送前补 `/`，旧固件也能用；0.1.1 固件侧同样修复。dyj_web 连接后用 `BASE_INFO.deviceId` 预填上传基址 `https://dyj2.dev.reai.com/api/upload/<deviceId>`。
- **AP 热点本地升级完整性加固**（WiFi 0.1.1）：`AccessPointClient::upload_firmware` 随包发送 `x-firmware-size` / `x-firmware-sha256`，并核对设备回传的 `sha256`（`AccessPointOtaUpload.sha256`）。修复固件侧"残缺镜像也回成功、重启被 bootloader 静默回退"的假成功（0.1.0 真机复现：AP OTA 后版本不变）；失败响应现在带具体 `error` 原因。
- **`WIFI_STATUS` 带模块实时版本**（WiFi 0.1.0 起）：`WifiStatus.version/version_code`。这是核对升级是否生效的最直接手段——BLE 可达即可查，不受主控 `BASE_INFO.wifiVersion` 缓存影响，也不用连热点；旧固件该字段为 `None`。
- **电源通知格式统一 + 充电事件**（主控 ≥0.3.7）：固件三处电源通知从裸 JSON 改为标准 `POWER:{json}` 框架（SDK 本就双向兼容，事件形态不变）；新增充电插拔推送 `POWER:{"type":"charging","charging":bool,"level":pct}` → `PowerEvent::Charging { charging, level }`（level 可为 None）。
- dyj_cli：`display text <行1>|<行2>`、`display bitmap <360字节.bin>`、`display clear`、`uploads upload <name> [url]`、`uploads upload-all [url]`。
- dyj_web：分组 06 改「STA 上传」（基址输入 + 全部上传）；新增分组 11「屏幕」与 72×40 画布面板；端点 `POST /api/display/show|clear`、`POST /api/upload/file|all`。

**配套服务**：dyj2.dev.reai.com 新增上传接收端 `POST /api/upload/<deviceId>/<文件名>`（校验 `x-filesize`、返回 `sha256` 供对账）与 `GET /api/files/<deviceId>[/<文件名>]`，实现见固件仓库 `tools/uploadServer/`（Go 静态单文件 + systemd + nginx 反代）。

## 0.0.3（2026-10-20）

设备事件全部类型化（含按键 / 侧边开关 / 电源通知），配置与 WiFi OTA 收口，补齐三条固件升级链路（主控 Secure DFU、WiFi 模块热点本地升级、WiFi 模块在线升级），测试台新增按键/开关绑定分组、固件上传与 WiFi 在线升级专页。tag `v0.0.3`。

**真机验证状态**：信息查询、实时录音、文件录音、BLE 文件列表、AP 快传下载、按键/开关事件与绑定、配置读写、LED 已在 v0.3.6 主控 + 0.0.9 WiFi 上验证通过。**固件升级三条链路已于 2026-10-21 全部真机验收通过**（主控 DFU 完整传输含流控修复复测、WiFi 热点本地升级 1.3MB、WiFi STA 在线升级完整下载）；0.0.3 发布时标注的"实验性"解除，升级功能可正常使用。

**定位说明**：按键 / 开关在 SDK 里**只做事件传出**——固件在输入触发时先上报事件（带设备已执行的动作）再自己执行动作，业务层订阅事件做响应即可，不重放动作。随附的绑定 API 只是六个 `CONFIG_*` 键的类型化透传，**可选**：用不用、默认绑什么由业务层决定，SDK 不预设任何绑定（`ControlBindings::recorder()` 仅为示例预设）。

**⚠️ 不兼容变更**（0.0.x 阶段、driver-v2 尚未接入，一次性收口）：

- `DeviceEvent::Button(Value)` → `Button(ButtonEvent { gesture: ButtonGesture, action: ControlAction })`；`DeviceEvent::ToggleSwitch(Value)` → `ToggleSwitch(ToggleSwitchEvent { position: SwitchPosition, action })`。不认识的手势/位置不再丢弃，改为 `Unhandled { command, payload }`。
- `RecordStatus.reason: Option<String>` → `Option<RecordReason>`（`App/Button/Switch/Auto/Unknown/Other(String)`），新增 `error: Option<u32>`（录音出错推送携带）。
- `set_led(&str)` → `set_led(LedState)`（`On/Off/Toggle`，实现 `FromStr`）。
- `record_mark()` 返回 `RecordMark { filename, offset_secs }` 而非 `Value`。
- `check_wifi_ota()` 返回 `WifiOtaCheck { update_available }` 而非 `Value`；`OtaProgress.status: String` → `OtaStatus`（`Idle/Checking/UpdateAvailable/Downloading/Success/Failed/Other(String)`，`is_terminal()`）。
- `sta_upload_path()` / `sta_api_base_url()` / `sta_websocket_base_url()` 返回 `Option<String>`（`None` = 未配置，ESP32 用自身默认）。

新增：

- **按键 / 开关绑定 API**（`controls` 模块）：`control_action` / `set_control_action` / `clear_control_action` / `control_bindings` / `apply_control_bindings`，覆盖固件六个输入（`btn_single/btn_double/btn_long_press/btn_long_release/switch_on/switch_off`）与五个动作（`none/record_start/record_stop/record_toggle/record_mark`）。未配置读为 `ControlAction::None`，解绑幂等（固件 `not found` 视为成功），`ControlBindings::recorder()` 提供录音笔式预设。`ButtonGesture`/`SwitchPosition` 可直接传入（`Into<ControlInput>`）。
- **电源事件** `DeviceEvent::Power(PowerEvent)`：`ShutdownImminent { seconds }`（`SHUTDOWN` 响应后紧跟）、`DeviceWakeup`、`StartupComplete`。固件现状是**协议格式偏离**（裸 JSON，见下方修复项）；SDK 同时接受未来固件按协议格式封装的 `POWER:{json}\r\n` 文本帧，两种来源映射为同一事件。固件侧正确修法（`power_mgmt_event_handler` 改走 `app_protocol_send_event("POWER", …)`）已记入 `docs/protocol-support.md`，固件冻结仅记录。
- `config_value(key) -> Option<String>`：键不存在返回 `None` 而非错误；对 ESP32 路由键（`wifi_` 前缀 / `_wifi` 后缀，规则暴露为 `config_key_routes_to_wifi_module`）把固件回的空字符串也归一为 `None`（ESP32 对缺键回 `value:""`，nRF 回 `code 3`，两边不一致）。
- **配置快速失败**：`CONFIG_*` 对 ESP32 路由键先做模块上电预检（否则 UART 无人应答白等 10s）；键 > 31 字节 / 值 > 63 字节 / 空键在本地以 `InvalidCommand` 拒绝（超长会被 nRF 误报成 `missing key/value`），常量 `CONFIG_KEY_MAX_BYTES` / `CONFIG_VALUE_MAX_BYTES`。
- `set_wifi_ota_info_path` / `wifi_ota_info_path`：ESP32 四个配置键里最后一个未封装的（OTA 版本信息相对路径，默认 `/ota/info?mod=wifi`）。
- **WiFi OTA 编排** `update_wifi_firmware(wait)`：先订阅事件再发 `OTA_WIFI_UPDATE`，跟 `OTA_WIFI_PROCESS`（每 5% 一条）到 `Success`/`Failed` 返回最后一条进度，超时报 `Timeout{OTA_WIFI_PROCESS}`。需同一上电周期内先 `check_wifi_ota` 为 true；`Success` 后 ESP32 自重启、热点重启。真机验证与云上传同列延后（依赖 STA + `wifi_api_base_url` 服务）。
- `dyj_cli` 新增 `ota update [secs]`。
- **主控 Secure DFU 客户端**（`dfu` 模块）：Nordic 没有 Rust/桌面端 DFU 库，SDK 自带——`DfuPackage::from_zip_*` 解析 nrfutil 包（仅应用镜像）；`DfuTarget::upload` 实现 Secure DFU（Set PRN → 命令对象 init packet → 数据对象逐段 Create/写入/CRC/Execute），累计 CRC32 校验、PRN 流控、对象 CRC 不符重建（`object_retries`）、按 bootloader 偏移**续传**、扩展错误码（防降级/硬件/SoftDevice/签名）映射为 `SdkError::Dfu`；`DeviceManager::scan_dfu_targets` / `connect_dfu`（GATT 缓存断开重连一次）/ `update_main_firmware`（`OTA` → 等 `DFU_DYJ` → 连接 → 推包一条龙）。默认 `packet_size=20`、`prn=4`。**真机首测发现并修复**：bootloader 只有 `NRF_DFU_BLE_BUFFERS=8` 个接收缓冲，macOS 把 10 个无响应写塞进同一个连接事件会丢一半（PRN 回执 offset=300，前缀 CRC 正确），随后立即 Create 又撞上未排空的 flash 队列（`0x05`）——现在 PRN 默认 4、丢尾部包时按 bootloader 偏移续写（`DfuReport::rewinds`）、每次 Create / 续写前重发 Set PRN 对齐计数、Create 遇 `0x05` 当 flash 忙等 250ms 重试。新增依赖 `zip`、`crc32fast`。
- **WiFi 模块热点本地升级**：`AccessPointClient::ota_status`（`GET /api/ota/check`）与 `upload_firmware`（`POST /api/ota/upload` multipart，10 分钟上限；成功后 ESP32 3 秒自重启）。不需要外网，与在线 OTA 互补。reqwest 启用 `multipart`。
- **OTA 版本信息**（`ota` 模块）：`OtaInfo::fetch(base, OtaModule::Main|Wifi)` / `is_newer_than` / `download`——主控的版本比较归上位机（设备不检查），WiFi 的归 ESP32。
- **在线升级旧 WiFi 固件**：`check_and_update_wifi_firmware(wait)` 一步完成（固件要求 CHECK/UPDATE 同一上电周期先后执行），返回 `WifiOnlineOtaOutcome::{UpToDate, Finished(OtaProgress)}`；`OtaInfo` 的 URL 约定对齐固件（`{api_base}/ota/info?mod=…`），新增常量 `OTA_DEFAULT_API_BASE_URL` / `OTA_DEFAULT_INFO_PATH`（所有 WiFi 固件版本内置默认即 dyj2 服务，旧设备无需配置）。经历史核对写入兼容性矩阵：OTA 协议 0.0.1–0.0.9 逐字节一致、主控 v0.1.5 起透传、热点上传 0.0.4 起、`wifiVersion` 需主控 ≥0.3.5、老设备分区表风险。
- `dyj_cli` 新增 `dfu <zip> [packet_size]`（完整升级）、`dfu-scan`、`dfu-resume <zip>`、`ap ota-check` / `ap ota-upload <bin>`、`ota info <base> main|wifi`；`dyj_web` OTA 分组新增「主控 DFU 升级（选 .zip）」「WiFi 本地升级（选 .bin）」「WiFi 当前版本」，接口 `POST /api/dfu`、`GET /api/ap/ota/check`、`POST /api/ap/ota/upload`。
- Makefile 支持 `.env.local`（git 忽略）：`REAI_CARD_AP_PASSWORD` / `REAI_CARD_WIFI_SSID` / `REAI_CARD_WIFI_PASSWORD` 自动导出给 `make web`，私密配置不再需要外层包装 Makefile。
- `clear_config(key) -> bool`：幂等删除——nRF 缺键回 `code 3`、**ESP32 缺键回 `code 1 "配置删除失败"`**（与真实失败无法区分，路由键先读再删）；`clear_control_action` 改用它。`delete_config` 保持原语义。
- **命令日志打码**：`WIFI_CONNECT` 的 `password`、`AUTH_ACTIVE` 的 `code` 在 📤 日志里显示为 `***`。
- `OTA_WIFI_CHECK` 超时 10s → 30s（ESP32 现场做 TLS GET，旧固件连上路由后主循环还可能被其他网络操作占住）；`WifiStatus` 三个必填字段加 `serde(default)` 兼容旧固件缺字段。
- **`dyj_web` 新增 WiFi 在线升级专页 `/wifi-ota`**（主控制台右上角入口）：为旧固件设备设计的向导——连接设备（自动处理主控 <0.3.5 不上报模块版本）→ `WIFI_OPEN`/`WIFI_CONNECT` 连路由（含周边网络扫描、热点关闭提示）→ 读取/写回 OTA 服务器配置（默认即 dyj2，标注"通常无需改"）→ 主机侧查服务器最新版本 → `OTA_WIFI_CHECK` → 升级进度条（SSE `OTA_WIFI_PROCESS` 每 5%）→ SUCCESS 后自动检测 `WIFI_AP_START` 并重读版本；新增端点 `POST /api/wifi/open`、`POST /api/wifi/connect`、`GET/POST /api/wifi/ota/config`、`GET /api/wifi/ota/server`、`GET /api/wifi/ota/check`、`GET /api/wifi/ota/versions`、`POST /api/wifi/ota/update`、`GET /api/wifi/defaults`（测试用路由器账号由环境变量 `REAI_CARD_WIFI_SSID/PASSWORD` 注入预填，公开仓库不含凭据）。真机观察：部分 WiFi 固件连上路由后 `WIFI_STATUS` 不再应答而 `OTA_WIFI_CHECK` 正常——连接结果与状态查询解耦、检查/升级前的联网预检读不到状态时放行。
- `dyj_cli` 新增 `controls list|set|clear|preset recorder|reset`，事件打印改为可读文本；`dyj_web` 新增「08 按键 / 开关」分组（读绑定表 / 绑定 / 解绑 / 预设）与 `/api/controls*` 接口。

修复：

- **解码器识别无封装裸 JSON**：固件电源管理直接 `ble_uart_send` 写出 `{"type":"shutdown_imminent",...}`，既无命令名也无 `\r\n`；原按行解析会把它和下一帧粘成一行、两帧全丢（关机前 5 秒内若有命令响应就会超时）。现在缓冲区以 `{` 开头即按 JSON 边界切出裸对象（无需换行），余下字节照常按行解析；坏 JSON 丢到下一换行重新同步。新增解码器与设备级回归测试。

## 0.0.2（2026-10-20）

开源首发：源码迁至公开仓库 <https://github.com/ReAI-com/reai-card-sdk>（MIT），tag `v0.0.2`。AP 快传已真机验证通过（上电→连热点→列文件→下载→转 WAV）。

安全调整：**不再内置设备热点密码**（原 `AP_DEFAULT_PASSWORD` 常量移除）——HTTP 文件接口无鉴权，密码即访问凭证，不随开源 SDK 发布；应用自行从配置/设备文档获取。`dyj_web` 通过环境变量 `REAI_CARD_AP_PASSWORD` 注入显示。

真机联调修复（针对 v0.3.x 固件实测发现的问题）：

- **通知流出错立即终结挂起请求**：此前 worker 出错只发 Fault 就退出，`take_file` 等会挂满 30s 才失败；现在立刻以 `Disconnected` 返回，新增回归测试。
- **ESP32 透传命令上电预检**：`WIFI_SCAN/CONNECT/DISCONNECT`、`AP_*`、`UPLOAD_*`、`AUTH_*`、`OTA_WIFI_*` 先查 `STATE_INFO.wifiOpen`，模块断电直接返回 `WifiModulePoweredDown`（此前白等 10s 超时）。
- **AP 快传改为事件驱动 + 固定端点**：v0.3.x 固件上电自动启动 AP（固定 `DYJ-HD-AP` / `192.168.4.1:80`）且 nRF 不透传 `AP_*`；`access_point_client()` 不再查询 `AP_STATUS`，等待 `WIFI_AP_START` 事件（新增 `wait_for_ap_ready` / `access_point_ready`）后直接使用 `AP_DEFAULT_IP/PORT` 常量。`start_access_point` 等保留给带 `AP_` 透传的未来固件。HTTP 客户端建连超时 5s（电脑未连热点时快速失败而非挂到系统超时）；连接建立时模块已在供电、本次收不到就绪事件的重连场景，3s 宽限后按“AP 随上电自启”推断就绪。
- **AP 下载/删除 403 修复**：固件的目录遍历防护拒绝带前导 `/` 的 `path`（实测 `path=%2F059F19DF.APM` → 403 Invalid path）；`AccessPointClient::download_file_to/delete_file` 现在自动剥掉前导斜杠。
- **SD 卡归属预检**：`WIFI_OPEN` 后 SD 卡挂载权移交 ESP32，nRF 侧 `STORAGE`/`FILE_LIST`/`FILE_DELETE`/`FILE_CLEAR`/取走/`RECORD_START`/`RECORD_MARK` 都会 `sd not mounted`；SDK 现在先查 `STATE_INFO.wifiOpen`，模块上电时直接返回 `SdOwnedByWifiModule`（提示先 `close_wifi`，文件请走 AP 快传）。
- **`open_wifi` 幂等**：BLE 断链重连后 ESP32 常仍在供电，`wifiOpen` 已 true 时跳过 `WIFI_OPEN` 直接成功，并把快传入口标记为就绪（AP 随上电自启，本次连接不会再收到 `WIFI_AP_START`）。
- **录音时间命名**：固件按同名 `.txt` 的时间戳给录音起名（`synced_<unix>.apm` / `nosync_<unix>.apm`），BLE 取走的 start 帧 `name` 与 AP 下载的 `Content-Disposition` 都带它；新增 `RecordingStamp::parse` 解析，`AccessPointDownloadedFile.suggested_name` 透出建议名。dyj_web 落盘改为「本地时间_原编号.apm」（如 `20261019-160849_059F19DF.apm`），日志/结果带录音时间；时钟未同步的标 `nosync-<ts>_…`；无需额外下载 `.txt`。
- **落盘与转码进 SDK**：新增 `recording` 模块——`DyjDevice::take_file_to_dir` / `AccessPointClient::download_to_dir` 下载到指定目录（`.part` 原子改名、按录音时间命名、失败清理），返回 `SavedRecording`；`SavedRecording::to_wav()` / `apm_to_wav()` 把 IMA ADPCM 转成 16kHz WAV。dyj_web 改用这些接口并提供“落盘后转 WAV”开关；`chrono` 升为正式依赖。
- 明确结论：BLE 取走仅适合小文件（固件节奏 200B/25ms ≈ 8KB/s 上限），大文件一律走 AP 快传或云上传；云上传需 STA 模式 + 接收服务器，当前默认 AP 且无服务器，延后。

## 0.0.1（2026-10-19）

首个交付版本，供 ai-vibe-board / driver-v2 以 `recorder-card-v2` 硬件类型接入。

### 能力面

- **连接管理**：`DeviceManager` BLE 扫描/连接（NUS 服务校验），连接即自动 `SYNC_TIME`；命令串行化（协议无请求 ID）。
- **信息查询**（已真机验证）：`device_info` / `state` / `battery` / `storage` / `record_status` / `test_modules`。
- **录音控制**（已真机验证）：`start_recording` / `stop_recording` / `toggle_recording` / `record_mark`；录音写 SD 卡 `.apm`（16kHz/16bit/单声道，IMA ADPCM 4:1）。
- **实时音频**（已真机验证）：`start_realtime_recording()` 会话式收流 + `subscribe_audio()` 被动订阅；SDK 内置 IMA ADPCM→PCM 解码（16kHz 单声道 i16），丢块以 `Lagged` 上报；`wav_bytes()` 封 WAV；离线 `.apm` 可用 `AdpcmDecoder` 解码。
- **文件管理（BLE）**：`list_files`（已真机验证）、`delete_file`、`clear_files`、`take_file_to`（取走语义：设备删源文件；与实时录音互斥）。
- **硬件事件**：`subscribe_events()` 推送按键/拨杆/录音状态/WiFi 列表/OTA 进度等主动上报。
- **WiFi / 热点 / 云上传 / OTA / 配置**：API 已实现（`open_wifi`、`scan_wifi`、`connect_wifi`、`wifi_status`、`AccessPointClient` 快传、`upload_file_via_sta`、`wifi_ota_*`、`CONFIG_*`），协议层有 mock 测试覆盖，**尚未真机回归**。
- **测试工具**：`examples/dyj_cli`（全 API CLI，`--verbose/--trace`）与 `examples/dyj_web`（网页控制台：SSE 日志/事件推送、实时录音波形面板、演示信号源）。

### 已知限制

- 仅承诺 macOS/Linux；Windows 未验证（driver-v2 进 Windows 默认构建前必须先验证）。
- 二进制通道由文件下载与实时音频共用，无头部区分；SDK 以互斥门保证不混流，设备侧自触发录音期间取文件仍是固件层限制。
- `publish = false`：阶段一以 path / git + tag 依赖交付；发 crates.io 需补 LICENSE/CI。

### 依赖引入

0.0.1 托管于固件仓库（`dyj-hd-v2/sdk/rust`，tag `sdk-v0.0.1`）；0.0.2 起迁至本公开仓库，请使用：

```toml
reai-card-sdk = { git = "https://github.com/ReAI-com/reai-card-sdk.git", tag = "v0.0.2" }
```

验收命令：`make verify`（fmt/check/test/clippy 全绿）。
