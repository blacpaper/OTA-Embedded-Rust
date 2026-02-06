use sqlx::{Pool, Sqlite};
use sqlx::sqlite::SqlitePoolOptions;
use std::fs;
use std::path;
use regex::Regex;

// 应用状态
pub struct AppState {
    // 数据库连接池
    pub db: Pool<Sqlite>,
}

impl AppState {
    pub async fn new() -> Self {
        // 创建数据库连接池
        let db = SqlitePoolOptions::new()
            .max_connections(5)
            .connect("sqlite:ota.db")
            .await
            .expect("Can't connect to database");

        // 执行初始化脚本
        sqlx::query(include_str!("../migrations/001_init.sql"))
            .execute(&db)
            .await
            .expect("Failed to initialize database");

        sqlx::query(include_str!("../migrations/002_add_secrets.sql"))
            .execute(&db)
            .await
            .expect("Failed to execute 002_add_secrets.sql");

        sqlx::query(include_str!("../migrations/003_add_compression.sql"))
            .execute(&db)
            .await
            .expect("Failed to execute 003_add_compression.sql");

        let state = Self { db };

        // 启动实时自动扫描
        match state.scan_firmwares().await {
            Ok(n) => println!("扫描完成，新增 {} 个固件", n),
            Err(e) => println!("扫描失败: {}", e),
        }

        // // 插入默认固件
        // let _ = sqlx::query(
        //     "INSERT OR IGNORE INTO firmwares (version, download_path, release_notes, min_old_version)
        //      VALUES ('1.0.3', '/firmwares/v1.0.3.bin', '修复部分已知问题', '1.0.0')")
        //     .execute(&db)
        //     .await;

        println!("Database initialized");

        state
    }

    pub async fn scan_firmwares(&self) -> Result<u64, sqlx::Error> {
        let mut added = 0;
        let firmware_dir = "./firmwares";

        let re = Regex::new(r"v?(\d+\.\d+\.\d+).*\.bin$").unwrap();

        let entries = match fs::read_dir(firmware_dir) {
            Ok(e) => e,
            Err(e) => {
                println!("无法读取目录 {}: {}", firmware_dir, e);
                return Ok(0);
            }
        };

        for entry in entries.flatten() {
            let filename = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();

            if !path.is_file() || !filename.ends_with(".bin") {
                continue;
            }

            let version = match re.captures(&filename) {
                Some(m) => m.get(1).unwrap().as_str().to_string(),
                None => {
                    println!("跳过无法解析版本的文件: {}", filename);
                    continue;
                }
            };

            // 检查是否已存在
            let exists: Option<(i64, )> = sqlx::query_as(
                "SELECT id FROM firmwares WHERE version = ?"
            )
                .bind(&version)
                .fetch_optional(&self.db)
                .await?;

            if exists.is_none() {
                let original_path = format!("firmwares/{}", filename);
                let compressed_path = format!("{}.gz", original_path);

                // 自动压缩
                let (orig_size, comp_size, checksum) =
                    crate::compress::compress_firmware(&original_path, &compressed_path).await;

                sqlx::query(
                    "INSERT INTO firmwares (version, download_path, release_notes, min_old_version,
             is_compressed, original_size, compressed_size, checksum)
             VALUES (?, ?, ?, ?, 1, ?, ?, ?)"
                )
                    .bind(&version)
                    .bind(format!("/firmwares/{}", filename))
                    .bind(format!("自动扫描: {}", filename))
                    .bind("1.0.0")
                    .bind(orig_size as i64)
                    .bind(comp_size as i64)
                    .bind(&checksum)
                    .execute(&self.db)
                    .await?;

                println!("添加固件: {} ({}KB → {}KB, {:.1}%)",
                         filename,
                         orig_size / 1024,
                         comp_size / 1024,
                         (comp_size as f64 / orig_size as f64) * 100.0
                );
                added += 1;
            }
        }

        Ok(added)
    }
}