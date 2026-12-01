use crate::{checker, error::AppError, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use shared::{Monitor, NewMonitor};
use url::Url;

pub fn client_name(headers: &HeaderMap) -> String {
    headers
        .get("x-client")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("unknown")
        .to_string()
}

fn validate_url(input: &str) -> Result<String, AppError> {
    let input = input.trim();

    if input.is_empty() {
        return Err(AppError::BadRequest("URL cannot be empty".to_string()));
    }
    if input.len() > 2048 {
        return Err(AppError::BadRequest("URL to long".to_string()));
    }

    let url = Url::parse(input).map_err(|_| AppError::BadRequest("Invalid URL".to_string()))?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err(AppError::BadRequest(
            "only http:// and https:// URLs can be monitored".to_string(),
        ));
    }

    Ok(url.to_string())
}

// GET /monitors
pub async fn list_monitors(State(state): State<AppState>) -> Result<Json<Vec<Monitor>>, AppError> {
    let monitors = sqlx::query_as!(
        Monitor,
        r#"
            SELECT id, url, is_up, status_code, response_ms,
                    EXTRACT(EPOCH FROM now() - last_checked_at)::BIGINT AS "checked_secs_ago?"
            FROM monitors
            ORDER BY id
        "#
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(monitors))
}

// POST /monitors
pub async fn create_monitor(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(new_monitor): Json<NewMonitor>,
) -> Result<(StatusCode, Json<Monitor>), AppError> {
    let url = validate_url(&new_monitor.url)?;

    let monitor = sqlx::query_as!(
        Monitor,
        r#"
            INSERT INTO monitors (url) VALUES ($1)
            RETURNING id, url, is_up, status_code, response_ms,
                EXTRACT(EPOCH FROM now() - last_checked_at)::BIGINT AS "checked_secs_ago?"
        "#,
        url
    )
    .fetch_one(&state.pool)
    .await?;

    tracing::info!(client = %client_name(&headers),url = %monitor.url, "monitor added");

    let (id, url) = (monitor.id, monitor.url.clone());
    tokio::spawn(async move {
        if let Err(err) = checker::check_one(&state, id, &url, None).await {
            tracing::error!("error checking monitor {id}: {err}")
        }
    });

    Ok((StatusCode::CREATED, Json(monitor)))
}

// DELETE /monitors/:id
pub async fn delete_monitor(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let result = sqlx::query!("DELETE FROM monitors WHERE id = $1", id)
        .execute(&state.pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::Notfound);
    };

    tracing::info!(id, "monitor removed");

    Ok(StatusCode::NO_CONTENT)
}
