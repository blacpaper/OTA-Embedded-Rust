use jsonwebtoken::{encode, decode, Header, Validation, EncodingKey, DecodingKey};
use serde::{Serialize, Deserialize};
use chrono::{Utc, Duration};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use hex;

type HmacSha256 = Hmac<Sha256>;

const JWT_SECRET: &[u8] = b"OTA-Server-Dev-Secret-2026";
const DEVICE_TOKEN_EXPIRY_DAYS: i64 = 30;
const ADMIN_TOKEN_EXPIRY_HOURS: i64 = 24;

#[derive(Serialize, Deserialize, Debug)]
pub struct DeviceClaims {
    pub sub: String,
    pub jti: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct AdminClaims {
    pub sub: String,
    pub role: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct RefreshClaims {
    pub sub: String,
    pub jti: String,
    pub iat: i64,
    pub exp: i64,
    pub token_type: String,
}

// 生成设备访问Token
pub fn generate_device_token(device_id: &str) -> String {
    let now = Utc::now();
    let claims = DeviceClaims {
        sub: device_id.to_string(),
        jti: uuid::Uuid::new_v4().to_string(),
        iat: now.timestamp(),
        exp: (now + Duration::days(DEVICE_TOKEN_EXPIRY_DAYS)).timestamp(),
    };
    encode(&Header::default(), &claims, &EncodingKey::from_secret(JWT_SECRET)).unwrap()
}

// 生成Refresh Token
pub fn generate_refresh_token(device_id: &str) -> String {
    let now = Utc::now();
    let claims = RefreshClaims {
        sub: device_id.to_string(),
        jti: uuid::Uuid::new_v4().to_string(),
        iat: now.timestamp(),
        exp: (now + Duration::days(DEVICE_TOKEN_EXPIRY_DAYS * 2)).timestamp(),
        token_type: "refresh".to_string(),
    };
    encode(&Header::default(), &claims, &EncodingKey::from_secret(JWT_SECRET)).unwrap()
}

// 验证设备 Token
pub fn verify_device_token(token: &str) -> Result<DeviceClaims, String> {
    decode::<DeviceClaims>(
        token,
        &DecodingKey::from_secret(JWT_SECRET),
        &Validation::default(),
    )
        .map(|data| data.claims)
        .map_err(|e| format!("Invalid token: {}", e))
}

// 验证 Refresh Token
pub fn verify_refresh_token(token: &str) -> Result<RefreshClaims, String> {
    decode::<RefreshClaims>(
        token,
        &DecodingKey::from_secret(JWT_SECRET),
        &Validation::default(),
    )
        .map(|data| data.claims)
        .map_err(|e| format!("Invalid refresh token: {}", e))
}

// 生成管理员 Token
pub fn generate_admin_token(username: &str) -> String {
    let now = Utc::now();
    let claims = AdminClaims {
        sub: username.to_string(),
        role: "admin".to_string(),
        iat: now.timestamp(),
        exp: (now + Duration::hours(ADMIN_TOKEN_EXPIRY_HOURS)).timestamp(),
    };
    encode(&Header::default(), &claims, &EncodingKey::from_secret(JWT_SECRET)).unwrap()
}

// 验证管理员 Token
pub fn verify_admin_token(token: &str) -> Result<AdminClaims, String> {
    decode::<AdminClaims>(
        token,
        &DecodingKey::from_secret(JWT_SECRET),
        &Validation::default(),
    )
        .map(|data| data.claims)
        .map_err(|e| format!("Invalid admin token: {}", e))
}

// 验证设备签名
pub fn verify_device_signature(device_id: &str, timestamp: i64, signature: &str, secret: &str) -> bool {
    let now = Utc::now().timestamp();
    if (now - timestamp).abs() > 300 {
        return false;
    }
    let expected = generate_signature(device_id, timestamp, secret);
    signature == expected
}

// 生成签名
pub fn generate_signature(device_id: &str, timestamp: i64, secret: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(format!("{}:{}", device_id, timestamp).as_bytes());
    hex::encode(mac.finalize().into_bytes())
}