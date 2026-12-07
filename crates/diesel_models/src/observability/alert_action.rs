use diesel::{Identifiable, Insertable, Queryable, Selectable};
use time::PrimitiveDateTime;

use crate::observability::schema::alert_action;

#[derive(Clone, Debug, Insertable, serde::Serialize, serde::Deserialize)]
#[diesel(table_name = alert_action)]
pub struct AlertActionNew {
    pub id: String,
    pub rule_id: String,
    #[diesel(column_name = type_)]
    pub action_type: AlertActionType,
    pub config: AlertActionConfigData,
    pub status: AlertActionStatus,
    pub priority: i32,
    pub created_by: String,
    pub last_modified_by: String,
    pub created_at: PrimitiveDateTime,
    pub last_modified_at: PrimitiveDateTime,
}

#[derive(
    Clone, Debug, Identifiable, Queryable, Selectable, serde::Serialize, serde::Deserialize,
)]
#[diesel(table_name = alert_action, primary_key(id), check_for_backend(diesel::pg::Pg))]
pub struct AlertAction {
    pub id: String,
    pub rule_id: String,
    #[diesel(column_name = type_)]
    pub action_type: AlertActionType,
    pub config: AlertActionConfigData,
    pub status: AlertActionStatus,
    pub priority: i32,
    pub created_by: String,
    pub last_modified_by: String,
    pub created_at: PrimitiveDateTime,
    pub last_modified_at: PrimitiveDateTime,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    strum::Display,
    strum::EnumString,
)]
#[router_derive::diesel_enum(storage_type = "text")]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum AlertActionStatus {
    Active,
    Ended,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    strum::Display,
    strum::EnumString,
)]
#[router_derive::diesel_enum(storage_type = "text")]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum AlertActionType {
    Notification,
    Silence,
    Grouping,
}

#[derive(
    Clone,
    Debug,
    PartialEq,
    serde::Deserialize,
    serde::Serialize,
    diesel::AsExpression,
    diesel::FromSqlRow,
)]
#[diesel(sql_type = diesel::sql_types::Jsonb)]
#[serde(tag = "version", rename_all = "snake_case")]
pub enum AlertActionConfigData {
    V1(serde_json::Value),
}

common_utils::impl_to_sql_from_sql_json!(AlertActionConfigData);
