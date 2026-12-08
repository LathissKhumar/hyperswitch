use std::collections::BTreeSet;

use api_models::observability::alert_action as api;
use common_utils::{date_time, fp_utils::when, generate_time_ordered_id};
use diesel_models::errors::DatabaseError;
use error_stack::{report, Report, ResultExt};
use futures::future::try_join_all;
use time::Duration;

use crate::{
    domain_models::alert_action::{AlertAction, AlertActionConfig, AlertActionStatus, Matcher},
    errors::{ObservabilityApiResult, ObservabilityError},
    state::AppState,
};

const MAX_ACTOR_CHARS: usize = 64;
const MAX_SILENCE_DESCRIPTION_CHARS: usize = 500;
const MAX_SILENCE_DAYS: i64 = 7;

pub async fn create_alert_action(
    state: AppState,
    (rule_id, actor, request): (String, Option<String>, api::AlertActionCreateRequest),
) -> ObservabilityApiResult<api::AlertActionResponse> {
    let actor = validate_actor(actor)?;
    validate_rule_id(&state, &rule_id)?;
    let config = request.config;
    validate_config(&state, &config)?;
    let priority = match request.priority {
        Some(priority) => {
            when(priority < 1, || {
                Err(report!(ObservabilityError::InvalidDataValue {
                    field_name: "priority"
                }))
            })?;
            priority
        }
        None => list_active_alert_actions_by_rule_id(&state, rule_id.clone())
            .await?
            .last()
            .map_or(1, |action| action.priority.saturating_add(1)),
    };
    let action = state
        .store
        .insert_alert_action(AlertAction {
            id: generate_time_ordered_id("act"),
            version: 1,
            rule_id,
            config,
            status: AlertActionStatus::Active,
            priority,
            created_by: actor,
            created_at: date_time::now(),
        })
        .await
        .map_err(version_conflict_or_internal)?;
    Ok(build_alert_action_response(action))
}

pub async fn list_alert_actions(
    state: AppState,
    _: (),
) -> ObservabilityApiResult<api::AlertActionListResponse> {
    let actions = state
        .store
        .list_alert_actions()
        .await
        .change_context(ObservabilityError::InternalServerError)
        .attach_printable("Failed to list alert actions")?;
    Ok(build_alert_action_list_response(actions))
}

pub async fn retrieve_alert_action(
    state: AppState,
    id: String,
) -> ObservabilityApiResult<api::AlertActionResponse> {
    Ok(build_alert_action_response(
        find_alert_action_by_id(&state, id).await?,
    ))
}

pub async fn update_alert_action(
    state: AppState,
    (id, actor, request): (String, Option<String>, api::AlertActionUpdateRequest),
) -> ObservabilityApiResult<api::AlertActionResponse> {
    let actor = validate_actor(actor)?;
    let current = find_current_alert_action(&state, id, request.version).await?;
    let config = request.config;
    validate_config(&state, &config)?;
    validate_same_kind(&current.config, &config)?;
    let action = state
        .store
        .insert_alert_action(AlertAction {
            version: current.version.saturating_add(1),
            config,
            created_by: actor,
            created_at: date_time::now(),
            ..current
        })
        .await
        .map_err(version_conflict_or_internal)?;
    Ok(build_alert_action_response(action))
}

pub async fn deactivate_alert_action(
    state: AppState,
    (id, actor, request): (String, Option<String>, api::AlertActionDeactivateRequest),
) -> ObservabilityApiResult<api::AlertActionResponse> {
    let actor = validate_actor(actor)?;
    let current = find_current_alert_action(&state, id, request.version).await?;
    let action = state
        .store
        .insert_alert_action(AlertAction {
            version: current.version.saturating_add(1),
            status: AlertActionStatus::Inactive,
            created_by: actor,
            created_at: date_time::now(),
            ..current
        })
        .await
        .map_err(version_conflict_or_internal)?;
    Ok(build_alert_action_response(action))
}

pub async fn update_alert_action_order(
    state: AppState,
    (rule_id, actor, request): (String, Option<String>, api::AlertActionOrderRequest),
) -> ObservabilityApiResult<api::AlertActionListResponse> {
    let actor = validate_actor(actor)?;
    validate_rule_id(&state, &rule_id)?;
    let requested: BTreeSet<&String> = request.action_ids.iter().collect();
    let active = list_active_alert_actions_by_rule_id(&state, rule_id.clone()).await?;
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
    let now = date_time::now();
    let moved = (1..)
        .zip(&request.action_ids)
        .filter_map(|(priority, id)| {
            active
                .iter()
                .find(|action| &action.id == id && action.priority != priority)
                .map(|action| AlertAction {
                    version: action.version.saturating_add(1),
                    priority,
                    created_by: actor.clone(),
                    created_at: now,
                    ..action.clone()
                })
        })
        .collect::<Vec<_>>();
    try_join_all(
        moved
            .into_iter()
            .map(|action| state.store.insert_alert_action(action)),
    )
    .await
    .map_err(version_conflict_or_internal)?;
    Ok(build_alert_action_list_response(
        list_active_alert_actions_by_rule_id(&state, rule_id).await?,
    ))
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

async fn find_current_alert_action(
    state: &AppState,
    id: String,
    version: i32,
) -> ObservabilityApiResult<AlertAction> {
    let action = find_alert_action_by_id(state, id).await?;
    when(action.status != AlertActionStatus::Active, || {
        Err(report!(ObservabilityError::AlertActionNotActive))
    })?;
    when(action.version != version, || {
        Err(report!(ObservabilityError::AlertActionVersionConflict))
    })?;
    Ok(action)
}

fn version_conflict_or_internal(error: Report<DatabaseError>) -> Report<ObservabilityError> {
    let conflict = matches!(error.current_context(), DatabaseError::UniqueViolation);
    error.change_context(if conflict {
        ObservabilityError::AlertActionVersionConflict
    } else {
        ObservabilityError::InternalServerError
    })
}

fn validate_same_kind(
    current: &AlertActionConfig,
    config: &AlertActionConfig,
) -> ObservabilityApiResult<()> {
    let same = match (current, config) {
        (AlertActionConfig::Notification(current), AlertActionConfig::Notification(config)) => {
            current.destination == config.destination
        }
        (AlertActionConfig::Silence(_), AlertActionConfig::Silence(_))
        | (AlertActionConfig::Grouping(_), AlertActionConfig::Grouping(_)) => true,
        _ => false,
    };
    when(!same, || {
        Err(report!(ObservabilityError::InvalidDataValue {
            field_name: "config"
        }))
    })
}

async fn list_active_alert_actions_by_rule_id(
    state: &AppState,
    rule_id: String,
) -> ObservabilityApiResult<Vec<AlertAction>> {
    list_alert_actions_of_rule(state, &rule_id, Some(AlertActionStatus::Active)).await
}

async fn list_alert_actions_of_rule(
    state: &AppState,
    rule_id: &str,
    status: Option<AlertActionStatus>,
) -> ObservabilityApiResult<Vec<AlertAction>> {
    let mut actions: Vec<AlertAction> = state
        .store
        .list_alert_actions()
        .await
        .change_context(ObservabilityError::InternalServerError)
        .attach_printable("Failed to list alert actions")?
        .into_iter()
        .filter(|action| {
            action.rule_id == rule_id && status.is_none_or(|status| action.status == status)
        })
        .collect();
    actions.sort_by(|left, right| (left.priority, &left.id).cmp(&(right.priority, &right.id)));
    Ok(actions)
}

fn validate_actor(actor: Option<String>) -> ObservabilityApiResult<String> {
    let actor = actor
        .map(|actor| actor.trim().to_owned())
        .filter(|actor| !actor.is_empty())
        .ok_or(ObservabilityError::MissingRequiredField {
            field_name: "X-Actor",
        })?;
    when(actor.chars().count() > MAX_ACTOR_CHARS, || {
        Err(report!(ObservabilityError::InvalidDataValue {
            field_name: "X-Actor"
        }))
    })?;
    Ok(actor)
}

fn validate_rule_id(state: &AppState, rule_id: &str) -> ObservabilityApiResult<()> {
    when(
        !state
            .conf
            .alert
            .get_inner()
            .rules
            .iter()
            .any(|rule| rule.id == rule_id),
        || {
            Err(report!(ObservabilityError::InvalidDataValue {
                field_name: "rule_id"
            }))
        },
    )
}

fn validate_config(state: &AppState, config: &AlertActionConfig) -> ObservabilityApiResult<()> {
    match config {
        AlertActionConfig::Notification(notification) => {
            when(
                !state
                    .conf
                    .chat
                    .get_inner()
                    .destinations
                    .contains_key(&notification.destination),
                || {
                    Err(report!(ObservabilityError::InvalidDataValue {
                        field_name: "config.destination"
                    }))
                },
            )?;
            when(notification.severities.is_empty(), || {
                Err(report!(ObservabilityError::InvalidDataValue {
                    field_name: "config.severities"
                }))
            })?;
        }
        AlertActionConfig::Silence(silence) => {
            when(silence.matchers.is_empty(), || {
                Err(report!(ObservabilityError::InvalidDataValue {
                    field_name: "config.matchers"
                }))
            })?;
            validate_matchers(&silence.matchers)?;
            let description = silence.description.trim();
            when(
                description.is_empty()
                    || description.chars().count() > MAX_SILENCE_DESCRIPTION_CHARS,
                || {
                    Err(report!(ObservabilityError::InvalidDataValue {
                        field_name: "config.description"
                    }))
                },
            )?;
            when(silence.starts_at >= silence.ends_at, || {
                Err(report!(ObservabilityError::InvalidDataValue {
                    field_name: "config.starts_at"
                }))
            })?;
            when(
                silence.ends_at - silence.starts_at > Duration::days(MAX_SILENCE_DAYS),
                || {
                    Err(report!(ObservabilityError::InvalidDataValue {
                        field_name: "config.ends_at"
                    }))
                },
            )?;
        }
        AlertActionConfig::Grouping(grouping) => {
            validate_matchers(&grouping.matchers)?;
            when(grouping.group_by.is_empty(), || {
                Err(report!(ObservabilityError::InvalidDataValue {
                    field_name: "config.group_by"
                }))
            })?;
        }
    }
    Ok(())
}

fn validate_matchers(matchers: &[Matcher]) -> ObservabilityApiResult<()> {
    when(
        matchers
            .iter()
            .any(|matcher| matcher.value.trim().is_empty()),
        || {
            Err(report!(ObservabilityError::InvalidDataValue {
                field_name: "config.matchers"
            }))
        },
    )
}

fn build_alert_action_list_response(actions: Vec<AlertAction>) -> api::AlertActionListResponse {
    api::AlertActionListResponse {
        items: actions
            .into_iter()
            .map(build_alert_action_response)
            .collect(),
    }
}

fn build_alert_action_response(action: AlertAction) -> api::AlertActionResponse {
    api::AlertActionResponse {
        id: action.id,
        version: action.version,
        rule_id: action.rule_id,
        config: action.config,
        status: match action.status {
            AlertActionStatus::Active => api::AlertActionStatus::Active,
            AlertActionStatus::Inactive => api::AlertActionStatus::Inactive,
        },
        priority: action.priority,
        created_by: action.created_by,
        created_at: action.created_at,
    }
}
