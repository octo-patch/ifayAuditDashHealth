mod hashing;
mod models;
mod platform_state;
mod storage;

use axum::extract::{Path, Query, State};
use axum::http::header::{CONTENT_TYPE, ETAG};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use tower_http::cors::{Any, CorsLayer};
use ifay_kernel::kernel::core::RuntimeProfile;
use models::{
    AccessPolicyEvaluateRequest, AccessPolicyEvaluateResponse,
    ArtifactQuery, AuditChainQuery, AuditChainResponse, AuditResponse, DashboardSummaryQuery, DashboardSummaryResponse,
    CreateHiddenPanelRequest, CreateHiddenPanelResponse,
    DeleteHiddenPanelResponse,
    ConnectorProfilesQuery, ConnectorProfilesResponse,
    ConnectorTemplatesQuery, ConnectorTemplatesResponse,
    ComputeGovernanceRetentionRequest, ComputeGovernanceRetentionResponse,
    ComputeMetricSnapshotRequest, ComputeMetricSnapshotResponse, DecisionArtifactsResponse,
    ComputePhase4OperationalRequest, ComputePhase4OperationalResponse,
    DecisionDetailResponse, ErrorResponse,
    IngestDecisionRequest, IngestDecisionResponse,
    InterventionIngestRequest, InterventionIngestResponse,
    ListDecisionsQuery, ListDecisionsResponse, ListModelsQuery, ListModelsResponse,
    MetricSnapshotsQuery, MetricSnapshotsResponse, ModelVersionsResponse, OutcomeIngestRequest,
    OutcomeIngestResponse, RegisterModelRequest, RegisterModelResponse, ReplayResponse,
    ReinferenceReplayResponse,
    ComputePhase3AnalyticsRequest, ComputePhase3AnalyticsResponse, Phase3AnalyticsQuery,
    Phase3AnalyticsResponse,
    ComputePhase6StressRequest, ComputePhase6StressResponse,
    GovernanceRetentionQuery, GovernanceRetentionResponse,
    ListHiddenPanelsQuery, ListHiddenPanelsResponse,
    Phase4OperationalQuery, Phase4OperationalResponse,
    Phase6StressQuery, Phase6StressResponse,
    ReproducibilityQuery, ReproducibilityResponse,
    RunReasoningPipelineRequest, ReasoningPipelineRunResponse, AlgebraicLawResponse,
    ScoreRequest, ScoreResponse, TenantQuery, UpdateRolloutRequest, UpdateRolloutResponse,
    UpdateHiddenPanelRequest, UpdateHiddenPanelResponse,
    UpdateViewModeRequest, ViewMode, ViewModeConfigResponse, ViewModeEventsQuery,
    ValidateConnectorRequest, ValidateConnectorResponse, TestConnectorResponse,
    ViewModeEventsResponse,
};
use platform_state::PlatformState;
use serde_json::Value;
use std::collections::HashMap;
use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    platform: Arc<PlatformState>,
    hypercoder_base: String,
    http_client: reqwest::Client,
}

#[tokio::main]
async fn main() {
    // Use IFAY_PLATFORM_CWD if set (desktop app), otherwise fall back to compile-time manifest dir
    let target_dir = env::var("IFAY_PLATFORM_CWD")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string());
    if let Err(error) = env::set_current_dir(&target_dir) {
        eprintln!("warning: could not set cwd to {target_dir}: {error}");
    }

    let host = env::var("IFAY_PLATFORM_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = env::var("IFAY_PLATFORM_PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(8090);
    let profile = env::var("IFAY_PLATFORM_PROFILE")
        .ok()
        .and_then(|p| RuntimeProfile::parse(&p))
        .unwrap_or(RuntimeProfile::Dev);
    let data_dir = env::var("IFAY_PLATFORM_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("runtime_data/platform"));
    let enable_kernel_execution = env::var("IFAY_PLATFORM_EXECUTE_KERNEL")
        .map(|value| {
            let normalized = value.trim().to_ascii_lowercase();
            !(normalized == "0" || normalized == "false" || normalized == "no")
        })
        .unwrap_or(true);
    let view_mode = env::var("IFAY_VIEW_MODE")
        .map(|value| match value.trim().to_ascii_lowercase().as_str() {
            "safe" => ViewMode::Safe,
            _ => ViewMode::Dev,
        })
        .unwrap_or(ViewMode::Dev);

    let platform = PlatformState::new(data_dir.clone(), profile, enable_kernel_execution, view_mode.clone())
        .unwrap_or_else(|e| panic!("failed to initialize platform state at {}: {e}", data_dir.display()));

    let app_state = AppState {
        platform: Arc::new(platform),
        hypercoder_base: env::var("HYPERCODER_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:8181".to_string()),
        http_client: reqwest::Client::new(),
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/config/view-mode", get(get_view_mode).patch(update_view_mode))
        .route("/config/view-mode/events", get(list_view_mode_events))
        .route("/dashboard/summary", get(dashboard_summary))
        .route("/models/register", post(register_model))
        .route("/connectors/templates", get(list_connector_templates))
        .route("/connectors/validate", post(validate_connector))
        .route("/connectors/test", post(test_connector))
        .route("/connectors/profiles", get(list_connector_profiles))
        .route("/models", get(list_models))
        .route("/models/{model_id}/versions", get(model_versions))
        .route("/models/{model_id}/rollout", patch(update_model_rollout))
        .route("/hidden-panels", get(list_hidden_panels).post(create_hidden_panel))
        .route("/hidden-panels/{panel_id}", patch(update_hidden_panel).delete(delete_hidden_panel))
        .route("/score", post(score))
        .route("/decisions/ingest", post(ingest_decision))
        .route("/outcomes/ingest", post(ingest_outcome))
        .route("/interventions/ingest", post(ingest_intervention))
        .route("/metrics/snapshots/compute", post(compute_metric_snapshot))
        .route("/metrics/snapshots", get(list_metric_snapshots))
        .route("/analytics/phase3/compute", post(compute_phase3_analytics))
        .route("/analytics/phase3", get(list_phase3_analytics))
        .route("/analytics/phase4/compute", post(compute_phase4_operational))
        .route("/analytics/phase4", get(list_phase4_operational))
        .route("/governance/access/evaluate", post(evaluate_access_policy))
        .route("/governance/retention/compute", post(compute_governance_retention))
        .route("/governance/retention", get(list_governance_retention))
        .route("/governance/reproducibility", get(get_reproducibility_manifest))
        .route("/analytics/phase6/stress/compute", post(compute_phase6_stress))
        .route("/analytics/phase6/stress", get(list_phase6_stress))
        .route("/decisions", get(list_decisions))
        .route("/decisions/{decision_id}", get(decision_detail))
        .route("/decisions/{decision_id}/artifacts", get(list_decision_artifacts))
        .route(
            "/decisions/{decision_id}/artifacts/{artifact_id}",
            get(get_decision_artifact),
        )
        .route("/replay/{decision_id}", get(replay))
        .route("/replay/{decision_id}/reasoning", get(replay_reasoning))
        .route("/reasoning/pipelines/run", post(run_reasoning_pipeline))
        .route("/replay/{decision_id}/reinference", post(reinference))
        .route("/health/algebraic", get(health_algebraic))
        .route("/algebraic-laws/{opcode}", get(get_algebraic_law))
        .route("/audit/{decision_id}", get(audit))
        .route("/audit/chain", get(audit_chain))
        .route("/files/serve", get(serve_local_file))
        .route("/hypercoder/{*path}", get(proxy_hypercoder_get).post(proxy_hypercoder_post))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(app_state);

    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .unwrap_or_else(|e| panic!("invalid bind address {host}:{port}: {e}"));

    println!("ifay platform server listening on http://{addr}");
    println!("profile={profile:?} data_dir={}", data_dir.display());
    println!("auth_mode=none (API keys removed)");
    println!("kernel_execution={}", if enable_kernel_execution { "enabled" } else { "disabled" });
    println!("view_mode={view_mode:?}");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));

    axum::serve(listener, app)
        .await
        .unwrap_or_else(|e| panic!("server error: {e}"));
}

async fn health(State(state): State<AppState>) -> Json<serde_json::Value> {
    let config = state.platform.get_view_mode_config();
    Json(serde_json::json!({
        "status": "ok",
        "service": "ifay_platform",
        "auth": "none",
        "scoring_mode": "synchronous",
        "view_mode": config.view_mode,
        "view_mode_updated_at_ms": config.updated_at_ms
    }))
}

async fn get_view_mode(State(state): State<AppState>) -> Response {
    ok_json::<ViewModeConfigResponse>(state.platform.get_view_mode_config()).into_response()
}

async fn update_view_mode(
    State(state): State<AppState>,
    Json(request): Json<UpdateViewModeRequest>,
) -> Response {
    match state.platform.update_view_mode(request) {
        Ok(response) => ok_json::<ViewModeConfigResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_view_mode_events(
    State(state): State<AppState>,
    Query(query): Query<ViewModeEventsQuery>,
) -> Response {
    match state.platform.list_view_mode_events(query.limit) {
        Ok(response) => ok_json::<ViewModeEventsResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn register_model(
    State(state): State<AppState>,
    Json(request): Json<RegisterModelRequest>,
) -> Response {
    match state.platform.register_model(request) {
        Ok(response) => ok_json::<RegisterModelResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_connector_templates(
    State(state): State<AppState>,
    Query(query): Query<ConnectorTemplatesQuery>,
) -> Response {
    ok_json::<ConnectorTemplatesResponse>(state.platform.list_connector_templates(&query)).into_response()
}

async fn validate_connector(
    State(state): State<AppState>,
    Json(request): Json<ValidateConnectorRequest>,
) -> Response {
    match state.platform.validate_connector(request) {
        Ok(response) => ok_json::<ValidateConnectorResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn test_connector(
    State(state): State<AppState>,
    Json(request): Json<ValidateConnectorRequest>,
) -> Response {
    match state.platform.test_connector(request) {
        Ok(response) => ok_json::<TestConnectorResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_connector_profiles(
    State(state): State<AppState>,
    Query(query): Query<ConnectorProfilesQuery>,
) -> Response {
    match state.platform.list_connector_profiles(&query) {
        Ok(response) => ok_json::<ConnectorProfilesResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn dashboard_summary(
    State(state): State<AppState>,
    Query(query): Query<DashboardSummaryQuery>,
) -> Response {
    match state.platform.dashboard_summary(&query.tenant_id) {
        Ok(response) => ok_json::<DashboardSummaryResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_models(
    State(state): State<AppState>,
    Query(query): Query<ListModelsQuery>,
) -> Response {
    match state.platform.list_models(&query) {
        Ok(response) => ok_json::<ListModelsResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn model_versions(
    State(state): State<AppState>,
    Path(model_id): Path<String>,
    Query(query): Query<TenantQuery>,
) -> Response {
    match state.platform.model_versions(&query.tenant_id, &model_id) {
        Ok(response) => ok_json::<ModelVersionsResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn update_model_rollout(
    State(state): State<AppState>,
    Path(model_id): Path<String>,
    Json(request): Json<UpdateRolloutRequest>,
) -> Response {
    match state.platform.update_model_rollout(&model_id, request) {
        Ok(response) => ok_json::<UpdateRolloutResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_hidden_panels(
    State(state): State<AppState>,
    Query(query): Query<ListHiddenPanelsQuery>,
) -> Response {
    match state.platform.list_hidden_panels(&query) {
        Ok(response) => ok_json::<ListHiddenPanelsResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn create_hidden_panel(
    State(state): State<AppState>,
    Json(request): Json<CreateHiddenPanelRequest>,
) -> Response {
    match state.platform.create_hidden_panel(request) {
        Ok(response) => ok_json::<CreateHiddenPanelResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn update_hidden_panel(
    State(state): State<AppState>,
    Path(panel_id): Path<String>,
    Json(request): Json<UpdateHiddenPanelRequest>,
) -> Response {
    match state.platform.update_hidden_panel(&panel_id, request) {
        Ok(response) => ok_json::<UpdateHiddenPanelResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn delete_hidden_panel(
    State(state): State<AppState>,
    Path(panel_id): Path<String>,
    Query(query): Query<TenantQuery>,
) -> Response {
    match state.platform.delete_hidden_panel(&query.tenant_id, &panel_id) {
        Ok(response) => ok_json::<DeleteHiddenPanelResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn score(State(state): State<AppState>, Json(request): Json<ScoreRequest>) -> Response {
    match state.platform.score(request) {
        Ok(response) => ok_json::<ScoreResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn ingest_decision(
    State(state): State<AppState>,
    Json(request): Json<IngestDecisionRequest>,
) -> Response {
    match state.platform.ingest_decision(request) {
        Ok(response) => ok_json::<IngestDecisionResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn ingest_outcome(
    State(state): State<AppState>,
    Json(request): Json<OutcomeIngestRequest>,
) -> Response {
    match state.platform.ingest_outcome(request) {
        Ok(response) => ok_json::<OutcomeIngestResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn ingest_intervention(
    State(state): State<AppState>,
    Json(request): Json<InterventionIngestRequest>,
) -> Response {
    match state.platform.ingest_intervention(request) {
        Ok(response) => ok_json::<InterventionIngestResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn compute_metric_snapshot(
    State(state): State<AppState>,
    Json(request): Json<ComputeMetricSnapshotRequest>,
) -> Response {
    match state.platform.compute_metric_snapshot(request) {
        Ok(response) => ok_json::<ComputeMetricSnapshotResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_metric_snapshots(
    State(state): State<AppState>,
    Query(query): Query<MetricSnapshotsQuery>,
) -> Response {
    match state.platform.list_metric_snapshots(&query) {
        Ok(response) => ok_json::<MetricSnapshotsResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn compute_phase3_analytics(
    State(state): State<AppState>,
    Json(request): Json<ComputePhase3AnalyticsRequest>,
) -> Response {
    match state.platform.compute_phase3_analytics(request) {
        Ok(response) => ok_json::<ComputePhase3AnalyticsResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_phase3_analytics(
    State(state): State<AppState>,
    Query(query): Query<Phase3AnalyticsQuery>,
) -> Response {
    match state.platform.list_phase3_analytics(&query) {
        Ok(response) => ok_json::<Phase3AnalyticsResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn compute_phase4_operational(
    State(state): State<AppState>,
    Json(request): Json<ComputePhase4OperationalRequest>,
) -> Response {
    match state.platform.compute_phase4_operational(request) {
        Ok(response) => ok_json::<ComputePhase4OperationalResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_phase4_operational(
    State(state): State<AppState>,
    Query(query): Query<Phase4OperationalQuery>,
) -> Response {
    match state.platform.list_phase4_operational(&query) {
        Ok(response) => ok_json::<Phase4OperationalResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn evaluate_access_policy(
    State(state): State<AppState>,
    Json(request): Json<AccessPolicyEvaluateRequest>,
) -> Response {
    match state.platform.evaluate_access_policy(request) {
        Ok(response) => ok_json::<AccessPolicyEvaluateResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn compute_governance_retention(
    State(state): State<AppState>,
    Json(request): Json<ComputeGovernanceRetentionRequest>,
) -> Response {
    match state.platform.compute_governance_retention(request) {
        Ok(response) => ok_json::<ComputeGovernanceRetentionResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_governance_retention(
    State(state): State<AppState>,
    Query(query): Query<GovernanceRetentionQuery>,
) -> Response {
    match state.platform.list_governance_retention(&query) {
        Ok(response) => ok_json::<GovernanceRetentionResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn get_reproducibility_manifest(
    State(state): State<AppState>,
    Query(query): Query<ReproducibilityQuery>,
) -> Response {
    match state.platform.reproducibility_manifest(&query) {
        Ok(response) => ok_json::<ReproducibilityResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn compute_phase6_stress(
    State(state): State<AppState>,
    Json(request): Json<ComputePhase6StressRequest>,
) -> Response {
    match state.platform.compute_phase6_stress(request) {
        Ok(response) => ok_json::<ComputePhase6StressResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_phase6_stress(
    State(state): State<AppState>,
    Query(query): Query<Phase6StressQuery>,
) -> Response {
    match state.platform.list_phase6_stress(&query) {
        Ok(response) => ok_json::<Phase6StressResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_decisions(
    State(state): State<AppState>,
    Query(query): Query<ListDecisionsQuery>,
) -> Response {
    match state.platform.list_decisions(&query) {
        Ok(response) => ok_json::<ListDecisionsResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn decision_detail(
    State(state): State<AppState>,
    Path(decision_id): Path<String>,
    Query(query): Query<TenantQuery>,
) -> Response {
    match state.platform.decision_detail(&query.tenant_id, &decision_id) {
        Ok(response) => ok_json::<DecisionDetailResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn list_decision_artifacts(
    State(state): State<AppState>,
    Path(decision_id): Path<String>,
    Query(query): Query<TenantQuery>,
) -> Response {
    match state
        .platform
        .list_decision_artifacts(&query.tenant_id, &decision_id)
    {
        Ok(response) => ok_json::<DecisionArtifactsResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn get_decision_artifact(
    State(state): State<AppState>,
    Path((decision_id, artifact_id)): Path<(String, String)>,
    Query(query): Query<ArtifactQuery>,
) -> Response {
    match state.platform.read_decision_artifact(
        &query.tenant_id,
        &decision_id,
        &artifact_id,
        query.actor.as_deref(),
        query.reason.as_deref(),
    ) {
        Ok((reference, bytes)) => {
            let content_type = reference
                .mime_type
                .unwrap_or_else(|| "application/octet-stream".to_string());
            (
                StatusCode::OK,
                [(CONTENT_TYPE, content_type), (ETAG, reference.sha256)],
                bytes,
            )
                .into_response()
        }
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn replay(
    State(state): State<AppState>,
    Path(decision_id): Path<String>,
    Query(query): Query<TenantQuery>,
) -> Response {
    match state.platform.replay(&query.tenant_id, &decision_id) {
        Ok(response) => ok_json::<ReplayResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn replay_reasoning(
    State(state): State<AppState>,
    Path(decision_id): Path<String>,
    Query(query): Query<TenantQuery>,
) -> Response {
    match state.platform.replay_reasoning(&query.tenant_id, &decision_id) {
        Ok(response) => ok_json(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn run_reasoning_pipeline(
    State(state): State<AppState>,
    Json(request): Json<RunReasoningPipelineRequest>,
) -> Response {
    match state.platform.run_reasoning_pipeline(request) {
        Ok(response) => ok_json::<ReasoningPipelineRunResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn health_algebraic(State(state): State<AppState>) -> Response {
    ok_json(state.platform.algebraic_health()).into_response()
}

async fn get_algebraic_law(
    State(state): State<AppState>,
    Path(opcode): Path<u16>,
) -> Response {
    match state.platform.algebraic_law(opcode) {
        Ok(response) => ok_json::<AlgebraicLawResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::NOT_FOUND, error).into_response(),
    }
}

async fn reinference(
    State(state): State<AppState>,
    Path(decision_id): Path<String>,
    Query(query): Query<TenantQuery>,
) -> Response {
    match state.platform.reinference(&query.tenant_id, &decision_id) {
        Ok(response) => ok_json::<ReinferenceReplayResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn audit(
    State(state): State<AppState>,
    Path(decision_id): Path<String>,
    Query(query): Query<TenantQuery>,
) -> Response {
    match state.platform.audit(&query.tenant_id, &decision_id) {
        Ok(response) => ok_json::<AuditResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn audit_chain(
    State(state): State<AppState>,
    Query(query): Query<AuditChainQuery>,
) -> Response {
    match state.platform.list_audit_chain(&query.tenant_id, query.limit) {
        Ok(response) => ok_json::<AuditChainResponse>(response).into_response(),
        Err(error) => err_json(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

fn ok_json<T: serde::Serialize>(payload: T) -> (StatusCode, Json<T>) {
    (StatusCode::OK, Json(payload))
}

fn err_json(status: StatusCode, error: String) -> (StatusCode, Json<ErrorResponse>) {
    (status, Json(ErrorResponse { error }))
}

#[derive(Debug, serde::Deserialize)]
struct ServeFileQuery {
    path: String,
}

async fn serve_local_file(Query(query): Query<ServeFileQuery>) -> Response {
    use std::path::Path;
    use std::fs;
    use axum::http::header::CONTENT_TYPE;

    let file_path = Path::new(&query.path);

    if !file_path.exists() {
        return err_json(StatusCode::NOT_FOUND, format!("File not found: {}", query.path)).into_response();
    }

    if !file_path.is_file() {
        return err_json(StatusCode::BAD_REQUEST, "Path is not a file".to_string()).into_response();
    }

    let bytes = match fs::read(file_path) {
        Ok(b) => b,
        Err(e) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to read file: {e}")).into_response(),
    };

    let mime_type = match file_path.extension().and_then(|ext| ext.to_str()) {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("json") => "application/json",
        Some("txt") => "text/plain",
        _ => "application/octet-stream",
    };

    (StatusCode::OK, [(CONTENT_TYPE, mime_type)], bytes).into_response()
}

async fn proxy_hypercoder_get(
    State(state): State<AppState>,
    Path(path): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let base = format!("{}/{}", state.hypercoder_base.trim_end_matches('/'), path.trim_start_matches('/'));
    let mut url = match reqwest::Url::parse(&base) {
        Ok(u) => u,
        Err(error) => {
            return err_json(StatusCode::BAD_REQUEST, format!("invalid proxy URL: {error}")).into_response();
        }
    };
    {
        let mut pairs = url.query_pairs_mut();
        for (k, v) in query {
            pairs.append_pair(&k, &v);
        }
    }

    match state.http_client.get(url).send().await {
        Ok(resp) => {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            (StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY), text).into_response()
        }
        Err(error) => err_json(StatusCode::BAD_GATEWAY, format!("hypercoder proxy GET failed: {error}")).into_response(),
    }
}

async fn proxy_hypercoder_post(
    State(state): State<AppState>,
    Path(path): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let url = format!("{}/{}", state.hypercoder_base.trim_end_matches('/'), path.trim_start_matches('/'));

    match state.http_client.post(&url).json(&body).send().await {
        Ok(resp) => {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            (StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY), text).into_response()
        }
        Err(error) => err_json(StatusCode::BAD_GATEWAY, format!("hypercoder proxy POST failed: {error}")).into_response(),
    }
}
