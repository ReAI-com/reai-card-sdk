# 服务端协议契约（设备 / SDK 视角）

> 本文从 SDK 与固件消费者的角度，完整描述设备与后端服务之间**实际在用的协议**：
> OTA 版本信息、录音上传，以及四条取数路径（BLE 取走 / AP 下载 / STA 上传 / 一键同步）的差异。
## 1. 主站与录音接收

二代主控和 Wi-Fi 固件均以主站最新正式版本为准。旧域名透传存量设备的请求，新版不回退。主站独立于用户自建的录音上传接收端。测试用 JWT 服务不参与正式升级。

## 2. OTA 版本信息接口

公开 GET 请求无需鉴权。

```text
GET https://block2-api.wainao.chat/api/ota/info?mod=main
GET https://block2-api.wainao.chat/api/ota/info?mod=wifi
```

Wi-Fi 0.1.7 起直接访问主站，忽略历史 `api_url` 和 `ota_path`。SDK 使用 `OtaInfo::latest(OtaModule::Main)` 或 `OtaInfo::latest(OtaModule::Wifi)`。旧调用签名保留，只接受同一主站和对应查询路径。

例如主控清单返回 HTTP 200。

```json
{"version":"0.3.20","versionCode":320,"url":"https://hdd.dev.reai.com/ota/dyj2/app_update_v320.zip"}
```

下载地址限 `https://hdd.dev.reai.com/ota/dyj2/` 目录。主控名为 `app_update_v<versionCode>.zip`，Wi-Fi 名为 `fw_wifi-v<version>.bin`。两步均要求直连 200，下载前重新检查正式清单。版本码必须和三段版本对应，只在版本码高于已装值时升级。一代系统 APK 不使用这个接口。

## 3. 录音上传协议（STA / 一键同步共用）

### 3.1 地址与请求

**请求**（设备 → 服务端，流式 POST）：

```text
POST {upload_url}/<上传文件名>
Header: Content-Type:   application/octet-stream   （固定）
Header: x-filename:     <上传文件名>                （同 URL 尾段）
Header: x-filesize:     <文件字节数>                （必带）
Header: x-sha256:       <文件原始字节流的 SHA-256，64 位小写 hex>（必带，设备在发送前完整预读 SD 文件算出）
Header: x-format:       adpcm                      （固定，录音格式）
Header: x-device-id:    <设备ID>                    （必带：激活的设备 ID，未激活用 MAC 去冒号）
Header: authorization:  Bearer <token>             （可选：设备已激活才有 token）
Body:   文件二进制（HTTP Stream，边读 SD 边发，无大小上限）
```

- **URL 拼接**：`upload_url` + `/` + 上传文件名。`upload_url` 来自设备 NVS 的 CONFIG 键（SDK `set_wifi_upload_url`，上限 63 字节），请求级 `url` 参数（`UPLOAD_FILE`/`UPLOAD_ALL`）优先于 NVS。
- **推荐短形式**：`https://<域名>/api/upload`（**不带设备 ID**）。服务端按路径 `/upload/<deviceId>/<文件名>` 落盘；`/upload/<文件名>` 时设备目录取 `x-device-id` 头。两种路径都要支持——固件两种都不区分。
- **上传文件名**由固件生成（`upload_manager.cpp generateUploadFileName`）：`synced_<unix秒>_<会话ID>_<seq>.apm`；前缀 `synced_`/`nosync_` 取决于录音当时主控时钟是否已同步（`nosync_` 时间戳为 0）。**设备本地原始名与上传名解耦**，服务端以 `x-filename` / URL 尾段为准。

### 3.2 成功判定与删源约定（重要）

设备在 HTTP 成功后还会**校验响应体**，只有全部通过才删除 SD 卡上的源文件（`upload_manager.cpp verifyUploadReceipt()`）：

| 条件 | 设备行为 |
|---|---|
| 非 2xx / 连接失败 / 超时 | 保留源文件 |
| 2xx，响应体含 `"ok":false` | 判失败，保留源文件 |
| 2xx，响应体含 `"size"` 且 ≠ 实际发送字节数 | 判失败，保留源文件 |
| 2xx，响应体含 `"sha256"` 且与 `x-sha256` 不符（忽略大小写；不足 64 位 hex 同样判失败） | 判失败，保留源文件 |
| 2xx，且以上校验全部通过 | **删除源文件** |

- 响应体为空、纯文本（如 `OK`）、或不含上述任一字段的 2xx **视为成功并删源**（兼容不回 JSON 的服务端）。
- 设备 CONFIG `strict_sha256`（或 `strict_sha`）= `1`/`true`、或请求带 `"strict_sha256":true` 时，2xx 响应**必须**带匹配的 `sha256`，否则判失败保留源文件。
- 建议服务端 2xx 回执格式：`{"ok":true,"size":<落盘字节数>,"sha256":"<落盘文件 SHA-256>"}`。回执里不要放语义不是「文件字节数」的 `size` 字段，否则会被判失败并反复重传。

由此服务端必须保证：

1. **2xx 返回前文件已持久化**，且此时回执内容必须与实际落盘结果一致——设备收到 2xx 即删源。
2. **重复上传会自然发生**：网络错误或 5xx 时设备会对同一文件最多重发 2 次（共 3 次尝试）；网络失败后源文件仍在，下一轮会再次上传同名（同会话同 seq）文件。如何去重/覆盖（按文件名、按 `x-sha256` 等）由服务方自行决定。
3. **无部分写恢复**。上传中断的文件不会带分片标记，服务端应将失败场景下的半截文件视为垃圾。
4. **内容校验**：设备只提供 `x-filesize` 与 `x-sha256` 两个参考值；是否在落盘侧校验、不符时返回什么状态码，由服务方决定（设备对非 2xx 一律保留源文件重传）。

> ⚠️ 删源语义对**所有**上传路径生效（BLE 取走、AP 下载、STA 上传、一键同步），见 §5。

### 3.3 上传结果查询

测试服务端提供 `GET /files/<deviceId>` 列出已收文件（对账用）。上传文件按 `synced_<ts>_<会话>_<seq>.apm` 命名，可与会话/切片对应。**这不是契约必选接口**——设备上传后不回查；转写服务可自定结果查询接口，设备侧无依赖。

---

## 4. 设备标识（认证怎么做是服务方的业务决策）

- 固件每次上传必带 `x-device-id`（激活的设备 ID；未激活用 MAC 去冒号）——这是设备侧唯一强制的身份信息。
- `authorization: Bearer <token>` 为**可选头**：设备 NVS 里有 token 就带，没有就不带。**未激活设备也能上传**。
- 是否启用 code→token 激活流程、token 如何签发与校验、设备如何绑定到用户/门店——这是服务方的业务逻辑，由服务方自行决定；固件只负责「有 token 就带上」。SDK 提供对应命令通道（`activate` / `clear_activation`），但对接方可以完全不用。

---

## 5. 四条取数路径对比（转写服务只需要关心后两条的上行）

| 路径 | 通道 | 何时删源 | 转写服务可见性 |
|---|---|---|---|
| BLE 取走 | 手机 ↔ 设备 BLE，`take_file_to` 分块拉取 | **拉完即删**（固件行为，与对端是否成功落盘无关） | 服务端**看不到**该文件 |
| AP 快传下载 | 手机连设备热点，ESP32 `GET /api/files/download` | 同上，下载完即删 | 服务端看不到 |
| STA 上传 | 设备 Wi-Fi → 服务端 HTTP | **2xx 才删**（§3.2） | 服务端直接收到 |
| 一键同步 | 设备自主：开 Wi-Fi → 连已存网络 → `UPLOAD_ALL` → 关 Wi-Fi | 同 STA | 服务端直接收到 |

> BLE/AP 路径「下载完即删」意味着**传输对端丢弃数据 = 文件丢失**，无服务端兜底。转写服务对接场景应引导用户走 STA 上传或一键同步（`sync_upload` 绑定充电事件可实现「插电自动传云」）。

---

## 6. 升级来源和录音接收地址

Wi-Fi 0.1.7 起固件固定查询主站。旧卡可单独配置 `api_url=https://block2-api.wainao.chat/api` 和 `ota_path=/ota/info?mod=wifi`，已在使用兼容转发的设备无需改址。

录音接收由 `upload_url`（SDK `set_wifi_upload_url`）单独管理，升级前后保留用户的接收地址。不要把固件下载服务器用作录音接收端。

`upload_url` 持久化需主控 ≥0.3.7 + WiFi ≥0.1.0；更早版本每次上传须显式带 `url`。值上限 63 字节（**带 27 位设备 ID 的长 URL 超限**，必须用短形式，见 §3.1）。

---

## 7. 明确未定 / 服务端需回答的部分

以下行为当前**只有测试服务端的实现参考，无固件级契约**，转写服务方需给出自己的约定（对应核对清单第 2、4 组问题）：

1. 长度/hash 校验：固件只带 `x-filesize`；是否校验、不符时返回码，由服务端定（建议 4xx，设备保留源重传）。
2. 同名异内容的合并语义（§3.2 第 2 条的「以后到为准」是测试服务端行为，正式服务可改版本化保留）。
3. 转写结果查询/下载/取消/超时的接口形态——设备侧无依赖，纯服务端自由度。
4. ASR 供应商、语言/模型配置、保存期限——服务端配置，与设备无关。
5. 认证/激活：code→token 流程是否采用、token 签发与校验、设备↔用户绑定规则——服务方业务逻辑（见 §4）。

设备端硬约束（不可协商）：§2 OTA 三字段与 versionCode 比较、§3.1 请求头与 URL 拼接、§3.2 回执校验通过后删源、§3.1 63 字节上限。
