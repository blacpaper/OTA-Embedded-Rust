use serde::{Serialize, Deserialize };
use chrono::{ DateTime, Utc };
use uuid::Uuid;

// 设备信息
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Device {
    pub device_id: String,
    pub token: String,
    pub registered_date: DateTime<Utc>,
    pub current_version: Option<String>,
    pub last_progress: Option<u8>,
    pub last_status: Option<String>,
    pub last_update_time: Option<DateTime<Utc>>,
    pub target_version: Option<String>,
}

impl Device {
    pub fn new(device_id: String) -> Self {
        Self {
            device_id,
            token: Uuid::new_v4().to_string(),
            registered_date: Utc::now(),
            current_version: None,
            last_progress: None,
            last_status: None,
            last_update_time: None,
            target_version: None,
        }
    }
}

// 注册请求
#[derive(Deserialize, Debug)]
pub struct RegisterRequest {
    pub device_id: String,
}

// 注册响应
#[derive(Serialize, Debug)]
pub struct RegisterResponse {
    pub token: String,
    pub message: String,
}

// 检查更新请求 (Query 参数)
#[derive(Deserialize, Debug)]
pub struct CheckUpdateQuery {
    pub device_id: String,
    pub version: String,
}

// 更新信息
#[derive(Serialize, Debug)]
pub struct UpdateInfo {
    pub has_update: bool,
    pub version: Option<String>,
    pub download_url: Option<String>,
    pub release_notes: Option<String>,
}

// 固件版本信息 （暂时硬编码，后续可改数据库）
#[derive(Debug, Clone)]
pub struct FirmwareVersion {
    pub version: String,
    pub download_path: String,
    pub release_notes: String,
    pub min_old_version: String,
}

// 进度上报请求
#[derive(Deserialize, Debug)]
pub struct ProgressRequest {
    pub device_id: String,
    pub progress: u8,   // 0-100
    pub status: String, // "downloading", "installing", "completed", "failed"
}

// 结果上报请求
#[derive(Deserialize, Debug)]
pub struct ResultRequest {
    pub device_id: String,
    pub success: bool,
    pub new_version: Option<String>,
    pub error_message: Option<String>,
}

// 统一响应
#[derive(Serialize, Debug)]
pub struct ApiResponse {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct AuthRequest {
    pub device_id: String,
    pub signature: String,
    pub timestamp: i64,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,  // 秒
    pub token_type: String,
}

#[derive(Debug, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

// 设备预共享密钥（生产环境放数据库或配置文件）
#[derive(Debug, Clone)]
pub struct DeviceSecret {
    pub device_id: String,
    pub secret: String,  // 预烧录到 STM32 的密钥
}