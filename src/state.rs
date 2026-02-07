use sqlx::{Pool, Sqlite};
use sqlx::sqlite::SqlitePoolOptions;
use std::fs;
use std::path::Path;
use regex::Regex;

/// 应用状态
pub struct AppState {
    /// 数据库连接池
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

        // 执行完整初始化脚本（合并所有migrations）
        sqlx::query(include_str!("../migrations/init.sql"))
            .execute(&db)
            .await
            .ok();

        let state = Self { db };

        // 启动实时自动扫描
        match state.scan_firmwares().await {
            Ok(n) => println!("扫描完成，新增 {} 个固件", n),
            Err(e) => println!("扫描失败: {}", e),
        }

        // 生成差分包
        match state.generate_delta_patches().await {
            Ok(n) => println!("生成 {} 个差分包", n),
            Err(e) => println!("差分包生成失败: {}", e),
        }

        println!("Database initialized");
        state
    }

    /// 扫描firmwares目录，自动发现并注册新固件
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
            let exists: Option<(i64,)> = sqlx::query_as(
                "SELECT id FROM firmwares WHERE version = ?"
            )
                .bind(&version)
                .fetch_optional(&self.db)
                .await?;

            if exists.is_none() {
                let original_path = format!("firmwares/{}", filename);
                let compressed_path = format!("{}.gz", original_path);

                // 自动压缩并计算checksum
                let (orig_size, comp_size, checksum) =
                    crate::compress::compress_firmware(&original_path, &compressed_path).await;

                sqlx::query(
                    "INSERT INTO firmwares
                     (version, download_path, release_notes, min_old_version,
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

                println!(
                    "添加固件: {} ({}KB → {}KB, {:.1}%)",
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

    /// 为相邻版本生成差分包
    pub async fn generate_delta_patches(&self) -> Result<u64, sqlx::Error> {
        // 获取所有版本，排序
        let versions: Vec<(String, String)> = sqlx::query_as(
            "SELECT version, download_path FROM firmwares ORDER BY created_at"
        )
            .fetch_all(&self.db)
            .await?;

        let mut generated = 0;

        // 为相邻版本生成差分包
        for i in 0..versions.len().saturating_sub(1) {
            let (from_ver, from_path) = &versions[i];
            let (to_ver, to_path) = &versions[i + 1];

            let patch_path = format!("patches/{}-{}.patch", from_ver, to_ver);
            std::fs::create_dir_all("patches").ok();

            if !Path::new(&patch_path).exists() {
                match crate::delta::generate_patch(
                    &format!(".{}", from_path),
                    &format!(".{}", to_path),
                    &patch_path
                ) {
                    Ok((orig, patch)) => {
                        sqlx::query(
                            "INSERT INTO delta_patches
                             (from_version, to_version, patch_path, patch_size, original_size)
                             VALUES (?, ?, ?, ?, ?)"
                        )
                            .bind(from_ver)
                            .bind(to_ver)
                            .bind(&patch_path)
                            .bind(patch as i64)
                            .bind(orig as i64)
                            .execute(&self.db)
                            .await?;

                        println!(
                            "✅ 生成差分包: {} → {} ({}KB → {}KB)",
                            from_ver, to_ver, orig / 1024, patch / 1024
                        );
                        generated += 1;
                    }
                    Err(e) => println!("❌ 生成失败: {}", e),
                }
            }
        }

        Ok(generated)
    }
}