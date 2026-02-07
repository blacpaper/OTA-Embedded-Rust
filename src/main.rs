mod models;
mod handlers;
mod state;
mod jwt;
mod compress;
mod delta;

use actix_web::{web, App, HttpServer};
use actix_files::Files;
use state::AppState;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    println!("OTA Server starting on http://127.0.0.1:8080 ");
    println!("Admin panel: http://127.0.0.1:8080/admin");

    let app_state = web::Data::new(AppState::new().await);

    HttpServer::new(move || {
        App::new()
            .app_data(app_state.clone())
            .service(Files::new("/static", "./static"))
            // 设备端API
            .route("/api/register", web::post().to(handlers::device::register_device))
            .route("/api/check", web::get().to(handlers::device::check_update))
            .route("/api/progress", web::post().to(handlers::device::report_progress))
            .route("/api/result", web::post().to(handlers::device::report_result))
            .route("/api/heartbeat", web::post().to(handlers::device::heartbeat))
            .route("/firmwares/{filename}", web::get().to(handlers::device::download_firmware))
            // 认证API
            .route("/api/auth/login", web::post().to(handlers::auth::device_login))
            .route("/api/auth/refresh", web::post().to(handlers::auth::refresh_token))
            // 增量更新API
            .route("/api/delta/check", web::get().to(handlers::delta::check_delta))
            .route("/api/delta/download", web::get().to(handlers::delta::download_delta))
            // 批量操作API
            .route("/admin/devices/batch", web::post().to(handlers::admin::batch_set_target))
            .route("/admin/devices/batch-rollback", web::post().to(handlers::admin::batch_rollback))
            // 固件上传
            .route("/admin/firmwares/upload", web::post().to(handlers::admin::upload_firmware))
            // 图表统计
            .route("/admin/stats", web::get().to(handlers::admin::get_stats))
            // 管理后台 Web 界面 & API
            .route("/admin", web::get().to(handlers::admin::web_panel))
            .route("/admin/devices", web::get().to(handlers::admin::list_devices))
            .route("/admin/logs/recent", web::get().to(handlers::admin::recent_logs))
            .route("/admin/device/{id}/history", web::get().to(handlers::admin::device_history))
            .route("/admin/device/target", web::post().to(handlers::admin::set_target_version))
            .route("/admin/firmwares", web::post().to(handlers::admin::add_firmware))
            .route("/admin/firmwares", web::get().to(handlers::admin::list_firmwares))
            .route("/admin/scan", web::post().to(handlers::admin::trigger_scan))
    })
        .bind("127.0.0.1:8080")?
        .run()
        .await
}