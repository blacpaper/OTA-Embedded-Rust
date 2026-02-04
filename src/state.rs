use std::collections::HashMap;
use std::sync::Mutex;
use crate::models::{Device, FirmwareVersion};

// 应用状态 （暂时使用内存存储，后期改到数据库上）
pub struct AppState {
    // 存储设备信息 device_id -> Device
    pub devices: Mutex<HashMap<String, Device>>,
    // 存储Token到device_id的映射：token -> device_id
    pub tokens: Mutex<HashMap<String, String>>,
    // 可用固件版本列表
    pub firmware: Mutex<Vec<FirmwareVersion>>,
}

impl AppState {
    pub fn new() -> Self {
        let mut firmwares = Vec::new();
        
        // 预置一个固件版本 （后期转到数据库）
        firmwares.push(FirmwareVersion{
            version: "1.0.3".to_string(),
            download_path: "/firmwares/v1.0.3.bin".to_string(),
            release_notes: "修复部分已知问题，提升稳定性".to_string(),
            min_old_version: "1.0.0".to_string(),
        });
        
        Self {
            devices: Mutex::new(HashMap::new()),
            tokens: Mutex::new(HashMap::new()),
            firmware: Mutex::new(firmwares),
        }
    }
}