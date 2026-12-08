use std::collections::BTreeSet;

use api_models::observability::alert_action as api;
use common_utils::{date_time, fp_utils::when, generate_time_ordered_id};
use diesel_models::errors::DatabaseError;
use error_stack::{report, Report, ResultExt};

use crate::{
    domain_models::alert_action::{AlertAction, AlertActionConfig, AlertActionStatus},
    errors::{ObservabilityApiResult, ObservabilityError},
    state::AppState,
};

pub async fn create_alert_action(
    state: AppState,
    actor: Option<String>,
    request: api::AlertActionCreateRequest,
) -> ObservabilityApiResult<api::AlertActionResponse> {
    let actor = actor.ok_or(report!(ObservabilityError::MissingRequiredField {
        field_name: "X-Actor"
    }))?;
    validate_destination(&state, &request.config)?;
    let priority = match request.priority {
        Some(priority) => priority,
        None => list_rule_actions(&state, &request.rule_id)
            .await?
            .last()
            .map_or(1, |action| action.priority.saturating_add(1)),
    };
    let action = state
        .store
        .insert_alert_action(AlertAction {
            id: generate_time_ordered_id("act"),
            version: 1,
            rule_id: request.rule_id,
            config: request.config,
            status: AlertActionStatus::Active,
            priority,
            created_by: actor,
            created_at: date_time::now(),
        })
        .await
        .map_err(version_conflict_or_internal)?;
    Ok(action.into())
}

pub async fn list_alert_actions(
    state: AppState,
) -> ObservabilityApiResult<api::AlertActionListResponse> {
    let actions = state
        .store
        .list_alert_actions()
        .await
        .change_context(ObservabilityError::InternalServerError)
        .attach_printable("Failed to list alert actions")?;
    Ok(api::AlertActionListResponse {
        items: actions.into_iter().map(Into::into).collect(),
    })
}

pub async fn retrieve_alert_action(
    state: AppState,
    action_id: String,
) -> ObservabilityApiResult<api::AlertActionResponse> {
    Ok(find_alert_action_by_id(&state, action_id).await?.into())
}

pub async fn update_alert_action(
    state: AppState,
    actor: Option<String>,
    action_id: String,
    request: api::AlertActionUpdateRequest,
) -> ObservabilityApiResult<api::AlertActionResponse> {
    let actor = actor.ok_or(report!(ObservabilityError::MissingRequiredField {
        field_name: "X-Actor"
    }))?;
    let current = find_alert_action_by_id(&state, action_id).await?;
    validate_destination(&state, &request.config)?;
    let same_kind = match (&current.config, &request.config) {
        (AlertActionConfig::Notification(current), AlertActionConfig::Notification(config)) => {
            current.destination == config.destination
        }
        (AlertActionConfig::Silence(_), AlertActionConfig::Silence(_))
        | (AlertActionConfig::Grouping(_), AlertActionConfig::Grouping(_)) => true,
        _ => false,
    };
    when(!same_kind, || {
        Err(report!(ObservabilityError::InvalidDataValue {
            field_name: "type"
        }))
    })?;
    let action = state
        .store
        .insert_alert_action(AlertAction {
            version: request.version.saturating_add(1),
            config: request.config,
            created_by: actor,
            created_at: date_time::now(),
            ..current
        })
        .await
        .map_err(version_conflict_or_internal)?;
    Ok(action.into())
}

pub async fn deactivate_alert_action(
    state: AppState,
    actor: Option<String>,
    action_id: String,
    request: api::AlertActionDeactivateRequest,
) -> ObservabilityApiResult<api::AlertActionResponse> {
    let actor = actor.ok_or(report!(ObservabilityError::MissingRequiredField {
        field_name: "X-Actor"
    }))?;
    let current = find_alert_action_by_id(&state, action_id).await?;
    let action = state
        .store
        .insert_alert_action(AlertAction {
            version: request.version.saturating_add(1),
            status: AlertActionStatus::Inactive,
            created_by: actor,
            created_at: date_time::now(),
            ..current
        })
        .await
        .map_err(version_conflict_or_internal)?;
    Ok(action.into())
}

pub async fn reorder_alert_actions(
    state: AppState,
    request: api::AlertActionReorderRequest,
) -> ObservabilityApiResult<api::AlertActionListResponse> {
    let active = list_rule_actions(&state, &request.rule_id).await?;
    let requested: BTreeSet<&String> = request.action_ids.iter().collect();
    when(
        requested.len() != request.action_ids.len()
            || requested
                != active
                    .iter()
                    .map(|action| &action.id)
                    .collect::<BTreeSet<_>>(),
        || {
            Err(report!(ObservabilityError::InvalidDataValue {
                field_name: "action_ids"
            }))
        },
    )?;
    state
        .store
        .update_alert_action_priorities(
            (1..)
                .zip(request.action_ids)
                .map(|(priority, id)| (id, priority))
                .collect(),
        )
        .await
        .change_context(ObservabilityError::InternalServerError)
        .attach_printable("Failed to update alert action priorities")?;
    Ok(api::AlertActionListResponse {
        items: list_rule_actions(&state, &request.rule_id)
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    })
}

async fn find_alert_action_by_id(
    state: &AppState,
    id: String,
) -> ObservabilityApiResult<AlertAction> {
    state
        .store
        .find_alert_action_by_id(id)
        .await
        .map_err(|error| {
            let not_found = matches!(error.current_context(), DatabaseError::NotFound);
            error.change_context(if not_found {
                ObservabilityError::AlertActionNotFound
            } else {
                ObservabilityError::InternalServerError
            })
        })
}

async fn list_rule_actions(
    state: &AppState,
    rule_id: &str,
) -> ObservabilityApiResult<Vec<AlertAction>> {
    let mut actions: Vec<AlertAction> = state
        .store
        .list_alert_actions()
        .await
        .change_context(ObservabilityError::InternalServerError)
        .attach_printable("Failed to list alert actions")?
        .into_iter()
        .filter(|action| action.rule_id == rule_id && action.status == AlertActionStatus::Active)
        .collect();
    actions.sort_by_key(|action| action.priority);
    Ok(actions)
}

fn version_conflict_or_internal(error: Report<DatabaseError>) -> Report<ObservabilityError> {
    let conflict = matches!(error.current_context(), DatabaseError::UniqueViolation);
    error.change_context(if conflict {
        ObservabilityError::AlertActionVersionConflict
    } else {
        ObservabilityError::InternalServerError
    })
}

fn validate_destination(
    state: &AppState,
    config: &AlertActionConfig,
) -> ObservabilityApiResult<()> {
    when(
        matches!(config, AlertActionConfig::Notification(notification)
            if !state.conf.chat.get_inner().destinations.contains_key(&notification.destination)),
        || {
            Err(report!(ObservabilityError::InvalidDataValue {
                field_name: "destination"
            }))
        },
    )
}
