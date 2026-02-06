mod models;
mod handlers;
mod state;
mod jwt;
mod compress;

use actix_web::{web, App, HttpServer};
use state::AppState;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    println!("OTA Server starting on http://127.0.0.1:8080");

    // 异步初始化数据库
    let app_state = web::Data::new(AppState::new().await);

    HttpServer::new(move || {
        App::new()
            .app_data(app_state.clone())
            .route("/api/register", web::post().to(handlers::register_device))
            .route("/api/check", web::get().to(handlers::check_update))
            .route("/api/progress", web::post().to(handlers::report_progress))
            .route("/api/result", web::post().to(handlers::report_result))
            .route("/firmwares/{filename}", web::get().to(handlers::download_firmware))
            .route("/admin/firmwares", web::post().to(handlers::admin::add_firmware))
            .route("/admin/firmwares", web::get().to(handlers::admin::list_firmwares))
            .route("/admin/scan", web::post().to(handlers::admin::trigger_scan))
            .route("/api/auth/login", web::post().to(handlers::auth::device_login))
            .route("/api/auth/refresh", web::post().to(handlers::auth::refresh_token))
            .route("/api/auth/signature", web::get().to(handlers::auth::get_test_signature))

    })
        .bind("127.0.0.1:8080")?
        .run()
        .await
}
