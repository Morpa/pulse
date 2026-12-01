use crate::state::AppState;
use std::time::{Duration, Instant};
use tokio::{task::JoinSet, time::MissedTickBehavior};

const CHECK_EVERY: Duration = Duration::from_secs(10);
const TIMEOUT: Duration = Duration::from_secs(5);

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .user_agent("Pulse uptime monitor")
        .build()
        .expect("Failed to create HTTP Client")
}

pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(CHECK_EVERY);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

        loop {
            ticker.tick().await;
            if let Err(err) = check_all(&state).await {
                tracing::error!("a round of checks have failed: {err}");
            }
        }
    });
}

async fn check_all(state: &AppState) -> Result<(), sqlx::Error> {
    let monitors = sqlx::query!("SELECT id, url, is_up FROM monitors")
        .fetch_all(&state.pool)
        .await?;

    let mut checks = JoinSet::new();

    for monitor in monitors {
        let state = state.clone();
        checks
            .spawn(async move { check_one(&state, monitor.id, &monitor.url, monitor.is_up).await });
    }

    while let Some(finished) = checks.join_next().await {
        if let Ok(Err(err)) = finished {
            tracing::error!("saving a check has failed: {err}");
        }
    }
    Ok(())
}

pub async fn check_one(
    state: &AppState,
    id: i64,
    url: &str,
    was_up: Option<bool>,
) -> Result<(), sqlx::Error> {
    let started = Instant::now();
    let result = state.http.get(url).send().await;
    let elapsed = started.elapsed();

    let (is_up, status_code, response_ms) = match &result {
        Ok(response) => {
            let status = response.status();
            (
                status.is_success(),
                Some(i32::from(status.as_u16())),
                Some(elapsed.as_millis() as i32),
            )
        }
        Err(_) => (false, None, None),
    };

    sqlx::query!(
        r#"
        UPDATE monitors
        SET is_up = $1, status_code = $2, response_ms = $3, last_checked_at = now()
        WHERE id = $4
        "#,
        is_up,
        status_code,
        response_ms,
        id
    )
    .execute(&state.pool)
    .await?;

    metrics::gauge!("monitor_up","url"=>url.to_string()).set(if is_up { 1.0 } else { 0.0 });
    if result.is_ok() {
        metrics::gauge!("monitor_response_seconds", "url"=> url.to_string())
            .set(elapsed.as_secs_f64());
    }

    if was_up != Some(is_up) {
        if is_up {
            tracing::info!("monitor {id} is up");
        } else {
            tracing::warn!("monitor {id} is down");
        }
    }

    Ok(())
}
