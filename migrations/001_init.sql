-- 设备表
CREATE TABLE IF NOT EXISTS devices (
    device_id TEXT PRIMARY KEY,
    token TEXT NOT NULL UNIQUE,
    registered_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    current_version TEXT,
    last_progress INTEGER,
    last_status TEXT,
    last_update_time DATETIME,
    target_version TEXT
);

-- 固件版本表
CREATE TABLE IF NOT EXISTS firmwares (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    version TEXT NOT NULL UNIQUE,
    download_path TEXT NOT NULL,
    release_notes TEXT,
    min_old_version TEXT,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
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