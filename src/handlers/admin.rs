use actix_web::{web, HttpResponse, Responder, HttpRequest};
use actix_multipart::Multipart;
use futures_util::TryStreamExt;
use std::io::Write;
use serde::Deserialize;
use serde_json::json;
use crate::state::AppState;
use crate::models::ApiResponse;

#[derive(Debug, Deserialize)]
pub struct AddFirmwareRequest {
    pub version: String,
    pub download_path: String,
    pub release_notes: String,
    pub min_old_version: String,
}

#[derive(Debug, Deserialize)]
pub struct SetTargetRequest {
    pub device_id: String,
    pub target_version: String,
}

#[derive(Debug, Deserialize)]
pub struct BatchTargetRequest {
    pub device_ids: Vec<String>,
    pub target_version: String,
}

/// GET /admin - Web 管理界面
pub async fn web_panel() -> impl Responder {
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(include_str!("../../static/index.html"))
}

/// GET /admin/devices - 获取所有设备
pub async fn list_devices(state: web::Data<AppState>) -> impl Responder {
    #[derive(sqlx::FromRow, serde::Serialize)]
    struct DeviceInfo {
        device_id: String,
        current_version: Option<String>,
        last_update_time: Option<String>,
        last_status: Option<String>,
        target_version: Option<String>,
    }

    let devices: Vec<DeviceInfo> = sqlx::query_as(
        "SELECT device_id, current_version,
         datetime(last_update_time) as last_update_time,
         last_status,
         target_version
         FROM devices
         ORDER BY last_update_time DESC NULLS LAST"
    )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

    HttpResponse::Ok().json(devices)
}

/// GET /admin/logs/recent - 获取最近30分钟日志
pub async fn recent_logs(state: web::Data<AppState>) -> impl Responder {
    #[derive(sqlx::FromRow, serde::Serialize)]
    struct LogInfo {
        device_id: String,
        status: String,
        to_version: Option<String>,
        from_version: Option<String>,
        created_at: String,
    }

    let logs: Vec<LogInfo> = sqlx::query_as(
        "SELECT device_id, status, to_version, from_version,
         datetime(created_at) as created_at
         FROM update_logs
         WHERE created_at > datetime('now', '-30 minutes')
         ORDER BY created_at DESC"
    )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

    HttpResponse::Ok().json(logs)
}

/// GET /admin/device/{id}/history - 获取设备升级历史
pub async fn device_history(
    path: web::Path<String>,
    state: web::Data<AppState>,
) -> impl Responder {
    let device_id = path.into_inner();

    #[derive(sqlx::FromRow, serde::Serialize)]
    struct History {
        from_version: Option<String>,
        to_version: Option<String>,
        status: String,
        error_message: Option<String>,
        created_at: String,
    }

    let history: Vec<History> = sqlx::query_as(
        "SELECT from_version, to_version, status, error_message,
         datetime(created_at) as created_at
         FROM update_logs
         WHERE device_id = ?
         ORDER BY created_at DESC
         LIMIT 20"
    )
        .bind(&device_id)
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

    HttpResponse::Ok().json(history)
}

/// POST /admin/device/target - 设置目标版本（强制升级/回滚）
pub async fn set_target_version(
    body: web::Json<SetTargetRequest>,
    state: web::Data<AppState>,
) -> impl Responder {
    // 先检查设备是否存在
    let exists: Option<(String,)> = sqlx::query_as(
        "SELECT device_id FROM devices WHERE device_id = ?"
    )
        .bind(&body.device_id)
        .fetch_optional(&state.db)
        .await
        .unwrap();

    if exists.is_none() {
        return HttpResponse::NotFound().json(ApiResponse {
            success: false,
            message: "Device not found".to_string(),
        });
    }

    let result = sqlx::query(
        "UPDATE devices SET target_version = ? WHERE device_id = ?"
    )
        .bind(&body.target_version)
        .bind(&body.device_id)
        .execute(&state.db)
        .await;

    match result {
        Ok(_) => HttpResponse::Ok().json(ApiResponse {
            success: true,
            message: format!("Target version set to {} for device {}",
                             body.target_version, body.device_id),
        }),
        Err(e) => HttpResponse::InternalServerError().json(ApiResponse {
            success: false,
            message: e.to_string(),
        }),
    }
}

/// POST /admin/firmwares - 手动添加固件
pub async fn add_firmware(
    body: web::Json<AddFirmwareRequest>,
    state: web::Data<AppState>,
) -> impl Responder {
    let result = sqlx::query(
        "INSERT INTO firmwares (version, download_path, release_notes, min_old_version)
         VALUES (?, ?, ?, ?)"
    )
        .bind(&body.version)
        .bind(&body.download_path)
        .bind(&body.release_notes)
        .bind(&body.min_old_version)
        .execute(&state.db)
        .await;

    match result {
        Ok(_) => HttpResponse::Ok().json(ApiResponse {
            success: true,
            message: format!("Firmware {} added", body.version),
        }),
        Err(e) => HttpResponse::Conflict().json(ApiResponse {
            success: false,
            message: format!("Failed: {}", e),
        }),
    }
}

/// POST /admin/scan - 手动触发扫描
pub async fn trigger_scan(state: web::Data<AppState>) -> impl Responder {
    match state.scan_firmwares().await {
        Ok(n) => HttpResponse::Ok().json(ApiResponse {
            success: true,
            message: format!("Scanned {} new firmwares", n),
        }),
        Err(e) => HttpResponse::InternalServerError().json(ApiResponse {
            success: false,
            message: e.to_string(),
        }),
    }
}

/// GET /admin/firmwares - 列出所有固件
pub async fn list_firmwares(state: web::Data<AppState>) -> impl Responder {
    #[derive(sqlx::FromRow, serde::Serialize)]
    struct FirmwareInfo {
        version: String,
        download_path: String,
        release_notes: String,
        created_at: String,
        is_compressed: bool,
        original_size: Option<i64>,
        compressed_size: Option<i64>,
        checksum: Option<String>,
    }

    let firmwares: Vec<FirmwareInfo> = sqlx::query_as(
        "SELECT version, download_path, release_notes, datetime(created_at) as created_at,
         is_compressed, original_size, compressed_size, checksum
         FROM firmwares
         ORDER BY created_at DESC"
    )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

    HttpResponse::Ok().json(firmwares)
}

pub async fn batch_set_target(
    body: web::Json<BatchTargetRequest>,
    state: web::Data<AppState>,
) -> impl Responder {
    let mut success_count = 0;
    let mut failed_devices = vec![];

    for device_id in &body.device_ids {
        let result = sqlx::query(
            "UPDATE devices SET target_version = ? WHERE device_id = ?"
        )
            .bind(&body.target_version)
            .bind(device_id)
            .execute(&state.db)
            .await;

        match result {
            Ok(r) if r.rows_affected() > 0 => success_count += 1,
            _ => failed_devices.push(device_id.clone()),
        }
    }

    HttpResponse::Ok().json(json!({
        "success": true,
        "message": format!("成功设置 {} 个设备", success_count),
        "success_count": success_count,
        "failed_count": failed_devices.len(),
        "failed_devices": failed_devices
    }))
}

/// POST /admin/devices/batch-rollback - 批量回滚到上一版本
pub async fn batch_rollback(
    body: web::Json<Vec<String>>, // device_ids
    state: web::Data<AppState>,
) -> impl Responder {
    let mut success_count = 0;
    let mut results = vec![];

    for device_id in body.iter() {
        // 查询该设备最近成功的版本
        let last_success: Option<(String,)> = sqlx::query_as(
            "SELECT from_version FROM update_logs
             WHERE device_id = ? AND status = 'completed'
             ORDER BY created_at DESC LIMIT 1"
        )
            .bind(device_id)
            .fetch_optional(&state.db)
            .await
            .unwrap();

        if let Some((prev_version,)) = last_success {
            let result = sqlx::query(
                "UPDATE devices SET target_version = ? WHERE device_id = ?"
            )
                .bind(&prev_version)
                .bind(device_id)
                .execute(&state.db)
                .await;

            if result.is_ok() {
                success_count += 1;
                results.push(json!({
                    "device_id": device_id,
                    "rollback_to": prev_version,
                    "success": true
                }));
            } else {
                results.push(json!({
                    "device_id": device_id,
                    "success": false,
                    "error": "更新失败"
                }));
            }
        } else {
            results.push(json!({
                "device_id": device_id,
                "success": false,
                "error": "无历史版本"
            }));
        }
    }

    HttpResponse::Ok().json(json!({
        "success": true,
        "message": format!("成功回滚 {} 个设备", success_count),
        "results": results
    }))
}

/// POST /admin/firmwares/upload - 上传固件文件
pub async fn upload_firmware(
    mut payload: Multipart,
    state: web::Data<AppState>,
) -> impl Responder {
    let mut version = String::new();
    let mut filename = String::new();
    let mut file_data = Vec::new();

    // 解析 multipart 表单
    while let Ok(Some(mut field)) = payload.try_next().await {
        let content_disposition = field.content_disposition();

        // 先解包 Option
        let cd = match content_disposition {
            Some(cd) => cd,
            None => continue,
        };

        let name = cd.get_name().unwrap_or("");

        match name {
            "version" => {
                let bytes = field.try_next().await.unwrap_or_default().unwrap_or_default();
                version = String::from_utf8_lossy(&bytes).to_string();
            }
            "file" => {
                filename = cd.get_filename().unwrap_or("unknown.bin").to_string();
                while let Some(chunk) = field.try_next().await.unwrap_or_default() {
                    file_data.extend_from_slice(&chunk);
                }
            }
            _ => {}
        }
    }

    if version.is_empty() || file_data.is_empty() {
        return HttpResponse::BadRequest().json(ApiResponse {
            success: false,
            message: "Missing version or file".to_string(),
        });
    }

    // 保存原始文件
    let save_path = format!("./firmwares/{}", filename);
    let mut file = std::fs::File::create(&save_path).unwrap();
    file.write_all(&file_data).unwrap();

    // 自动压缩
    let compressed_path = format!("{}.gz", save_path);
    let (orig_size, comp_size, checksum) =
        crate::compress::compress_firmware(&save_path, &compressed_path).await;

    // 写入数据库
    let result = sqlx::query(
        "INSERT INTO firmwares
         (version, download_path, release_notes, min_old_version,
          is_compressed, original_size, compressed_size, checksum)
         VALUES (?, ?, ?, ?, 1, ?, ?, ?)
         ON CONFLICT(version) DO UPDATE SET
         download_path=excluded.download_path,
         is_compressed=1,
         original_size=excluded.original_size,
         compressed_size=excluded.compressed_size,
         checksum=excluded.checksum"
    )
        .bind(&version)
        .bind(format!("/firmwares/{}", filename))
        .bind(format!("Uploaded: {}", filename))
        .bind("1.0.0")
        .bind(orig_size as i64)
        .bind(comp_size as i64)
        .bind(&checksum)
        .execute(&state.db)
        .await;

    // 生成差分包（异步，不阻塞响应）
    let _ = state.generate_delta_patches().await;

    match result {
        Ok(_) => HttpResponse::Ok().json(json!({
            "success": true,
            "message": "Upload successful",
            "version": version,
            "original_size": orig_size,
            "compressed_size": comp_size,
            "compression_ratio": format!("{:.1}%", (1.0 - comp_size as f64 / orig_size as f64) * 100.0)
        })),
        Err(e) => HttpResponse::InternalServerError().json(ApiResponse {
            success: false,
            message: e.to_string(),
        }),
    }
}

/// GET /admin/stats - 获取统计数据
pub async fn get_stats(state: web::Data<AppState>) -> impl Responder {
    // 在线设备数（2分钟内活跃）
    let online_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM devices
         WHERE last_update_time > datetime('now', '-2 minutes')"
    )
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);

    // 总设备数
    let total_devices: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM devices")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);

    // 今日升级统计
    let today_stats: (i64, i64) = sqlx::query_as(
        "SELECT
            COUNT(CASE WHEN status = 'completed' THEN 1 END),
            COUNT(CASE WHEN status = 'failed' THEN 1 END)
         FROM update_logs
         WHERE created_at > datetime('now', '-1 day')"
    )
        .fetch_one(&state.db)
        .await
        .unwrap_or((0, 0));

    // 版本分布
    let version_dist: Vec<(String, i64)> = sqlx::query_as(
        "SELECT current_version, COUNT(*)
         FROM devices
         WHERE current_version IS NOT NULL
         GROUP BY current_version"
    )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

    // 最近7天升级趋势
    let daily_trend: Vec<(String, i64)> = sqlx::query_as(
        "SELECT
            date(created_at) as day,
            COUNT(*)
         FROM update_logs
         WHERE created_at > datetime('now', '-7 days')
         GROUP BY date(created_at)
         ORDER BY day"
    )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

    // 压缩节省流量统计
    let compression_stats: (i64, i64) = sqlx::query_as(
        "SELECT
            COALESCE(SUM(original_size), 0),
            COALESCE(SUM(compressed_size), 0)
         FROM firmwares
         WHERE is_compressed = 1"
    )
        .fetch_one(&state.db)
        .await
        .unwrap_or((0, 0));

    HttpResponse::Ok().json(json!({
        "online_count": online_count,
        "total_devices": total_devices,
        "offline_count": total_devices - online_count,
        "today_success": today_stats.0,
        "today_failed": today_stats.1,
        "today_total": today_stats.0 + today_stats.1,
        "success_rate": if today_stats.0 + today_stats.1 > 0 {
            (today_stats.0 as f64 / (today_stats.0 + today_stats.1) as f64 * 100.0).round()
        } else { 0.0 },
        "version_distribution": version_dist,
        "daily_trend": daily_trend,
        "compression": {
            "original_total": compression_stats.0,
            "compressed_total": compression_stats.1,
            "saved": compression_stats.0 - compression_stats.1,
            "saved_percent": if compression_stats.0 > 0 {
                ((compression_stats.0 - compression_stats.1) as f64 / compression_stats.0 as f64 * 100.0).round()
            } else { 0.0 }
        }
    }))
}