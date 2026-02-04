use actix_web::{web, HttpResponse, Resource, Responder, HttpRequest, http::header};
use actix_files::NamedFile;
use std::path::{ PathBuf};
use chrono::Utc;
use crate::models::{RegisterRequest, RegisterResponse, Device, CheckUpdateQuery, UpdateInfo, ProgressRequest, ResultRequest, ApiResponse};
use crate::state::AppState;

// 设备注册  Post  /api/register
pub async fn register_device(
    body: web::Json<RegisterRequest>,
    state: web::Data<AppState>,
) -> impl Responder {
    let device_id = body.device_id.clone();

    // 检查设备是否已注册
    let mut devices = state.devices.lock().unwrap();
    let mut tokens = state.tokens.lock().unwrap();

    // 若设备存在，返回已有token
    if let Some(existing) = devices.get(&device_id) {
        return HttpResponse::Ok().json(RegisterResponse{
                token: existing.token.clone(),
                message: "Device already exists".to_string(),
            });
    }

    // 创建新设备
    let device = Device::new(device_id.clone());
    let token = device.token.clone();

    // 保存映射关系
    tokens.insert(token.clone(), device_id.clone());
    devices.insert(device_id, device);

    HttpResponse::Ok().json(RegisterResponse {
        token,
        message: "Device registered successfully".to_string(),
    })
}

// 检查更新  GET  /api/check
pub async fn check_update(
    query: web::Query<CheckUpdateQuery>,
    state: web::Data<AppState>,
) -> impl Responder {
    let device_id = query.device_id.clone();
    let current_version = query.version.clone();

    // 1.检查设备是否已经注册
    let devices = state.devices.lock().unwrap();
    let device = match devices.get(&device_id) {
        Some(d) => d,
        None => {
            return HttpResponse::NotFound().json(serde_json::json!({
                "error": "Device not registered"
            }));
        }
    };

    // 2.检查最新固件
    let firmwares = state.firmware.lock().unwrap();

    // 找最新版本的固件 （实际使用应该用语义化版本比较）
    let latest = firmwares.iter().max_by_key(|f| &f.version);

    let update_info = match latest {
        Some(l) => {
            // 判断是否需要更新 （简单字符串比较，实际使用要换用 semver 库）
            let has_update = l.version != current_version;

            UpdateInfo {
                has_update,
                version: if has_update { Some(l.version.clone()) } else { None },
                download_url: if has_update { Some(format!("/firmwares/{}.bin", l.version)) } else { None },
                release_notes: if has_update { Some(l.release_notes.clone()) } else { None },
            }
        }
        None => UpdateInfo {
            has_update: false,
            version: None,
            download_url: None,
            release_notes: None,
        },
    };

    HttpResponse::Ok().json(update_info)
}

// 从请求头提取token
fn extract_token(req: &HttpRequest) -> Option<String> {
    req.headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|auth| {
            // 格式："Bearer <token>"
            auth.strip_prefix("Bearer ")
                .map(|s| s.trim().to_string())
        })
}

// 验证Token，返回对应的device_id
fn verify_token(state: &AppState, token: &str) -> Option<String> {
    let tokens = state.tokens.lock().unwrap();
    tokens.get(token).cloned()
}

// 下载固件（带Token验证）  GET  /firmwares/{filename}
pub async fn download_firmware(
    req: HttpRequest,
    path: web::Path<String>,
    state: web::Data<AppState>,
) -> impl Responder {
    // 1.提取并验证Token
    let token = match extract_token(&req) {
        Some(token) => token,
        None => {
            return HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "Missing or invalid Authorization token"
            }));
        }
    };

    // 2.验证Token有效性
    let device_id = match verify_token(&state, &token) {
        Some(device_id) => device_id,
        None => {
            return HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "Invalid token"
            }));
        }
    };

    // 3.检查设备是否存在
    let devices = state.devices.lock().unwrap();
    let _device = match devices.get(&device_id) {
        Some(d) => d,
        None => {
            return HttpResponse::NotFound().json(serde_json::json!({
                "error": "Device not registered"
            }));
        }
    };

    // 4.构建文件路径（防止目录遍历攻击）
    let filename = path.into_inner();

    // 只允许 .bin 文件，且不含路径分隔符
    if !filename.ends_with(".bin") || filename.contains("/") || filename.contains("\\") {
        return HttpResponse::NotFound().json(serde_json::json!({
            "error": "Invalid filename"
        }));
    }

    let file_path = PathBuf::from("firmwares").join(&filename);

    // 5.返回文件
    match NamedFile::open(file_path) {
        Ok(file) => {
            println!("设备{}下载固件：{}", device_id, filename);

            // 记录下载日志，更新设备状态
            file.into_response(&req)
        }
        Err(_) => HttpResponse::NotFound().json(serde_json::json!({
            "error": "File not found"
        })),
    }
}

// 上报升级进度  POST  /api/progress
pub async fn report_progress(
    body: web::Json<ProgressRequest>,
    req: HttpRequest,
    state: web::Data<AppState>,
) -> impl Responder {
    // 1.验证Token
    let token = match extract_token(&req) {
        Some(token) => token,
        None => {
            return HttpResponse::Unauthorized().json(ApiResponse {
                success: false,
                message: "Missing token".to_string(),
            });
        }
    };

    // 2.验证Token是否匹配device_id
    let token_device_id = match verify_token(&state, &token) {
        Some(device_id) => device_id,
        None => {
            return HttpResponse::Unauthorized().json(ApiResponse {
                success: false,
                message: "Invalid token".to_string(),
            });
        }
    };

    if token_device_id != body.device_id {
        return HttpResponse::Unauthorized().json(ApiResponse {
            success: false,
            message: "Token does not match device_id".to_string(),
        });
    }

    // 3.更新设备进度
    let mut devices = state.devices.lock().unwrap();
    match devices.get_mut(&body.device_id) {
        Some(device) => {
            device.last_progress = Some(body.progress.clone());
            device.last_status = Some(body.status.clone());
            device.last_update_time = Some(Utc::now());

            println!("设备 {} 进度: {}% ({})", body.device_id, body.progress, body.status);

            HttpResponse::Ok().json(ApiResponse {
                success: true,
                message: "Successfully recorded".to_string(),
            })
        }
        None => HttpResponse::NotFound().json(ApiResponse {
            success: false,
            message: "Device not found".to_string(),
        }),
    }
}

// 上报升级结果  POST  /api/result
pub async fn report_result(
    body: web::Json<ResultRequest>,
    req: HttpRequest,
    state: web::Data<AppState>,
) -> impl Responder {
    // 1.验证Token
    let token = match extract_token(&req) {
        Some(token) => token,
        None => {
            return HttpResponse::Unauthorized().json(ApiResponse {
                success: false,
                message: "Missing token".to_string(),
            });
        }
    };

    let token_device_id = match verify_token(&state, &token) {
        Some(device_id) => device_id,
        None => {
            return HttpResponse::Unauthorized().json(ApiResponse {
                success: false,
                message: "Invalid token".to_string(),
            });
        }
    };

    if token_device_id != body.device_id {
        return HttpResponse::Unauthorized().json(ApiResponse {
            success: false,
            message: "Token does not match device_id".to_string(),
        });
    }

    // 2.更新设备状态和版本
    let mut devices = state.devices.lock().unwrap();
    match devices.get_mut(&body.device_id) {
        Some(device) => {
            if body.success {
                // 升级成功：更新至当前版本
                if let Some(ref new_ver) = body.new_version {
                    device.current_version = Some(new_ver.clone());
                }
                device.last_status = Some("completed".to_string());
                println!("设备 {} 升级成功 -> 版本 {}", body.device_id, body.new_version.as_deref().unwrap_or("unknown"));
            } else {
                // 升级失败
                device.last_status = Some("failed".to_string());
                println!("设备 {} 升级失败: {}", body.device_id, body.error_message.as_deref().unwrap_or("unknown"));
            }

            device.last_update_time = Some(Utc::now());
            device.last_progress = Some(100);

            HttpResponse::Ok().json(ApiResponse {
                success: true,
                message: if body.success {
                    "Update completed recorded"
                } else {
                    "Update failure recorded"
                }.to_string(),
            })
        }
        None => HttpResponse::NotFound().json(ApiResponse {
            success: false,
            message: "Device not found".to_string(),
        }),
    }
}