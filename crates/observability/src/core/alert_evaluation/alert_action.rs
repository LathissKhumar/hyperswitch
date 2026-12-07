use std::collections::{BTreeMap, HashSet};

use time::PrimitiveDateTime;

use super::{build_chat_notify_request, format_error_report};
use crate::{
    core::notifier,
    domain::notifier::Outcome,
    domain_models::{
        alert_action::{
            AlertAction, AlertActionConfig, AlertActionData, AlertActionDataStatus,
            AlertActionMetadata, AlertActionMetadataV1, AlertActionStatus, GroupingConfig,
            MatchOperator, Matcher, NotificationConfig, SilenceConfig,
        },
        alert_occurrence::AlertOccurrence,
        evaluator::Notification,
    },
    logger,
    state::AppState,
};

struct ActionFlow<'a> {
    occurrence: &'a AlertOccurrence,
    context: ActionContext,
}

struct ActionContext {
    silenced_by: Option<String>,
    previous_occurrence_id: Option<String>,
}

pub(super) async fn apply_alert_actions(
    state: &AppState,
    actions: &[AlertAction],
    mut fires: Vec<(AlertOccurrence, Notification)>,
    now: PrimitiveDateTime,
) {
    let mut destinations = HashSet::new();
    let chain: Vec<&AlertAction> = actions
        .iter()
        .filter(|action| action.status == AlertActionStatus::Active)
        .filter(|action| match &action.config {
            AlertActionConfig::Notification(config) => {
                let first = destinations.insert(config.destination.as_str());
                if !first {
                    logger::warn!(tag = "alert_action_duplicate_destination", action_id = %action.id, destination = %config.destination, "Skipping a notification action whose destination an earlier action already notifies");
                }
                first
            }
            AlertActionConfig::Silence(_) | AlertActionConfig::Grouping(_) => true,
        })
        .collect();
    fires.sort_by(|(left, _), (right, _)| left.id.cmp(&right.id));
    for (occurrence, notification) in &fires {
        let mut flow = ActionFlow {
            occurrence,
            context: ActionContext {
                silenced_by: None,
                previous_occurrence_id: None,
            },
        };
        for action in &chain {
            flow = match &action.config {
                AlertActionConfig::Silence(config) => apply_silence(flow, action, config, now),
                AlertActionConfig::Grouping(config) => apply_grouping(state, flow, config).await,
                AlertActionConfig::Notification(config) => {
                    apply_notification(state, flow, actions, action, config, notification, now)
                        .await
                }
            };
        }
    }
}

fn labels_match(matchers: &[Matcher], labels: &BTreeMap<String, String>) -> bool {
    matchers.iter().all(|matcher| {
        (labels.get(matcher.key.as_ref()) == Some(&matcher.value))
            == (matcher.op == MatchOperator::Eq)
    })
}

fn apply_silence<'a>(
    mut flow: ActionFlow<'a>,
    action: &AlertAction,
    config: &SilenceConfig,
    now: PrimitiveDateTime,
) -> ActionFlow<'a> {
    if labels_match(&config.matchers, &flow.occurrence.labels)
        && config.starts_at <= now
        && now < config.ends_at
    {
        flow.context.silenced_by = Some(action.id.clone());
    }
    flow
}

async fn apply_grouping<'a>(
    state: &AppState,
    mut flow: ActionFlow<'a>,
    config: &GroupingConfig,
) -> ActionFlow<'a> {
    if !labels_match(&config.matchers, &flow.occurrence.labels) {
        return flow;
    }
    let Some(group) = config
        .group_by
        .iter()
        .map(|key| {
            flow.occurrence
                .labels
                .get(key.as_ref())
                .map(|value| (key.clone(), value.clone()))
        })
        .collect::<Option<Vec<_>>>()
    else {
        flow.context.previous_occurrence_id = None;
        return flow;
    };
    match state
        .store
        .find_previous_alert_occurrence_id_by_rule_id_labels_optional(
            flow.occurrence.rule_id.clone(),
            flow.occurrence.id.clone(),
            group,
        )
        .await
    {
        Ok(previous) => flow.context.previous_occurrence_id = previous,
        Err(error) => {
            logger::error!(tag = "alert_action_failed", occurrence_id = %flow.occurrence.id, error = ?error, "Failed to find the previous fire in the group")
        }
    }
    flow
}

async fn apply_notification<'a>(
    state: &AppState,
    flow: ActionFlow<'a>,
    actions: &[AlertAction],
    action: &AlertAction,
    config: &NotificationConfig,
    notification: &Notification,
    now: PrimitiveDateTime,
) -> ActionFlow<'a> {
    let thread_id = match &flow.context.previous_occurrence_id {
        Some(previous) => {
            let action_ids = actions
                .iter()
                .filter(|other| {
                    matches!(&other.config, AlertActionConfig::Notification(other) if other.destination == config.destination)
                })
                .map(|other| other.id.clone())
                .collect();
            match state
                .store
                .find_alert_action_data_by_occurrence_id_action_ids_optional(
                    previous.clone(),
                    action_ids,
                )
                .await
            {
                Ok(data) => data.and_then(|data| {
                    let AlertActionMetadata::V1(metadata) = data.metadata;
                    metadata.thread_id
                }),
                Err(error) => {
                    logger::error!(tag = "alert_action_failed", occurrence_id = %flow.occurrence.id, action_id = %action.id, error = ?error, "Failed to find the previous fire's thread");
                    None
                }
            }
        }
        None => None,
    };
    let severity = flow.occurrence.labels.get("severity");
    let metadata = match &flow.context.silenced_by {
        Some(silence_id) => AlertActionMetadata::V1(AlertActionMetadataV1 {
            status: AlertActionDataStatus::Muted,
            thread_id,
            message_id: None,
            decided_by: Some(silence_id.clone()),
            error: None,
        }),
        None if !config
            .severities
            .iter()
            .any(|allowed| severity == Some(&allowed.to_string())) =>
        {
            AlertActionMetadata::V1(AlertActionMetadataV1 {
                status: AlertActionDataStatus::Skipped,
                thread_id,
                message_id: None,
                decided_by: None,
                error: None,
            })
        }
        None => {
            let (status, message_id, error) = match notifier::notify_chat(
                state.clone(),
                &config.destination,
                build_chat_notify_request(notification, thread_id.clone()),
            )
            .await
            {
                Ok(Outcome::Delivered(receipt)) => {
                    (AlertActionDataStatus::Sent, receipt.message_id, None)
                }
                Ok(Outcome::Refused(refusal)) => (
                    AlertActionDataStatus::Failed,
                    None,
                    Some(format!(
                        "chat destination refused notification: {}",
                        refusal.code
                    )),
                ),
                Err(error) => (
                    AlertActionDataStatus::Failed,
                    None,
                    Some(format_error_report(&error)),
                ),
            };
            AlertActionMetadata::V1(AlertActionMetadataV1 {
                status,
                thread_id: thread_id.or_else(|| message_id.clone()),
                message_id,
                decided_by: None,
                error,
            })
        }
    };
    if let Err(error) = state
        .store
        .insert_alert_action_data(AlertActionData {
            occurrence_id: flow.occurrence.id.clone(),
            action_id: action.id.clone(),
            metadata,
            created_at: now,
            last_modified_at: now,
        })
        .await
    {
        logger::error!(tag = "alert_action_failed", occurrence_id = %flow.occurrence.id, action_id = %action.id, error = ?error, "Failed to record the notification action result");
    }
    flow
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;
    use crate::domain_models::{
        alert_action::LabelKey,
        alert_occurrence::{AlertOccurrenceData, AlertOccurrenceDataV1},
    };

    fn matcher(key: &str, op: MatchOperator, value: &str) -> Matcher {
        Matcher {
            key: LabelKey::try_from(key.to_owned()).unwrap(),
            op,
            value: value.to_owned(),
        }
    }

    #[test]
    fn matchers_compare_labels_by_operator() {
        let labels = BTreeMap::from([("cluster".to_owned(), "c1".to_owned())]);
        assert!(labels_match(
            &[matcher("cluster", MatchOperator::Eq, "c1")],
            &labels
        ));
        assert!(!labels_match(
            &[matcher("cluster", MatchOperator::Eq, "c2")],
            &labels
        ));
        assert!(labels_match(
            &[matcher("cluster", MatchOperator::Ne, "c2")],
            &labels
        ));
        assert!(!labels_match(
            &[matcher("cluster", MatchOperator::Ne, "c1")],
            &labels
        ));
        assert!(labels_match(
            &[matcher("topic", MatchOperator::Ne, "t1")],
            &labels
        ));
        assert!(!labels_match(
            &[matcher("topic", MatchOperator::Eq, "t1")],
            &labels
        ));
        assert!(labels_match(&[], &labels));
        assert!(!labels_match(
            &[
                matcher("cluster", MatchOperator::Eq, "c1"),
                matcher("cluster", MatchOperator::Ne, "c1")
            ],
            &labels
        ));
    }

    #[test]
    fn silence_window_includes_start_and_excludes_end() {
        let occurrence = AlertOccurrence {
            id: "occ_1".to_owned(),
            rule_id: "rule".to_owned(),
            occurrence_data: AlertOccurrenceData::V1(AlertOccurrenceDataV1 {
                current: 1.0,
                threshold: 0.0,
                expected: None,
                volume: None,
                annotations: BTreeMap::new(),
            }),
            created_at: datetime!(2026-12-07 10:00:00),
            last_modified_at: datetime!(2026-12-07 10:00:00),
            labels: BTreeMap::from([("cluster".to_owned(), "c1".to_owned())]),
        };
        let config = SilenceConfig {
            matchers: vec![matcher("cluster", MatchOperator::Eq, "c1")],
            starts_at: datetime!(2026-12-07 10:00:00),
            ends_at: datetime!(2026-12-07 11:00:00),
            description: "window".to_owned(),
        };
        let action = AlertAction {
            id: "act_silence".to_owned(),
            rule_id: "rule".to_owned(),
            config: AlertActionConfig::Silence(config.clone()),
            status: AlertActionStatus::Active,
            priority: 1,
            created_by: "tester".to_owned(),
            last_modified_by: "tester".to_owned(),
            created_at: datetime!(2026-12-07 09:00:00),
            last_modified_at: datetime!(2026-12-07 09:00:00),
        };
        let silenced_at = |now| {
            let flow = ActionFlow {
                occurrence: &occurrence,
                context: ActionContext {
                    silenced_by: None,
                    previous_occurrence_id: None,
                },
            };
            apply_silence(flow, &action, &config, now)
                .context
                .silenced_by
        };
        assert_eq!(silenced_at(datetime!(2026-12-07 09:59:59.999999)), None);
        assert_eq!(
            silenced_at(datetime!(2026-12-07 10:00:00)),
            Some("act_silence".to_owned())
        );
        assert_eq!(
            silenced_at(datetime!(2026-12-07 10:59:59.999999)),
            Some("act_silence".to_owned())
        );
        assert_eq!(silenced_at(datetime!(2026-12-07 11:00:00)), None);
    }
}
