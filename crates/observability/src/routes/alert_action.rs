use actix_web::{web, HttpRequest, HttpResponse};
use api_models::observability::alert_action::{
    AlertActionCreateRequest, AlertActionDeactivateRequest, AlertActionListConstraints,
    AlertActionOrderRequest, AlertActionUpdateRequest,
};

use crate::{auth, core, services, state::AppState};

const X_ACTOR: &str = "X-Actor";

fn actor(request: &HttpRequest) -> Option<String> {
    request
        .headers()
        .get(X_ACTOR)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

pub async fn alert_action_create(
    state: web::Data<AppState>,
    request: HttpRequest,
    rule_id: web::Path<String>,
    payload: web::Json<AlertActionCreateRequest>,
) -> HttpResponse {
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        (rule_id.into_inner(), actor(&request), payload.into_inner()),
        core::alert_action::create_alert_action,
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_list(
    state: web::Data<AppState>,
    request: HttpRequest,
    rule_id: web::Path<String>,
    query: web::Query<AlertActionListConstraints>,
) -> HttpResponse {
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        (rule_id.into_inner(), query.into_inner()),
        core::alert_action::list_alert_actions,
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_retrieve(
    state: web::Data<AppState>,
    request: HttpRequest,
    id: web::Path<String>,
) -> HttpResponse {
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        id.into_inner(),
        core::alert_action::retrieve_alert_action,
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_update(
    state: web::Data<AppState>,
    request: HttpRequest,
    id: web::Path<String>,
    payload: web::Json<AlertActionUpdateRequest>,
) -> HttpResponse {
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        (id.into_inner(), actor(&request), payload.into_inner()),
        core::alert_action::update_alert_action,
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_deactivate(
    state: web::Data<AppState>,
    request: HttpRequest,
    id: web::Path<String>,
    payload: web::Json<AlertActionDeactivateRequest>,
) -> HttpResponse {
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        (id.into_inner(), actor(&request), payload.into_inner()),
        core::alert_action::deactivate_alert_action,
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_order_update(
    state: web::Data<AppState>,
    request: HttpRequest,
    rule_id: web::Path<String>,
    payload: web::Json<AlertActionOrderRequest>,
) -> HttpResponse {
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        (rule_id.into_inner(), actor(&request), payload.into_inner()),
        core::alert_action::update_alert_action_order,
        &auth::InternalApiKeyAuth,
    )
    .await
}
