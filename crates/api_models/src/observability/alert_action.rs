use serde::{Deserialize, Serialize};
use time::PrimitiveDateTime;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertActionType {
    Notification,
    Silence,
    Grouping,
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
#[serde(deny_unknown_fields)]
pub struct AlertActionCreateRequest {
    #[serde(rename = "type")]
    pub action_type: AlertActionType,
    pub config: serde_json::Value,
    pub priority: Option<i32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlertActionUpdateRequest {
    #[serde(rename = "type")]
    pub action_type: AlertActionType,
    pub config: serde_json::Value,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlertActionOrderRequest {
    pub action_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AlertActionResponse {
    pub id: String,
    pub rule_id: String,
    #[serde(rename = "type")]
    pub action_type: AlertActionType,
    pub config: serde_json::Value,
    pub status: String,
    pub priority: i32,
    pub created_by: String,
    pub last_modified_by: String,
    #[serde(with = "common_utils::custom_serde::iso8601")]
    pub created_at: PrimitiveDateTime,
    #[serde(with = "common_utils::custom_serde::iso8601")]
    pub last_modified_at: PrimitiveDateTime,
}

#[derive(Clone, Debug, Serialize)]
pub struct AlertActionListResponse {
    pub items: Vec<AlertActionResponse>,
}
