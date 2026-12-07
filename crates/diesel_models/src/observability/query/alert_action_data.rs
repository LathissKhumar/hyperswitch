use async_bb8_diesel::AsyncRunQueryDsl;
use diesel::prelude::*;
use error_stack::report;

use crate::{
    errors::DatabaseError,
    observability::{
        alert_action_data::{AlertActionData, AlertActionDataNew},
        schema::alert_action_data::dsl,
    },
    query::generics,
    DatabaseConnectionWithContext, StorageResult,
};

impl AlertActionDataNew {
    pub async fn insert(
        self,
        conn: &DatabaseConnectionWithContext<'_>,
    ) -> StorageResult<AlertActionData> {
        generics::generic_insert(conn, self).await
    }
}

impl AlertActionData {
    pub async fn find_optional_by_occurrence_id_action_ids(
        conn: &DatabaseConnectionWithContext<'_>,
        occurrence_id: String,
        action_ids: Vec<String>,
    ) -> StorageResult<Option<Self>> {
        dsl::alert_action_data
            .filter(dsl::occurrence_id.eq(occurrence_id))
            .filter(dsl::action_id.eq_any(action_ids))
            .order(dsl::created_at.desc())
            .select(Self::as_select())
            .first_async(conn.raw_connection())
            .await
            .optional()
            .map_err(|error| report!(error).change_context(DatabaseError::Others))
    }
}
