use actix_web::{web, HttpResponse, Responder, HttpRequest};
use crate::state::AppState;
use crate::jwt;
use crate::models::{DeltaCheckQuery, DeltaCheckResponse, DeltaDownloadQuery};

/// GET /api/delta/check?from=1.0.0&to=1.0.1
pub async fn check_delta(
    query: web::Query<DeltaCheckQuery>,
    req: HttpRequest,
    state: web::Data<AppState>,
) -> impl Responder {
    // JWT 验证
    let token = match super::extract_token(&req) {
        Some(t) => t,
        None => return HttpResponse::Unauthorized().json(serde_json::json!({"error": "Missing token"})),
    };

    if let Err(e) = jwt::verify_device_token(&token) {
        return HttpResponse::Unauthorized().json(serde_json::json!({"error": e}));
    }

    let patch_exists: Option<(i64,)> = sqlx::query_as(
        "SELECT 1 FROM delta_patches WHERE from_version = ? AND to_version = ?"
    )
        .bind(&query.from)
        .bind(&query.to)
        .fetch_optional(&state.db)
        .await
        .unwrap();

    if patch_exists.is_some() {
        HttpResponse::Ok().json(DeltaCheckResponse {
            has_patch: true,
            download_url: format!("/api/delta/download?from={}&to={}", query.from, query.to).into(),
        })
    } else {
        HttpResponse::Ok().json(DeltaCheckResponse {
            has_patch: false,
            download_url: None,
        })
    }
}

/// GET /api/delta/download?from=1.0.0&to=1.0.1
pub async fn download_delta(
    query: web::Query<DeltaDownloadQuery>,
    req: HttpRequest,
    state: web::Data<AppState>,
) -> impl Responder {
    // JWT 验证
    let token = match super::extract_token(&req) {
        Some(t) => t,
        None => return HttpResponse::Unauthorized().json(serde_json::json!({"error": "Missing token"})),
    };

    if let Err(e) = jwt::verify_device_token(&token) {
        return HttpResponse::Unauthorized().json(serde_json::json!({"error": e}));
    }

    // 验证差分包存在
    let patch_exists: Option<(String,)> = sqlx::query_as(
        "SELECT patch_path FROM delta_patches WHERE from_version = ? AND to_version = ?"
    )
        .bind(&query.from)
        .bind(&query.to)
        .fetch_optional(&state.db)
        .await
        .unwrap();

    let patch_path = match patch_exists {
        Some((path,)) => path,
        None => return HttpResponse::NotFound().json(serde_json::json!({"error": "Patch not found"})),
    };

    match actix_files::NamedFile::open(&patch_path) {
        Ok(file) => file.into_response(&req),
        Err(_) => HttpResponse::NotFound().json(serde_json::json!({"error": "Patch file not found"})),
    }
}