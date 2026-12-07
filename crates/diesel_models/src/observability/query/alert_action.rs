use async_bb8_diesel::{AsyncConnection, AsyncRunQueryDsl};
use common_utils::errors::ReportSwitchExt;
use diesel::{associations::HasTable, prelude::*};
use error_stack::report;

use crate::{
    errors::DatabaseError,
    observability::{
        alert_action::{
            AlertAction, AlertActionNew, AlertActionStatus, AlertActionUpdate,
            AlertActionUpdateInternal,
        },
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

    pub async fn insert_with_update_by_id_status(
        self,
        conn: &DatabaseConnectionWithContext<'_>,
        id: String,
        status: AlertActionStatus,
        update: AlertActionUpdate,
    ) -> StorageResult<AlertAction> {
        conn.raw_connection()
            .transaction_async(move |connection| async move {
                diesel::update(
                    dsl::alert_action
                        .filter(dsl::id.eq(id))
                        .filter(dsl::status.eq(status)),
                )
                .set(AlertActionUpdateInternal::from(update))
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

    pub async fn update_by_id_status(
        conn: &DatabaseConnectionWithContext<'_>,
        id: String,
        status: AlertActionStatus,
        update: AlertActionUpdate,
    ) -> StorageResult<Self> {
        generics::generic_update_with_unique_predicate_get_result::<
            <Self as HasTable>::Table,
            _,
            _,
            _,
        >(
            conn,
            dsl::id.eq(id).and(dsl::status.eq(status)),
            AlertActionUpdateInternal::from(update),
        )
        .await
    }

    pub async fn update_by_rule_id_status_ids(
        conn: &DatabaseConnectionWithContext<'_>,
        rule_id: String,
        status: AlertActionStatus,
        updates: Vec<(String, AlertActionUpdate)>,
    ) -> StorageResult<Vec<Self>> {
        conn.raw_connection()
            .transaction_async(move |connection| async move {
                let mut actions = Vec::with_capacity(updates.len());
                for (id, update) in updates {
                    let action = diesel::update(
                        dsl::alert_action
                            .filter(dsl::id.eq(id))
                            .filter(dsl::rule_id.eq(rule_id.clone()))
                            .filter(dsl::status.eq(status)),
                    )
                    .set(AlertActionUpdateInternal::from(update))
                    .returning(Self::as_returning())
                    .get_result_async(&connection)
                    .await?;
                    actions.push(action);
                }
                Ok::<Vec<Self>, diesel::result::Error>(actions)
            })
            .await
            .map_err(|error| report!(error))
            .switch()
    }
}
