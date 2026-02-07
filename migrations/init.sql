-- OTA Service Database Initialization

-- ============================================
-- 001_init.sql: 基础表结构（完整版）
-- ============================================

-- 设备表
CREATE TABLE IF NOT EXISTS devices (
    device_id TEXT PRIMARY KEY,
    token TEXT NOT NULL UNIQUE,
    registered_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    current_version TEXT,
    last_progress INTEGER,
    last_status TEXT,
    last_update_time DATETIME,
    target_version TEXT,
    last_login DATETIME
);

-- 固件版本表（合并 001 + 003，避免 ALTER TABLE）
CREATE TABLE IF NOT EXISTS firmwares (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    version TEXT NOT NULL UNIQUE,
    download_path TEXT NOT NULL,
    release_notes TEXT,
    min_old_version TEXT,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    compressed BOOLEAN DEFAULT 0,
    original_size INTEGER,
    compressed_size INTEGER,
    checksum TEXT
);

-- 升级记录表
CREATE TABLE IF NOT EXISTS update_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id TEXT NOT NULL,
    from_version TEXT,
    to_version TEXT,
    status TEXT NOT NULL,
    progress INTEGER,
    error_message TEXT,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (device_id) REFERENCES devices(device_id)
);

-- ============================================
-- 002_add_secrets.sql: 设备密钥管理
-- ============================================

CREATE TABLE IF NOT EXISTS device_secrets (
    device_id TEXT PRIMARY KEY,
    secret TEXT NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (device_id) REFERENCES devices(device_id)
);

-- ============================================
-- 004_add_download_progress.sql: 下载进度追踪
-- ============================================

CREATE TABLE IF NOT EXISTS download_progress (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id TEXT NOT NULL,
    firmware_version TEXT NOT NULL,
    byte_start INTEGER NOT NULL,
    byte_end INTEGER NOT NULL,
    downloaded_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (device_id) REFERENCES devices(device_id)
);

-- ============================================
-- 005_add_delta_patch.sql: 增量更新支持
-- ============================================

CREATE TABLE IF NOT EXISTS delta_patches (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    from_version TEXT NOT NULL,
    to_version TEXT NOT NULL,
    patch_path TEXT NOT NULL,
    patch_size INTEGER NOT NULL,
    original_size INTEGER NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(from_version, to_version)
);

-- 创建索引
CREATE INDEX IF NOT EXISTS idx_devices_id ON devices(device_id);
CREATE INDEX IF NOT EXISTS idx_firmwares_version ON firmwares(version);
CREATE INDEX IF NOT EXISTS idx_firmwares_created ON firmwares(created_at);
CREATE INDEX IF NOT EXISTS idx_delta_patches_versions ON delta_patches(from_version, to_version);
CREATE INDEX IF NOT EXISTS idx_update_logs_device ON update_logs(device_id);