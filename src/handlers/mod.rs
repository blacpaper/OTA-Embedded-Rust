pub mod admin;
pub mod auth;
pub mod delta;
pub mod device;

use actix_web::{HttpRequest, http::header};
use crate::state::AppState;
use crate::jwt;

/// 从请求头提取 JWT Token
/// 格式: "Bearer <token>"
pub fn extract_token(req: &HttpRequest) -> Option<String> {
    req.headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|auth| {
            auth.strip_prefix("Bearer ")
                .map(|s| s.trim().to_string())
        })
}

/// 验证 JWT Token，返回 device_id
pub async fn verify_token(_state: &AppState, token: &str) -> Option<String> {
    match jwt::verify_device_token(token) {
        Ok(claims) => Some(claims.sub),
        Err(_) => None,
    }
}