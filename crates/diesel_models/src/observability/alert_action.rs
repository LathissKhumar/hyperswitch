use common_types::alert_actions::AlertActionConfig;
use diesel::{AsChangeset, Identifiable, Insertable, Queryable, Selectable};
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
    Inactive,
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
    V1(AlertActionConfig),
}

common_utils::impl_to_sql_from_sql_json!(AlertActionConfigData);

#[derive(Clone, Debug)]
pub enum AlertActionUpdate {
    StatusUpdate {
        status: AlertActionStatus,
        last_modified_by: String,
        last_modified_at: PrimitiveDateTime,
    },
    PriorityUpdate {
        priority: i32,
        last_modified_by: String,
        last_modified_at: PrimitiveDateTime,
    },
}

#[derive(Clone, Debug, AsChangeset)]
#[diesel(table_name = alert_action)]
pub struct AlertActionUpdateInternal {
    pub status: Option<AlertActionStatus>,
    pub priority: Option<i32>,
    pub last_modified_by: String,
    pub last_modified_at: PrimitiveDateTime,
}

impl From<AlertActionUpdate> for AlertActionUpdateInternal {
    fn from(update: AlertActionUpdate) -> Self {
        match update {
            AlertActionUpdate::StatusUpdate {
                status,
                last_modified_by,
                last_modified_at,
            } => Self {
                status: Some(status),
                priority: None,
                last_modified_by,
                last_modified_at,
            },
            AlertActionUpdate::PriorityUpdate {
                priority,
                last_modified_by,
                last_modified_at,
            } => Self {
                status: None,
                priority: Some(priority),
                last_modified_by,
                last_modified_at,
            },
        }
    }
}
