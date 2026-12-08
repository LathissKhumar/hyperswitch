use actix_web::{web, HttpRequest, HttpResponse};
use api_models::observability::alert_action::{
    AlertActionCreateRequest, AlertActionDeactivateRequest, AlertActionReorderRequest,
    AlertActionUpdateRequest,
};

use crate::{auth, core, services, state::AppState};

const X_ACTOR: &str = "X-Actor";

fn actor(request: &HttpRequest) -> Option<String> {
    request
        .headers()
        .get(X_ACTOR)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

pub async fn alert_action_create(
    state: web::Data<AppState>,
    request: HttpRequest,
    payload: web::Json<AlertActionCreateRequest>,
) -> HttpResponse {
    let actor = actor(&request);
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        payload.into_inner(),
        |state, payload| core::alert_action::create_alert_action(state, actor, payload),
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_list(state: web::Data<AppState>, request: HttpRequest) -> HttpResponse {
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        (),
        |state, _| core::alert_action::list_alert_actions(state),
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_retrieve(
    state: web::Data<AppState>,
    request: HttpRequest,
    action_id: web::Path<String>,
) -> HttpResponse {
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        action_id.into_inner(),
        |state, action_id| core::alert_action::retrieve_alert_action(state, action_id),
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_update(
    state: web::Data<AppState>,
    request: HttpRequest,
    action_id: web::Path<String>,
    payload: web::Json<AlertActionUpdateRequest>,
) -> HttpResponse {
    let actor = actor(&request);
    let action_id = action_id.into_inner();
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        payload.into_inner(),
        |state, payload| core::alert_action::update_alert_action(state, actor, action_id, payload),
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_deactivate(
    state: web::Data<AppState>,
    request: HttpRequest,
    action_id: web::Path<String>,
    payload: web::Json<AlertActionDeactivateRequest>,
) -> HttpResponse {
    let actor = actor(&request);
    let action_id = action_id.into_inner();
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        payload.into_inner(),
        |state, payload| {
            core::alert_action::deactivate_alert_action(state, actor, action_id, payload)
        },
        &auth::InternalApiKeyAuth,
    )
    .await
}

pub async fn alert_action_reorder(
    state: web::Data<AppState>,
    request: HttpRequest,
    payload: web::Json<AlertActionReorderRequest>,
) -> HttpResponse {
    services::server_wrap(
        state.get_ref().clone(),
        &request,
        payload.into_inner(),
        |state, payload| core::alert_action::reorder_alert_actions(state, payload),
        &auth::InternalApiKeyAuth,
    )
    .await
}
