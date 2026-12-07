use std::collections::BTreeSet;

use api_models::observability::alert_action as api;
use common_utils::{date_time, fp_utils::when, generate_time_ordered_id};
use diesel_models::errors::DatabaseError;
use error_stack::{report, Report, ResultExt};
use time::Duration;

use crate::{
    core::alert_evaluation::{is_label_key_char, MAX_LABEL_KEY_CHARS},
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
    let config = parse_config(&state, request.action_type, request.config)?;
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
    let now = date_time::now();
    let action = state
        .store
        .insert_alert_action(AlertAction {
            id: generate_time_ordered_id("act"),
            rule_id,
            config,
            status: AlertActionStatus::Active,
            priority,
            created_by: actor.clone(),
            last_modified_by: actor,
            created_at: now,
            last_modified_at: now,
        })
        .await
        .change_context(ObservabilityError::InternalServerError)
        .attach_printable("Failed to insert alert action")?;
    build_alert_action_response(action)
}

pub async fn list_alert_actions(
    state: AppState,
    (rule_id, query): (String, api::AlertActionListConstraints),
) -> ObservabilityApiResult<api::AlertActionListResponse> {
    validate_rule_id(&state, &rule_id)?;
    let status = match query.status {
        api::AlertActionStatusFilter::Active => Some(AlertActionStatus::Active),
        api::AlertActionStatusFilter::All => None,
    };
    let actions = state
        .store
        .list_alert_actions_by_rule_id(rule_id, status)
        .await
        .change_context(ObservabilityError::InternalServerError)
        .attach_printable("Failed to list alert actions")?;
    build_alert_action_list_response(actions)
}

pub async fn retrieve_alert_action(
    state: AppState,
    id: String,
) -> ObservabilityApiResult<api::AlertActionResponse> {
    build_alert_action_response(find_alert_action_by_id(&state, id).await?)
}

pub async fn update_alert_action(
    state: AppState,
    (id, actor, request): (String, Option<String>, api::AlertActionUpdateRequest),
) -> ObservabilityApiResult<api::AlertActionResponse> {
    let actor = validate_actor(actor)?;
    let current = find_active_alert_action_by_id(&state, id).await?;
    let config = parse_config(&state, request.action_type, request.config)?;
    let now = date_time::now();
    let action = state
        .store
        .insert_alert_action_and_end_by_id(
            current.id,
            AlertAction {
                id: generate_time_ordered_id("act"),
                rule_id: current.rule_id,
                config,
                status: AlertActionStatus::Active,
                priority: current.priority,
                created_by: actor.clone(),
                last_modified_by: actor,
                created_at: now,
                last_modified_at: now,
            },
        )
        .await
        .map_err(not_active_or_internal)?;
    build_alert_action_response(action)
}

pub async fn end_alert_action(
    state: AppState,
    (id, actor): (String, Option<String>),
) -> ObservabilityApiResult<api::AlertActionResponse> {
    let actor = validate_actor(actor)?;
    let current = find_active_alert_action_by_id(&state, id).await?;
    let action = state
        .store
        .end_alert_action_by_id(current.id, actor, date_time::now())
        .await
        .map_err(not_active_or_internal)?;
    build_alert_action_response(action)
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
    let actions = state
        .store
        .update_alert_action_priorities_by_rule_id(
            rule_id,
            request.action_ids,
            actor,
            date_time::now(),
        )
        .await
        .change_context(ObservabilityError::InternalServerError)
        .attach_printable("Failed to reorder alert actions")?;
    build_alert_action_list_response(actions)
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

async fn find_active_alert_action_by_id(
    state: &AppState,
    id: String,
) -> ObservabilityApiResult<AlertAction> {
    let action = find_alert_action_by_id(state, id).await?;
    when(action.status != AlertActionStatus::Active, || {
        Err(report!(ObservabilityError::AlertActionNotActive))
    })?;
    Ok(action)
}

fn not_active_or_internal(error: Report<DatabaseError>) -> Report<ObservabilityError> {
    let not_active = matches!(error.current_context(), DatabaseError::NotFound);
    error.change_context(if not_active {
        ObservabilityError::AlertActionNotActive
    } else {
        ObservabilityError::InternalServerError
    })
}

async fn list_active_alert_actions_by_rule_id(
    state: &AppState,
    rule_id: String,
) -> ObservabilityApiResult<Vec<AlertAction>> {
    state
        .store
        .list_alert_actions_by_rule_id(rule_id, Some(AlertActionStatus::Active))
        .await
        .change_context(ObservabilityError::InternalServerError)
        .attach_printable("Failed to list alert actions")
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

fn parse_config(
    state: &AppState,
    action_type: api::AlertActionType,
    config: serde_json::Value,
) -> ObservabilityApiResult<AlertActionConfig> {
    let config = match action_type {
        api::AlertActionType::Notification => {
            serde_json::from_value(config).map(AlertActionConfig::Notification)
        }
        api::AlertActionType::Silence => {
            serde_json::from_value(config).map(AlertActionConfig::Silence)
        }
        api::AlertActionType::Grouping => {
            serde_json::from_value(config).map(AlertActionConfig::Grouping)
        }
    }
    .change_context(ObservabilityError::InvalidDataValue {
        field_name: "config",
    })?;
    match &config {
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
            when(
                grouping.group_by.is_empty()
                    || !grouping.group_by.iter().all(|key| is_label_key(key)),
                || {
                    Err(report!(ObservabilityError::InvalidDataValue {
                        field_name: "config.group_by"
                    }))
                },
            )?;
        }
    }
    Ok(config)
}

fn validate_matchers(matchers: &[Matcher]) -> ObservabilityApiResult<()> {
    when(
        matchers
            .iter()
            .any(|matcher| !is_label_key(&matcher.key) || matcher.value.trim().is_empty()),
        || {
            Err(report!(ObservabilityError::InvalidDataValue {
                field_name: "config.matchers"
            }))
        },
    )
}

fn is_label_key(key: &str) -> bool {
    !key.is_empty()
        && key.chars().count() <= MAX_LABEL_KEY_CHARS
        && key.chars().all(is_label_key_char)
}

fn build_alert_action_list_response(
    actions: Vec<AlertAction>,
) -> ObservabilityApiResult<api::AlertActionListResponse> {
    Ok(api::AlertActionListResponse {
        items: actions
            .into_iter()
            .map(build_alert_action_response)
            .collect::<ObservabilityApiResult<_>>()?,
    })
}

fn build_alert_action_response(
    action: AlertAction,
) -> ObservabilityApiResult<api::AlertActionResponse> {
    let (action_type, config) = match &action.config {
        AlertActionConfig::Notification(config) => (
            api::AlertActionType::Notification,
            serde_json::to_value(config),
        ),
        AlertActionConfig::Silence(config) => {
            (api::AlertActionType::Silence, serde_json::to_value(config))
        }
        AlertActionConfig::Grouping(config) => {
            (api::AlertActionType::Grouping, serde_json::to_value(config))
        }
    };
    Ok(api::AlertActionResponse {
        config: config.change_context(ObservabilityError::InternalServerError)?,
        action_type,
        id: action.id,
        rule_id: action.rule_id,
        status: action.status.to_string(),
        priority: action.priority,
        created_by: action.created_by,
        last_modified_by: action.last_modified_by,
        created_at: action.created_at,
        last_modified_at: action.last_modified_at,
    })
}
