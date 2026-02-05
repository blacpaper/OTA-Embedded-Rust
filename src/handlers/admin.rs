use actix_web::{web, HttpResponse, Responder};
use serde::Deserialize;
use crate::state::AppState;
use crate::models::ApiResponse;

#[derive(Debug, Deserialize)]
pub struct AddFirmwareRequest {
    pub version: String,
    pub download_path: String,
    pub release_notes: String,
    pub min_old_version: String,
}

// POST /admin/firmwares - 手动添加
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

// POST /admin/scan - 手动触发扫描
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

// GET /admin/firmwares - 列出所有
pub async fn list_firmwares(state: web::Data<AppState>) -> impl Responder {
    #[derive(sqlx::FromRow, serde::Serialize)]
    struct FirmwareInfo {
        version: String,
        download_path: String,
        release_notes: String,
        created_at: String,
    }

    let firmwares: Vec<FirmwareInfo> = sqlx::query_as(
        "SELECT version, download_path, release_notes, datetime(created_at) as created_at 
         FROM firmwares 
         ORDER BY created_at DESC"
    )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

    HttpResponse::Ok().json(firmwares)
}