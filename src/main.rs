mod models;
mod handlers;
mod state;

use actix_web::{web, App, HttpServer};
use state::AppState;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    println!("OTA Server starting on http://127.0.0.1:8080");

    // 创建共享状态
    let app_state = web::Data::new(AppState::new());

    HttpServer::new(move || {
        App::new()
            .app_data(app_state.clone())
            .route("/api/register", web::post().to(handlers::register_device))
            .route("/api/check", web::get().to(handlers::check_update))
            .route("/api/progress", web::post().to(handlers::report_progress))
            .route("/api/result", web::post().to(handlers::report_result))
            .route("/firmwares/{filename}", web::get().to(handlers::download_firmware))
    })
        .bind("127.0.0.1:8080")?
        .run()
        .await
}
