use actix_web::{web, HttpResponse, Responder};
use serde::Deserialize;
use serde_json::json;
use chrono::Utc;
use crate::models::*;
use crate::state::AppState;
use crate::jwt;

#[derive(Deserialize)]
pub struct TestSigQuery {
    pub device_id: String,
}

// POST /api/auth/login - 设备登录获取 JWT
pub async fn device_login(
    body: web::Json<AuthRequest>,
    state: web::Data<AppState>,
) -> impl Responder {
    // 1. 查询设备密钥
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT secret FROM device_secrets WHERE device_id = ?"
    )
        .bind(&body.device_id)
        .fetch_optional(&state.db)
        .await
        .unwrap();

    let secret = match row {
        Some((s,)) => s,
        None => {
            return HttpResponse::Unauthorized().json(ApiResponse {
                success: false,
                message: "Device not registered".to_string(),
            });
        }
    };

    // 2. 验证签名（不跳过！）
    if !crate::jwt::verify_device_signature(&body.device_id, body.timestamp, &body.signature, &secret) {
        return HttpResponse::Unauthorized().json(ApiResponse {
            success: false,
            message: "Invalid signature or timestamp expired".to_string(),
        });
    }

    // 3. 生成 JWT
    let access_token = crate::jwt::generate_device_token(&body.device_id);
    let refresh_token = crate::jwt::generate_refresh_token(&body.device_id);

    // 4. 更新登录时间
    let _ = sqlx::query(
        "UPDATE devices SET last_login = datetime('now') WHERE device_id = ?"
    )
        .bind(&body.device_id)
        .execute(&state.db)
        .await;

    HttpResponse::Ok().json(AuthResponse {
        access_token,
        refresh_token,
        expires_in: 30 * 24 * 60 * 60,
        token_type: "Bearer".to_string(),
    })
}

// POST /api/auth/refresh - 刷新 Token
pub async fn refresh_token(
    body: web::Json<RefreshRequest>,
) -> impl Responder {
    match jwt::verify_refresh_token(&body.refresh_token) {
        Ok(claims) => {
            let new_access = jwt::generate_device_token(&claims.sub);
            let new_refresh = jwt::generate_refresh_token(&claims.sub);

            HttpResponse::Ok().json(AuthResponse {
                access_token: new_access,
                refresh_token: new_refresh,
                expires_in: 30 * 24 * 60 * 60,
                token_type: "Bearer".to_string(),
            })
        }
        Err(e) => HttpResponse::Unauthorized().json(ApiResponse {
            success: false,
            message: e,
        }),
    }
}

// GET /api/auth/signature?device_id=xxx
// 返回计算好的签名（测试用，生产环境删除）
pub async fn get_test_signature(
    query: web::Query<TestSigQuery>,
    state: web::Data<AppState>,
) -> impl Responder {
    let timestamp = chrono::Utc::now().timestamp();

    // 先确保 devices 表中有记录
    let _ = sqlx::query(
        "INSERT OR IGNORE INTO devices (device_id, token, registered_at) VALUES (?, ?, datetime('now'))"
    )
        .bind(&query.device_id)
        .bind("temp")  // 临时token，后续被JWT替代
        .execute(&state.db)
        .await;

    // 查询或创建 secret
    let secret = match sqlx::query_as::<_, (String,)>(
        "SELECT secret FROM device_secrets WHERE device_id = ?"
    )
        .bind(&query.device_id)
        .fetch_optional(&state.db)
        .await
        .unwrap() {
            Some((s,)) => s,
            None => {
                // 自动创建
                let new_secret = uuid::Uuid::new_v4().to_string();
                sqlx::query("INSERT INTO device_secrets (device_id, secret) VALUES (?, ?)")
                    .bind(&query.device_id)
                    .bind(&new_secret)
                    .execute(&state.db)
                    .await
                    .unwrap();
                new_secret
        }
    };

    let signature = crate::jwt::generate_signature(&query.device_id, timestamp, &secret);

    HttpResponse::Ok().json(json!({
        "device_id": query.device_id,
        "timestamp": timestamp,
        "signature": signature,
        "curl": format!(
            r#"curl -X POST http://localhost:8080/api/auth/login -H 'Content-Type: application/json' -d '{{"device_id":"{}","signature":"{}","timestamp":{}}}'"#,
            query.device_id, signature, timestamp
        )
    }))
}

