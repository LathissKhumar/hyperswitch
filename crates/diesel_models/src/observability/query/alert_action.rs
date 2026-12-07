use async_bb8_diesel::AsyncRunQueryDsl;
use diesel::prelude::*;
use error_stack::report;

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

    pub async fn batch_insert(
        actions: Vec<Self>,
        conn: &DatabaseConnectionWithContext<'_>,
    ) -> StorageResult<()> {
        generics::generic_insert::<_, _, AlertAction>(conn, actions).await?;
        Ok(())
    }
}

impl AlertAction {
    pub async fn find_by_id(
        conn: &DatabaseConnectionWithContext<'_>,
        id: String,
    ) -> StorageResult<Self> {
        dsl::alert_action
            .filter(dsl::id.eq(id))
            .order(dsl::version.desc())
            .select(Self::as_select())
            .first_async(conn.raw_connection())
            .await
            .map_err(|error| match error {
                diesel::result::Error::NotFound => report!(DatabaseError::NotFound),
                error => report!(error).change_context(DatabaseError::Others),
            })
    }

    pub async fn list_by_rule_id(
        conn: &DatabaseConnectionWithContext<'_>,
        rule_id: String,
        status: Option<AlertActionStatus>,
    ) -> StorageResult<Vec<Self>> {
        let mut actions: Vec<Self> = dsl::alert_action
            .filter(dsl::rule_id.eq(rule_id))
            .distinct_on(dsl::id)
            .order((dsl::id, dsl::version.desc()))
            .select(Self::as_select())
            .load_async(conn.raw_connection())
            .await
            .map_err(|error| report!(error).change_context(DatabaseError::Others))?;
        actions.retain(|action| status.is_none_or(|status| action.status == status));
        actions.sort_by(|left, right| (left.priority, &left.id).cmp(&(right.priority, &right.id)));
        Ok(actions)
    }
}
