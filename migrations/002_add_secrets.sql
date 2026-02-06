-- 设备预共享密钥表
CREATE TABLE IF NOT EXISTS device_secrets (
    device_id TEXT PRIMARY KEY,
    secret TEXT NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

-- 添加 last_login 到 devices 表
ALTER TABLE devices ADD COLUMN last_login DATETIME;