use common_types::alert_rules::Severity;
pub use data_storage::{AlertActionDataStatus, AlertActionMetadata, AlertActionMetadataV1};
use diesel_models::observability::{alert_action as storage, alert_action_data as data_storage};
use storage::AlertActionConfigData;
pub use storage::{AlertActionStatus, AlertActionType};
use time::PrimitiveDateTime;

#[derive(Clone, Debug, PartialEq)]
pub struct AlertAction {
    pub id: String,
    pub rule_id: String,
    pub config: AlertActionConfig,
    pub status: AlertActionStatus,
    pub priority: i32,
    pub created_by: String,
    pub last_modified_by: String,
    pub created_at: PrimitiveDateTime,
    pub last_modified_at: PrimitiveDateTime,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AlertActionConfig {
    Notification(NotificationConfig),
    Silence(SilenceConfig),
    Grouping(GroupingConfig),
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct NotificationConfig {
    pub destination: String,
    pub severities: Vec<Severity>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct SilenceConfig {
    pub matchers: Vec<Matcher>,
    #[serde(with = "common_utils::custom_serde::iso8601")]
    pub starts_at: PrimitiveDateTime,
    #[serde(with = "common_utils::custom_serde::iso8601")]
    pub ends_at: PrimitiveDateTime,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct GroupingConfig {
    pub matchers: Vec<Matcher>,
    pub group_by: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Matcher {
    pub key: String,
    pub op: MatchOperator,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchOperator {
    Eq,
    Ne,
}

impl TryFrom<AlertAction> for storage::AlertActionNew {
    type Error = serde_json::Error;

    fn try_from(action: AlertAction) -> Result<Self, Self::Error> {
        let (action_type, config) = match &action.config {
            AlertActionConfig::Notification(config) => {
                (AlertActionType::Notification, serde_json::to_value(config)?)
            }
            AlertActionConfig::Silence(config) => {
                (AlertActionType::Silence, serde_json::to_value(config)?)
            }
            AlertActionConfig::Grouping(config) => {
                (AlertActionType::Grouping, serde_json::to_value(config)?)
            }
        };
        Ok(Self {
            id: action.id,
            rule_id: action.rule_id,
            action_type,
            config: AlertActionConfigData::V1(config),
            status: action.status,
            priority: action.priority,
            created_by: action.created_by,
            last_modified_by: action.last_modified_by,
            created_at: action.created_at,
            last_modified_at: action.last_modified_at,
        })
    }
}

impl TryFrom<storage::AlertAction> for AlertAction {
    type Error = serde_json::Error;

    fn try_from(row: storage::AlertAction) -> Result<Self, Self::Error> {
        let AlertActionConfigData::V1(config) = row.config;
        let config = match row.action_type {
            AlertActionType::Notification => {
                AlertActionConfig::Notification(serde_json::from_value(config)?)
            }
            AlertActionType::Silence => AlertActionConfig::Silence(serde_json::from_value(config)?),
            AlertActionType::Grouping => {
                AlertActionConfig::Grouping(serde_json::from_value(config)?)
            }
        };
        Ok(Self {
            id: row.id,
            rule_id: row.rule_id,
            config,
            status: row.status,
            priority: row.priority,
            created_by: row.created_by,
            last_modified_by: row.last_modified_by,
            created_at: row.created_at,
            last_modified_at: row.last_modified_at,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlertActionData {
    pub occurrence_id: String,
    pub action_id: String,
    pub metadata: AlertActionMetadata,
    pub created_at: PrimitiveDateTime,
    pub last_modified_at: PrimitiveDateTime,
}

impl From<AlertActionData> for data_storage::AlertActionDataNew {
    fn from(data: AlertActionData) -> Self {
        Self {
            occurrence_id: data.occurrence_id,
            action_id: data.action_id,
            metadata: data.metadata,
            created_at: data.created_at,
            last_modified_at: data.last_modified_at,
        }
    }
}

impl From<data_storage::AlertActionData> for AlertActionData {
    fn from(row: data_storage::AlertActionData) -> Self {
        Self {
            occurrence_id: row.occurrence_id,
            action_id: row.action_id,
            metadata: row.metadata,
            created_at: row.created_at,
            last_modified_at: row.last_modified_at,
        }
    }
}
