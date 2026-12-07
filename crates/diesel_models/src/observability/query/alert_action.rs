use async_bb8_diesel::{AsyncConnection, AsyncRunQueryDsl};
use common_utils::errors::ReportSwitchExt;
use diesel::{associations::HasTable, prelude::*};
use error_stack::report;
use time::PrimitiveDateTime;

use crate::{
    errors::DatabaseError,
    observability::{
        alert_action::{AlertAction, AlertActionNew, AlertActionStatus},
        schema::alert_action::dsl,
    },
    query::generics,
    DatabaseConnectionWithContext, StorageResult,
};

impl AlertActionNew {
    pub async fn insert(
        self,
        conn: &DatabaseConnectionWithContext<'_>,
    ) -> StorageResult<AlertAction> {
        generics::generic_insert(conn, self).await
    }

    pub async fn insert_and_end_by_id(
        self,
        conn: &DatabaseConnectionWithContext<'_>,
        id: String,
    ) -> StorageResult<AlertAction> {
        conn.raw_connection()
            .transaction_async(move |connection| async move {
                diesel::update(
                    dsl::alert_action
                        .filter(dsl::id.eq(id))
                        .filter(dsl::status.eq(AlertActionStatus::Active)),
                )
                .set((
                    dsl::status.eq(AlertActionStatus::Ended),
                    dsl::last_modified_by.eq(self.created_by.clone()),
                    dsl::last_modified_at.eq(self.created_at),
                ))
                .returning(AlertAction::as_returning())
                .get_result_async(&connection)
                .await?;
                diesel::insert_into(dsl::alert_action)
                    .values(self)
                    .returning(AlertAction::as_returning())
                    .get_result_async(&connection)
                    .await
            })
            .await
            .map_err(|error| report!(error))
            .switch()
    }
}

impl AlertAction {
    pub async fn find_by_id(
        conn: &DatabaseConnectionWithContext<'_>,
        id: String,
    ) -> StorageResult<Self> {
        generics::generic_find_by_id::<<Self as HasTable>::Table, _, _>(conn, id).await
    }

    pub async fn list_by_rule_id(
        conn: &DatabaseConnectionWithContext<'_>,
        rule_id: String,
        status: Option<AlertActionStatus>,
    ) -> StorageResult<Vec<Self>> {
        let mut query =
            crate::list::into_boxed_list(dsl::alert_action.filter(dsl::rule_id.eq(rule_id)));
        if let Some(status) = status {
            query = query.filter(dsl::status.eq(status));
        }
        query
            .order((dsl::priority, dsl::created_at))
            .select(Self::as_select())
            .load_async(conn.raw_connection())
            .await
            .map_err(|error| report!(error).change_context(DatabaseError::Others))
    }

    pub async fn end_by_id(
        conn: &DatabaseConnectionWithContext<'_>,
        id: String,
        last_modified_by: String,
        last_modified_at: PrimitiveDateTime,
    ) -> StorageResult<Self> {
        diesel::update(
            dsl::alert_action
                .filter(dsl::id.eq(id))
                .filter(dsl::status.eq(AlertActionStatus::Active)),
        )
        .set((
            dsl::status.eq(AlertActionStatus::Ended),
            dsl::last_modified_by.eq(last_modified_by),
            dsl::last_modified_at.eq(last_modified_at),
        ))
        .returning(Self::as_returning())
        .get_result_async(conn.raw_connection())
        .await
        .map_err(|error| report!(error))
        .switch()
    }

    pub async fn update_priorities_by_rule_id(
        conn: &DatabaseConnectionWithContext<'_>,
        rule_id: String,
        action_ids: Vec<String>,
        last_modified_by: String,
        last_modified_at: PrimitiveDateTime,
    ) -> StorageResult<Vec<Self>> {
        conn.raw_connection()
            .transaction_async(move |connection| async move {
                let mut actions = Vec::with_capacity(action_ids.len());
                for (priority, id) in (1..).zip(action_ids) {
                    let action = diesel::update(
                        dsl::alert_action
                            .filter(dsl::id.eq(id))
                            .filter(dsl::rule_id.eq(rule_id.clone()))
                            .filter(dsl::status.eq(AlertActionStatus::Active)),
                    )
                    .set((
                        dsl::priority.eq(priority),
                        dsl::last_modified_by.eq(last_modified_by.clone()),
                        dsl::last_modified_at.eq(last_modified_at),
                    ))
                    .returning(Self::as_returning())
                    .get_result_async(&connection)
                    .await?;
                    actions.push(action);
                }
                Ok::<Vec<Self>, diesel::result::Error>(actions)
            })
            .await
            .map_err(|error| report!(error).change_context(DatabaseError::Others))
    }
}
