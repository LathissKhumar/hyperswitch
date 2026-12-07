pub use common_types::alert_rules::{
    AlertActionConfig, GroupingConfig, LabelKey, MatchOperator, Matcher, NotificationConfig,
    SilenceConfig,
};
pub use data_storage::{AlertActionDataStatus, AlertActionMetadata, AlertActionMetadataV1};
use diesel_models::observability::{alert_action as storage, alert_action_data as data_storage};
use storage::AlertActionConfigData;
pub use storage::{AlertActionStatus, AlertActionType, AlertActionUpdate};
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

impl From<AlertAction> for storage::AlertActionNew {
    fn from(action: AlertAction) -> Self {
        let action_type = match action.config {
            AlertActionConfig::Notification(_) => AlertActionType::Notification,
            AlertActionConfig::Silence(_) => AlertActionType::Silence,
            AlertActionConfig::Grouping(_) => AlertActionType::Grouping,
        };
        Self {
            id: action.id,
            rule_id: action.rule_id,
            action_type,
            config: AlertActionConfigData::V1(action.config),
            status: action.status,
            priority: action.priority,
            created_by: action.created_by,
            last_modified_by: action.last_modified_by,
            created_at: action.created_at,
            last_modified_at: action.last_modified_at,
        }
    }
}

impl From<storage::AlertAction> for AlertAction {
    fn from(row: storage::AlertAction) -> Self {
        let AlertActionConfigData::V1(config) = row.config;
        Self {
            id: row.id,
            rule_id: row.rule_id,
            config,
            status: row.status,
            priority: row.priority,
            created_by: row.created_by,
            last_modified_by: row.last_modified_by,
            created_at: row.created_at,
            last_modified_at: row.last_modified_at,
        }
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
