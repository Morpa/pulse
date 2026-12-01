mod checker;
mod error;
mod routes;
mod state;
mod telemetry;

use crate::state::AppState;
use axum::http::{HeaderName, Method, header::CONTENT_TYPE};
use axum::middleware;
use axum::{
    Router,
    routing::{delete, get},
};
use sqlx::postgres::PgPoolOptions;
use tower_http::cors::{Any, CorsLayer};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let metrics_handle = telemetry::install_recorder();

    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL")?;

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    sqlx::migrate!().run(&pool).await?;

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::DELETE])
        .allow_headers([CONTENT_TYPE, HeaderName::from_static("x-client")]);

    let state = AppState {
        pool,
        http: checker::http_client(),
    };

    checker::spawn(state.clone());

    let app = Router::new()
        .route(
            "/monitors",
            get(routes::list_monitors).post(routes::create_monitor),
        )
        .route("/monitors/{id}", delete(routes::delete_monitor))
        .route_layer(middleware::from_fn(telemetry::track_http))
        .route(
            "/metrics",
            get(move || std::future::ready(metrics_handle.render())),
        )
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    tracing::info!("server started");
    axum::serve(listener, app).await?;

    Ok(())
}
