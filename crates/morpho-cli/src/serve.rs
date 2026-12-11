//! morpho serve: a local HTTP API over the conversion engine.
//!
//! Endpoints (JSON):
//!   GET  /formats           full conversion matrix
//!   GET  /engines           engine availability
//!   POST /convert           submit jobs: {files, target, output_dir?, quality?, preset?}
//!   GET  /jobs              all jobs with live status
//!   GET  /jobs/{id}         one job
//!   POST /jobs/{id}/cancel  cancel a queued or running job
//!
//! Binds 127.0.0.1 only — this API is for local automation, never exposed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::extract::{Path, Request, State};
use axum::http::{header, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;

use morpho_engine::queue::{JobEngine, JobEvent, JobOptions};
use morpho_engine::Format;

const MAX_RETAINED_JOBS: usize = 1000;

fn lock_jobs(jobs: &Mutex<HashMap<u64, JobView>>) -> MutexGuard<'_, HashMap<u64, JobView>> {
    jobs.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn is_terminal_status(status: &str) -> bool {
    matches!(status, "done" | "failed" | "cancelled")
}

fn prune_finished_jobs(jobs: &mut HashMap<u64, JobView>, max_retained: usize) {
    if jobs.len() <= max_retained {
        return;
    }
    let excess = jobs.len() - max_retained;
    let mut finished_ids: Vec<u64> = jobs
        .iter()
        .filter(|(_, v)| is_terminal_status(&v.status))
        .map(|(&id, _)| id)
        .collect();
    finished_ids.sort_unstable();
    for id in finished_ids.into_iter().take(excess) {
        jobs.remove(&id);
    }
}

fn is_loopback_host(host: &str) -> bool {
    let trimmed = host.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return false;
    }
    if let Some(rest) = trimmed.strip_prefix("[::1]") {
        return rest.is_empty()
            || rest
                .strip_prefix(':')
                .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    }
    let bare = match trimmed.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => h,
        _ => trimmed.as_str(),
    };
    matches!(bare, "127.0.0.1" | "localhost")
}

fn is_loopback_origin(origin: &str) -> bool {
    let trimmed = origin.trim();
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"));
    match rest {
        Some(host_and_path) => {
            let host = host_and_path.split('/').next().unwrap_or("");
            !host_and_path.contains('/') && is_loopback_host(host)
        }
        None => false,
    }
}

/// DNS-rebinding & CSRF defense for the unauthenticated local automation API:
/// - Every request must carry a loopback Host header.
/// - State-changing requests from browsers must not carry a cross-site Origin
///   or Sec-Fetch-Site header (CLI/curl clients without those headers still work).
async fn guard_local_request(req: Request, next: Next) -> Response {
    let host_ok = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(is_loopback_host);
    if !host_ok {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "non-loopback Host header rejected" })),
        )
            .into_response();
    }

    let is_mutating = !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if is_mutating {
        if let Some(origin) = req.headers().get(header::ORIGIN) {
            let origin_ok = origin.to_str().ok().is_some_and(is_loopback_origin);
            if !origin_ok {
                return (
                    StatusCode::FORBIDDEN,
                    Json(json!({ "error": "cross-origin request rejected" })),
                )
                    .into_response();
            }
        }
        if let Some(fetch_site) = req.headers().get("sec-fetch-site") {
            let site_ok = fetch_site
                .to_str()
                .ok()
                .is_some_and(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "same-origin" | "none"));
            if !site_ok {
                return (
                    StatusCode::FORBIDDEN,
                    Json(json!({ "error": "cross-site request rejected" })),
                )
                    .into_response();
            }
        }
    }

    next.run(req).await
}

#[derive(Clone)]
struct AppState {
    engine: Arc<JobEngine>,
    jobs: Arc<Mutex<HashMap<u64, JobView>>>,
}

#[derive(Serialize, Clone)]
struct JobView {
    id: u64,
    source: String,
    target: String,
    status: String,
    progress: f32,
    note: String,
    output: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct ConvertRequest {
    files: Vec<String>,
    target: String,
    #[serde(default)]
    output_dir: Option<String>,
    #[serde(default)]
    quality: Option<u8>,
    #[serde(default)]
    preset: Option<String>,
}

async fn formats(State(_state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "formats": morpho_engine::queue::ui_matrix() }))
}

async fn engines(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "engines": state.engine.engines().status() }))
}

async fn convert(
    State(state): State<AppState>,
    Json(req): Json<ConvertRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let target: Format = req
        .target
        .parse()
        .map_err(|e: String| (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))))?;
    if req.files.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "no files given" })),
        ));
    }
    let mut ids = Vec::new();
    for f in &req.files {
        let opts = JobOptions {
            target,
            output_dir: req.output_dir.as_ref().map(PathBuf::from),
            quality: req.quality,
            preset: req.preset.clone(),
        };
        let id = state.engine.submit(PathBuf::from(f), opts);
        let mut jobs = lock_jobs(&state.jobs);
        jobs.insert(
            id,
            JobView {
                id,
                source: f.clone(),
                target: req.target.clone(),
                status: "queued".into(),
                progress: 0.0,
                note: String::new(),
                output: None,
                error: None,
            },
        );
        prune_finished_jobs(&mut jobs, MAX_RETAINED_JOBS);
        ids.push(id);
    }
    Ok(Json(json!({ "jobs": ids })))
}

async fn list_jobs(State(state): State<AppState>) -> Json<serde_json::Value> {
    let jobs = lock_jobs(&state.jobs);
    let mut list: Vec<&JobView> = jobs.values().collect();
    list.sort_by_key(|j| j.id);
    Json(json!({ "jobs": list }))
}

async fn get_job(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let jobs = lock_jobs(&state.jobs);
    jobs.get(&id)
        .map(|j| Json(json!({ "job": j })))
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": format!("no job #{id}") })),
            )
        })
}

async fn cancel_job(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    {
        let jobs = lock_jobs(&state.jobs);
        match jobs.get(&id) {
            None => {
                return Err((
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": format!("no job #{id}") })),
                ));
            }
            Some(j) => {
                if j.status != "queued" && j.status != "running" {
                    return Err((
                        StatusCode::CONFLICT,
                        Json(json!({ "error": format!("job #{id} already {}", j.status) })),
                    ));
                }
            }
        }
    }
    state.engine.cancel(id);
    Ok(Json(json!({ "cancelled": id })))
}

/// Feed engine broadcast events into the per-job status map.
async fn forward_events(state: AppState) {
    let mut rx = state.engine.subscribe();
    loop {
        let ev = match rx.recv().await {
            Ok(ev) => ev,
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
        };
        let mut jobs = lock_jobs(&state.jobs);
        match ev {
            JobEvent::Queued { .. } => {}
            JobEvent::Started { id } => {
                if let Some(j) = jobs.get_mut(&id) {
                    j.status = "running".into();
                }
            }
            JobEvent::Progress { id, ratio, note } => {
                if let Some(j) = jobs.get_mut(&id) {
                    j.status = "running".into();
                    j.progress = ratio;
                    j.note = note;
                }
            }
            JobEvent::Done { id, output } => {
                if let Some(j) = jobs.get_mut(&id) {
                    j.status = "done".into();
                    j.progress = 1.0;
                    j.output = Some(output.display().to_string());
                }
            }
            JobEvent::Failed { id, error, .. } => {
                if let Some(j) = jobs.get_mut(&id) {
                    j.status = "failed".into();
                    j.error = Some(error);
                }
            }
            JobEvent::Cancelled { id } => {
                if let Some(j) = jobs.get_mut(&id) {
                    j.status = "cancelled".into();
                }
            }
        }
        prune_finished_jobs(&mut jobs, MAX_RETAINED_JOBS);
    }
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/formats", get(formats))
        .route("/engines", get(engines))
        .route("/convert", post(convert))
        .route("/jobs", get(list_jobs))
        .route("/jobs/{id}", get(get_job))
        .route("/jobs/{id}/cancel", post(cancel_job))
        .with_state(state)
        .layer(middleware::from_fn(guard_local_request))
}

pub async fn run(port: u16) -> Result<(), Box<dyn std::error::Error>> {
    let engine = JobEngine::new();
    let state = AppState {
        engine: engine.clone(),
        jobs: Arc::new(Mutex::new(HashMap::new())),
    };
    let fwd = state.clone();
    tokio::spawn(async move { forward_events(fwd).await });
    let app = build_router(state);
    let addr = format!("127.0.0.1:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("morpho serve listening on http://{addr} (local only)");
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_host_validation() {
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("127.0.0.1:8765"));
        assert!(is_loopback_host("localhost:8765"));
        assert!(is_loopback_host("[::1]:8765"));
        assert!(!is_loopback_host(""));
        assert!(!is_loopback_host("evil.example:8765"));
        assert!(!is_loopback_host("127.0.0.1.evil.example"));
    }

    #[test]
    fn loopback_origin_validation() {
        assert!(is_loopback_origin("http://127.0.0.1:8765"));
        assert!(is_loopback_origin("http://localhost:5173"));
        assert!(!is_loopback_origin("https://evil.example"));
        assert!(!is_loopback_origin("http://127.0.0.1@evil.example"));
        assert!(!is_loopback_origin("null"));
    }

    #[test]
    fn prune_finished_jobs_evicts_oldest_terminal_entries() {
        let mut jobs = HashMap::new();
        for id in 1..=5 {
            jobs.insert(
                id,
                JobView {
                    id,
                    source: format!("f{id}"),
                    target: "png".into(),
                    status: if id == 2 { "running".into() } else { "done".into() },
                    progress: 1.0,
                    note: String::new(),
                    output: None,
                    error: None,
                },
            );
        }
        prune_finished_jobs(&mut jobs, 3);
        assert_eq!(jobs.len(), 3);
        assert!(jobs.contains_key(&2), "active job must not be evicted");
        assert!(!jobs.contains_key(&1), "oldest finished job evicted first");
        assert!(!jobs.contains_key(&3), "second oldest finished job evicted");
    }

    #[tokio::test]
    async fn cancel_job_returns_404_and_409_status_codes() {
        let state = AppState {
            engine: JobEngine::new(),
            jobs: Arc::new(Mutex::new(HashMap::new())),
        };
        let err = cancel_job(State(state.clone()), Path(999)).await.unwrap_err();
        assert_eq!(err.0, StatusCode::NOT_FOUND);

        lock_jobs(&state.jobs).insert(
            1,
            JobView {
                id: 1,
                source: "a.png".into(),
                target: "webp".into(),
                status: "done".into(),
                progress: 1.0,
                note: String::new(),
                output: Some("a.webp".into()),
                error: None,
            },
        );
        let err = cancel_job(State(state), Path(1)).await.unwrap_err();
        assert_eq!(err.0, StatusCode::CONFLICT);
    }
}
