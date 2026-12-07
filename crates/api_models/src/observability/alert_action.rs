use common_types::alert_actions::{self, GroupingConfig, NotificationConfig, SilenceConfig};
use serde::{Deserialize, Serialize};
use time::PrimitiveDateTime;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(
    tag = "type",
    content = "config",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum AlertActionConfig {
    Notification(NotificationConfig),
    Silence(SilenceConfig),
    Grouping(GroupingConfig),
}

impl From<AlertActionConfig> for alert_actions::AlertActionConfig {
    fn from(config: AlertActionConfig) -> Self {
        match config {
            AlertActionConfig::Notification(config) => Self::Notification(config),
            AlertActionConfig::Silence(config) => Self::Silence(config),
            AlertActionConfig::Grouping(config) => Self::Grouping(config),
        }
    }
}

impl From<alert_actions::AlertActionConfig> for AlertActionConfig {
    fn from(config: alert_actions::AlertActionConfig) -> Self {
        match config {
            alert_actions::AlertActionConfig::Notification(config) => Self::Notification(config),
            alert_actions::AlertActionConfig::Silence(config) => Self::Silence(config),
            alert_actions::AlertActionConfig::Grouping(config) => Self::Grouping(config),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertActionStatus {
    Active,
    Inactive,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertActionStatusFilter {
    #[default]
    Active,
    All,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlertActionListConstraints {
    #[serde(default)]
    pub status: AlertActionStatusFilter,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AlertActionCreateRequest {
    #[serde(flatten)]
    pub config: AlertActionConfig,
    pub priority: Option<i32>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AlertActionUpdateRequest {
    pub version: i32,
    #[serde(flatten)]
    pub config: AlertActionConfig,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlertActionDeactivateRequest {
    pub version: i32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlertActionOrderRequest {
    pub action_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AlertActionResponse {
    pub id: String,
    pub version: i32,
    pub rule_id: String,
    #[serde(flatten)]
    pub config: AlertActionConfig,
    pub status: AlertActionStatus,
    pub priority: i32,
    pub created_by: String,
    #[serde(with = "common_utils::custom_serde::iso8601")]
    pub created_at: PrimitiveDateTime,
}

#[derive(Clone, Debug, Serialize)]
pub struct AlertActionListResponse {
    pub items: Vec<AlertActionResponse>,
}
