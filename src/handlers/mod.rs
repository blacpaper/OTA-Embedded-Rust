pub mod admin;
pub mod auth;

use actix_web::{web, HttpResponse, Responder, HttpRequest, http::header};
use actix_web::http::header::{CONTENT_RANGE, ACCEPT_RANGES, CONTENT_ENCODING};
use actix_files::NamedFile;
use std::path::{ PathBuf};
use serde_json::json;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use crate::models::*;
use crate::state::AppState;
use crate::jwt;

// 设备注册  Post  /api/register
pub async fn register_device(
    body: web::Json<RegisterRequest>,
    state: web::Data<AppState>,
) -> impl Responder {
    let device_id = body.device_id.clone();

    // 检查设备是否已注册
    let existing: Option<(String, )> = sqlx::query_as(
        "SELECT token FROM devices WHERE device_id = ?"
    )
        .bind(&device_id)
        .fetch_optional(&state.db)
        .await
        .unwrap();

    if let Some((token, )) = existing {
        return HttpResponse::Ok().json(RegisterResponse {
            token,
            message: "Device already exists".to_string(),
        });
    }

    // 创建新设备
    let device = Device::new(device_id.clone());
    let token = device.token.clone();

    // 插入数据库
    let result = sqlx::query(
        "INSERT INTO devices (device_id, token, current_version) VALUES (?, ?, ?)"
    )
        .bind(&device_id)
        .bind(&token)
        .bind(&device.current_version)
        .execute(&state.db)
        .await;

    match result {
        Ok(_) => {
            println!("New device created: {}", &device_id);
            HttpResponse::Ok().json(RegisterResponse {
                token,
                message: "Successfully created new device".to_string(),
            })
        }
        Err(e) => {
            println!("Failed registration device: {}", e);
            HttpResponse::InternalServerError().json(ApiResponse{
                success: false,
                message: "Database error".to_string(),
            })
        }
    }
}

// 检查更新  GET  /api/check
pub async fn check_update(
    query: web::Query<CheckUpdateQuery>,
    req: HttpRequest,
    state: web::Data<AppState>,
) -> impl Responder {
    // 验证 JWT
    let token = match extract_token(&req) {
        Some(t) => t,
        None => return HttpResponse::Unauthorized().json(json!({"error": "Missing token"})),
    };

    let device_id = match verify_token(&state, &token).await {
        Some(id) => id,
        None => return HttpResponse::Unauthorized().json(json!({"error": "Invalid token"})),
    };

    // 验证 device_id 匹配
    if device_id != query.device_id {
        return HttpResponse::Forbidden().json(json!({"error": "Token mismatch"}));
    }

    // 1.检查设备是否已经注册
    let device_exists: Option<(String, )> = sqlx::query_as(
        "SELECT device_id FROM devices WHERE device_id = ?"
    )
        .bind(device_id)
        .fetch_optional(&state.db)
        .await
        .unwrap();

    if device_exists.is_none() {
        return HttpResponse::NotFound().json(serde_json::json!({
            "error": "Device not registered"
        }));
    }

    // 2.检查最新固件
    let firmware: Option<(String, String, String)> = sqlx::query_as(
        "SELECT version, download_path, release_notes
         FROM firmwares
         ORDER BY created_at DESC
         LIMIT 1"
    )
        .fetch_optional(&state.db)
        .await
        .unwrap();

    let update_info = match firmware {
        Some((latest_version, _path, notes)) => {
            // 判断是否需要更新 （简单字符串比较，实际使用要换用 semver 库）
            let has_update = latest_version != query.version;

            UpdateInfo {
                has_update,
                version: if has_update { Some(latest_version.clone()) } else { None },
                download_url: if has_update { Some(format!("/firmwares/{}.bin", latest_version.clone())) } else { None },
                release_notes: if has_update { Some(notes) } else { None },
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
async fn verify_token(state: &AppState, token: &str) -> Option<String> {
    match jwt::verify_device_token(token) {
        Ok(claims) => {
            Some(claims.sub)
        }
        Err(_) => None,
    }
}

// 下载固件（带Token验证）  GET  /firmwares/{filename}
pub async fn download_firmware(
    req: HttpRequest,
    path: web::Path<String>,
    state: web::Data<AppState>,
) -> impl Responder {
    // 1. 提取 Token
    let token = match extract_token(&req) {
        Some(t) => t,
        None => return HttpResponse::Unauthorized().json(ApiResponse {
            success: false,
            message: "Missing token".to_string(),
        }),
    };

    // 2. 验证 Token
    let device_id = match verify_token(&state, &token).await {
        Some(id) => id,
        None => return HttpResponse::Unauthorized().json(ApiResponse {
            success: false,
            message: "Invalid token".to_string(),
        }),
    };

    // 3. 检查设备
    let device: Option<(String,)> = sqlx::query_as(
        "SELECT device_id FROM devices WHERE device_id = ?"
    )
        .bind(&device_id)
        .fetch_optional(&state.db)
        .await
        .unwrap();

    if device.is_none() {
        return HttpResponse::NotFound().json(ApiResponse {
            success: false,
            message: "Device not found".to_string(),
        });
    }

    // 4. 安全处理文件名
    let filename = path.into_inner();
    if !filename.ends_with(".bin") || filename.contains('/') || filename.contains('\\') {
        return HttpResponse::BadRequest().json(ApiResponse {
            success: false,
            message: "Invalid filename".to_string(),
        });
    }

    // 检查客户端是否支持 gzip
    let accept_encoding = req.headers().get("accept-encoding");
    let client_supports_gzip = accept_encoding
        .map(|v| v.to_str().unwrap_or("").contains("gzip"))
        .unwrap_or(false);

    // 查询固件信息
    let firmware: Option<(bool, String)> = sqlx::query_as(
        "SELECT is_compressed, download_path FROM firmwares WHERE download_path = ?"
    )
        .bind(format!("/firmwares/{}", filename))
        .fetch_optional(&state.db)
        .await
        .unwrap();

    let (is_compressed, _download_path) = firmware.unwrap_or((false, "".to_string()));

    // 选择文件路径（压缩版或原版）
    let base_path = PathBuf::from("firmwares").join(&filename);
    let file_path = if is_compressed && client_supports_gzip {
        // 客户端支持 gzip，直接传压缩文件
        PathBuf::from(format!("{}.gz", base_path.to_string_lossy()))
    } else {
        // 不支持或没压缩，传原始文件
        base_path.clone()
    };

    // 检查文件是否存在
    let metadata = match tokio::fs::metadata(&file_path).await {
        Ok(m) => m,
        Err(_) => return HttpResponse::NotFound().json(ApiResponse {
            success: false,
            message: "Firmware not found".to_string(),
        }),
    };

    let file_size = metadata.len();

    // 5. 检查 Range 请求头（断点续传）
    let range_header = req.headers().get("range");

    match range_header {
        Some(range_val) => {
            // 解析 Range: bytes=start-end
            let range_str = range_val.to_str().unwrap_or("");
            let (start, end) = parse_range(range_str, file_size);

            if start >= file_size {
                return HttpResponse::RangeNotSatisfiable()
                    .insert_header(("Content-Range", format!("bytes */{}", file_size)))
                    .finish();
            }

            // 打开文件并定位
            let mut file = File::open(&file_path).await.unwrap();
            file.seek(std::io::SeekFrom::Start(start)).await.unwrap();

            let chunk_size = (end - start + 1) as usize;
            let mut buffer = vec![0u8; chunk_size];
            file.read_exact(&mut buffer).await.unwrap();

            // 记录下载进度
            println!("📥 设备 {} 下载片段: {}-{} / {} ({})",
                     device_id, start, end, file_size,
                     if is_compressed && client_supports_gzip { "gzip" } else { "raw" }
            );

            let mut response = HttpResponse::PartialContent();
            response
                .insert_header((CONTENT_RANGE, format!("bytes {}-{}/{}", start, end, file_size)))
                .insert_header((ACCEPT_RANGES, "bytes"));

            // 如果是压缩文件，添加 Content-Encoding
            if is_compressed && client_supports_gzip {
                response.insert_header((CONTENT_ENCODING, "gzip"));
            }

            response.body(buffer)
        }
        None => {
            // 普通下载（整个文件）
            match NamedFile::open(file_path) {
                Ok(file) => {
                    println!("📥 设备 {} 下载完整固件: {} ({})",
                             device_id, filename,
                             if is_compressed && client_supports_gzip { "gzip" } else { "raw" }
                    );

                    // 记录下载日志
                    let _ = sqlx::query(
                        "INSERT INTO update_logs (device_id, status, progress) VALUES (?, 'downloading', 0)"
                    )
                        .bind(&device_id)
                        .execute(&state.db)
                        .await;

                    file.into_response(&req)
                }
                Err(_) => HttpResponse::NotFound().json(ApiResponse {
                    success: false,
                    message: "Firmware file not found".to_string(),
                }),
            }
        }
    }
}

// 解析 Range 头: bytes=start-end 或 bytes=start-
fn parse_range(range: &str, file_size: u64) -> (u64, u64) {
    let range = range.trim_start_matches("bytes=");
    let parts: Vec<&str> = range.split('-').collect();

    let start = parts[0].parse::<u64>().unwrap_or(0);
    let end = if parts.len() > 1 && !parts[1].is_empty() {
        parts[1].parse::<u64>().unwrap_or(file_size - 1)
    } else {
        // 如果没有指定 end，返回 4KB 或到文件末尾
        (start + 4095).min(file_size - 1)
    };

    (start, end.min(file_size - 1))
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
    let token_device_id = match verify_token(&state, &token).await {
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
    let result = sqlx::query(
        "UPDATE devices
         SET last_progress = ?, last_status = ?, last_update_time = CURRENT_TIMESTAMP
         WHERE device_id = ?"
    )
        .bind(body.progress as i64)
        .bind(&body.status)
        .bind(&body.device_id)
        .execute(&state.db)
        .await;

    // 4.记录日志
    let _ = sqlx::query(
        "INSERT INTO update_logs (device_id, status, progress) VALUES (?, ?, ?)"
    )
        .bind(&body.device_id)
        .bind(&body.status)
        .bind(body.progress as i64)
        .execute(&state.db)
        .await;

    match result {
        Ok(_) => {
            println!("{}: {}% ({})", body.device_id, body.progress, body.status);
            HttpResponse::Ok().json(ApiResponse {
                success: true,
                message: "Progress recorded".to_string(),
            })
        }
        Err(e) => {
            println!("更新进度失败: {}", e);
            HttpResponse::InternalServerError().json(ApiResponse {
                success: false,
                message: "Database error".to_string(),
            })
        }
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
        Some(t) => t,
        None => return HttpResponse::Unauthorized().json(ApiResponse {
            success: false, message: "Missing token".to_string(),
        }),
    };

    let token_device_id = match verify_token(&state, &token).await {
        Some(id) => id,
        None => return HttpResponse::Unauthorized().json(ApiResponse {
            success: false, message: "Invalid token".to_string(),
        }),
    };

    if token_device_id != body.device_id {
        return HttpResponse::Forbidden().json(ApiResponse {
            success: false, message: "Token mismatch".to_string(),
        });
    }

    // 2.更新设备状态和版本
    let status = if body.success { "completed" } else { "failed" };

    let result = if body.success {
        sqlx::query(
            "UPDATE devices
             SET current_version = ?, last_status = ?, last_progress = 100, last_update_time = CURRENT_TIMESTAMP
             WHERE device_id = ?"
        )
            .bind(&body.new_version)
            .bind(status)
            .bind(&body.device_id)
            .execute(&state.db)
            .await
    } else {
        sqlx::query(
            "UPDATE devices
             SET last_status = ?, last_update_time = CURRENT_TIMESTAMP
             WHERE device_id = ?"
        )
            .bind(status)
            .bind(&body.device_id)
            .execute(&state.db)
            .await
    };

    // 3. 记录结果日志
    let _ = sqlx::query(
        "INSERT INTO update_logs (device_id, from_version, to_version, status, error_message)
         VALUES (?,
                 (SELECT current_version FROM devices WHERE device_id = ?),
                 ?, ?, ?)"
    )
        .bind(&body.device_id)
        .bind(&body.device_id)
        .bind(&body.new_version)
        .bind(status)
        .bind(&body.error_message)
        .execute(&state.db)
        .await;

    match result {
        Ok(_) => {
            if body.success {
                println!("{} 升级成功 -> {}", body.device_id,
                         body.new_version.as_deref().unwrap_or("unknown"));
            } else {
                println!("{} 升级失败: {}", body.device_id,
                         body.error_message.as_deref().unwrap_or("unknown"));
            }

            HttpResponse::Ok().json(ApiResponse {
                success: true,
                message: if body.success { "Update completed" } else { "Update failed recorded" }.to_string(),
            })
        }
        Err(e) => {
            println!("记录结果失败: {}", e);
            HttpResponse::InternalServerError().json(ApiResponse {
                success: false,
                message: "Database error".to_string(),
            })
        }
    }
}