//! 二代卡正式 OTA。主控与 Wi-Fi 各自使用主站的最新正式清单。
//! 录音上传地址、旧设备 NVS 及本地 AP 刷机均独立于此接口。
//! 主控由调用方比较版本并通过 DFU 安装，Wi-Fi 由 ESP32 比较并安装。

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Result, SdkError};

/// 主站公开的二代卡固件查询入口。
pub const OTA_DEFAULT_API_BASE_URL: &str = "https://block2-api.wainao.chat/api";
pub const OTA_DEFAULT_INFO_PATH: &str = "/ota/info?mod=wifi";
const MAIN_INFO_PATH: &str = "/ota/info?mod=main";
const DOWNLOAD_ROOT: &str = "https://hdd.dev.reai.com/ota/dyj2/";

/// `mod` 查询参数：主控或 WiFi 模块。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OtaModule {
    /// nRF52840 主控（`BASE_INFO.versionCode`）。
    Main,
    /// ESP32-C3 WiFi 模块（`BASE_INFO.wifiVersionCode`）。
    Wifi,
}

impl OtaModule {
    pub const fn query_value(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Wifi => "wifi",
        }
    }
}

impl std::fmt::Display for OtaModule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.query_value())
    }
}

/// 主站的正式清单。直接构造的值在下载前仍会校验来源、版本和文件名。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtaInfo {
    pub version: String,
    pub version_code: u32,
    pub url: String,
}

impl OtaInfo {
    /// 兼容既有调用签名。禁止从历史配置或自定义路径切换正式升级源。
    pub async fn fetch_with_path(api_base_url: &str, info_path: &str) -> Result<Self> {
        let module = match info_path {
            MAIN_INFO_PATH | "ota/info?mod=main" => OtaModule::Main,
            OTA_DEFAULT_INFO_PATH | "ota/info?mod=wifi" => OtaModule::Wifi,
            _ => return Err(SdkError::InvalidCommand("unsupported OTA path".into())),
        };
        Self::fetch(api_base_url, module).await
    }

    pub async fn fetch(api_base_url: &str, module: OtaModule) -> Result<Self> {
        if api_base_url.trim_end_matches('/') != OTA_DEFAULT_API_BASE_URL {
            return Err(SdkError::InvalidCommand("unsupported OTA server".into()));
        }
        Self::latest(module).await
    }

    /// 获取指定模块的最新正式固件，不使用缓存或旧站回退。
    pub async fn latest(module: OtaModule) -> Result<Self> {
        let path = match module {
            OtaModule::Main => MAIN_INFO_PATH,
            OtaModule::Wifi => OTA_DEFAULT_INFO_PATH,
        };
        let url = format!("{OTA_DEFAULT_API_BASE_URL}{path}");
        let info: Self = direct_get(&url, 15).await?.json().await?;
        if info.validate()? != module {
            return Err(SdkError::InvalidFrame("unexpected OTA module".into()));
        }
        Ok(info)
    }

    fn validate(&self) -> Result<OtaModule> {
        let invalid = || SdkError::InvalidFrame("invalid OTA version or download URL".into());
        let mut parts = self.version.split('.');
        let mut code = 0u32;
        for _ in 0..3 {
            let part = parts.next().ok_or_else(invalid)?;
            let n = part.parse::<u32>().map_err(|_| invalid())?;
            if n >= 100 || n.to_string() != part {
                return Err(invalid());
            }
            code = code * 100 + n;
        }
        if parts.next().is_some() || code == 0 || code != self.version_code {
            return Err(invalid());
        }
        if self.url == format!("{DOWNLOAD_ROOT}app_update_v{code}.zip") {
            Ok(OtaModule::Main)
        } else if self.url == format!("{DOWNLOAD_ROOT}fw_wifi-v{}.bin", self.version) {
            Ok(OtaModule::Wifi)
        } else {
            Err(invalid())
        }
    }

    pub fn is_newer_than(&self, installed_version_code: u32) -> bool {
        self.version_code > installed_version_code
    }

    /// 重新读取主站清单，避免复用过期或手动构造的历史版本。
    pub async fn download(&self) -> Result<Vec<u8>> {
        let module = self.validate()?;
        if self != &Self::latest(module).await? {
            return Err(SdkError::InvalidFrame(
                "OTA release changed, check again".into(),
            ));
        }
        let response = direct_get(&self.url, 300).await?;
        let len = response
            .content_length()
            .filter(|n| *n > 0)
            .ok_or_else(|| SdkError::InvalidFrame("missing OTA content length".into()))?;
        let bytes = response.bytes().await?;
        if bytes.len() as u64 != len {
            return Err(SdkError::InvalidFrame("incomplete OTA file".into()));
        }
        Ok(bytes.to_vec())
    }
}

async fn direct_get(url: &str, seconds: u64) -> Result<reqwest::Response> {
    let response = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(seconds))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .get(url)
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .send()
        .await?
        .error_for_status()?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(SdkError::InvalidFrame(format!(
            "unexpected OTA HTTP status {}",
            response.status()
        )));
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    #[test]
    fn stable_release_is_bound_to_its_module_and_version() {
        let mut info = OtaInfo {
            version: "0.3.21".into(),
            version_code: 321,
            url: format!("{DOWNLOAD_ROOT}app_update_v321.zip"),
        };
        assert_eq!(info.validate().unwrap(), OtaModule::Main);
        assert!(info.is_newer_than(320));
        assert!(!info.is_newer_than(321));
        assert!(!info.is_newer_than(322));
        info.url = format!("{DOWNLOAD_ROOT}fw_wifi-v0.3.21.bin");
        assert_eq!(info.validate().unwrap(), OtaModule::Wifi);
        for bad in [
            "0.3.22",
            "0.3.21-rc1",
            "0.3.021",
            "0.3.21.0",
            "0.2.121",
            "0.3.+21",
        ] {
            info.version = bad.into();
            assert!(info.validate().is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn rejects_alternate_sources_before_io() {
        assert_eq!(
            OTA_DEFAULT_API_BASE_URL,
            "https://block2-api.wainao.chat/api"
        );
        assert_eq!(OTA_DEFAULT_INFO_PATH, "/ota/info?mod=wifi");
        for base in [
            "https://dyj2.dev.reai.com/api",
            "http://block2-api.wainao.chat/api",
            "https://block2-api.wainao.chat.example/api",
            "https://example.org",
        ] {
            assert!(matches!(
                OtaInfo::fetch(base, OtaModule::Main).await,
                Err(SdkError::InvalidCommand(_))
            ));
        }
        for path in [
            "/v2/ota/wifi.json",
            "/ota/info?mod=app",
            "/ota/info?mod=wifi&v=1",
        ] {
            assert!(matches!(
                OtaInfo::fetch_with_path(OTA_DEFAULT_API_BASE_URL, path).await,
                Err(SdkError::InvalidCommand(_))
            ));
        }
        for url in [
            "https://dyj2.dev.reai.com/ota/fw_wifi/fw_wifi_v0.1.5.bin",
            "https://hdd.dev.reai.com@evil.invalid/ota/dyj2/fw_wifi-v0.1.7.bin",
            "https://hdd.dev.reai.com/ota/dyj2/../fw_wifi-v0.1.7.bin",
            "https://hdd.dev.reai.com/ota/dyj2/fw_wifi-v0.1.6.bin",
            "https://hdd.dev.reai.com/ota/dyj2/fw_wifi-v0.1.7.bin?other",
        ] {
            let info = OtaInfo {
                version: "0.1.7".into(),
                version_code: 107,
                url: url.into(),
            };
            assert!(matches!(
                info.download().await,
                Err(SdkError::InvalidFrame(_))
            ));
        }
    }

    #[tokio::test]
    async fn accepts_direct_200_only() {
        for status in [200, 206, 301, 302, 307, 308] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                let mut request = [0_u8; 2048];
                let n = socket.read(&mut request).unwrap();
                let request = std::str::from_utf8(&request[..n]).unwrap();
                assert!(request.starts_with("GET /api/ota/info?mod=main HTTP/1.1"));
                write!(socket, "HTTP/1.1 {status} Test\r\nContent-Length: 4\r\nLocation: /old\r\nConnection: close\r\n\r\ntest").unwrap();
            });
            let result = direct_get(&format!("http://{address}/api{MAIN_INFO_PATH}"), 2).await;
            server.join().unwrap();
            if status == 200 {
                assert_eq!(result.unwrap().bytes().await.unwrap().as_ref(), b"test");
            } else {
                assert!(matches!(result, Err(SdkError::InvalidFrame(_))));
            }
        }
    }

    #[test]
    fn module_names_match_the_query_parameter() {
        assert_eq!(OtaModule::Main.query_value(), "main");
        assert_eq!(OtaModule::Wifi.to_string(), "wifi");
        assert_eq!(serde_json::to_string(&OtaModule::Wifi).unwrap(), "\"wifi\"");
    }
}
