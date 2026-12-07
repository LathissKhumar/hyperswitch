use diesel_models::{
    errors::DatabaseError,
    observability::{alert_action as storage, alert_action_data as data_storage, alert_label},
    StorageResult,
};
use error_stack::ResultExt;
use time::PrimitiveDateTime;

use crate::{db::Store, domain_models::alert_action as domain};

#[async_trait::async_trait]
pub trait AlertActionInterface {
    async fn insert_alert_action(
        &self,
        action: domain::AlertAction,
    ) -> StorageResult<domain::AlertAction>;

    async fn find_alert_action_by_id(&self, id: String) -> StorageResult<domain::AlertAction>;

    async fn list_alert_actions_by_rule_id(
        &self,
        rule_id: String,
        status: Option<domain::AlertActionStatus>,
    ) -> StorageResult<Vec<domain::AlertAction>>;

    async fn end_alert_action_by_id(
        &self,
        id: String,
        last_modified_by: String,
        last_modified_at: PrimitiveDateTime,
    ) -> StorageResult<domain::AlertAction>;

    async fn insert_alert_action_and_end_by_id(
        &self,
        id: String,
        replacement: domain::AlertAction,
    ) -> StorageResult<domain::AlertAction>;

    async fn update_alert_action_priorities_by_rule_id(
        &self,
        rule_id: String,
        action_ids: Vec<String>,
        last_modified_by: String,
        last_modified_at: PrimitiveDateTime,
    ) -> StorageResult<Vec<domain::AlertAction>>;

    async fn insert_alert_action_data(
        &self,
        data: domain::AlertActionData,
    ) -> StorageResult<domain::AlertActionData>;

    async fn find_alert_action_data_by_occurrence_id_action_ids_optional(
        &self,
        occurrence_id: String,
        action_ids: Vec<String>,
    ) -> StorageResult<Option<domain::AlertActionData>>;

    async fn find_previous_alert_occurrence_id_by_rule_id_labels_optional(
        &self,
        rule_id: String,
        occurrence_id: String,
        group: Vec<(String, String)>,
    ) -> StorageResult<Option<String>>;
}

#[async_trait::async_trait]
impl AlertActionInterface for Store {
    async fn insert_alert_action(
        &self,
        action: domain::AlertAction,
    ) -> StorageResult<domain::AlertAction> {
        storage::AlertActionNew::try_from(action)
            .change_context(DatabaseError::Others)?
            .insert(&self.connection().await?)
            .await
            .and_then(to_domain)
    }

    async fn find_alert_action_by_id(&self, id: String) -> StorageResult<domain::AlertAction> {
        storage::AlertAction::find_by_id(&self.connection().await?, id)
            .await
            .and_then(to_domain)
    }

    async fn list_alert_actions_by_rule_id(
        &self,
        rule_id: String,
        status: Option<domain::AlertActionStatus>,
    ) -> StorageResult<Vec<domain::AlertAction>> {
        storage::AlertAction::list_by_rule_id(&self.connection().await?, rule_id, status)
            .await
            .and_then(|actions| actions.into_iter().map(to_domain).collect())
    }

    async fn end_alert_action_by_id(
        &self,
        id: String,
        last_modified_by: String,
        last_modified_at: PrimitiveDateTime,
    ) -> StorageResult<domain::AlertAction> {
        storage::AlertAction::end_by_id(
            &self.connection().await?,
            id,
            last_modified_by,
            last_modified_at,
        )
        .await
        .and_then(to_domain)
    }

    async fn insert_alert_action_and_end_by_id(
        &self,
        id: String,
        replacement: domain::AlertAction,
    ) -> StorageResult<domain::AlertAction> {
        storage::AlertActionNew::try_from(replacement)
            .change_context(DatabaseError::Others)?
            .insert_and_end_by_id(&self.connection().await?, id)
            .await
            .and_then(to_domain)
    }

    async fn update_alert_action_priorities_by_rule_id(
        &self,
        rule_id: String,
        action_ids: Vec<String>,
        last_modified_by: String,
        last_modified_at: PrimitiveDateTime,
    ) -> StorageResult<Vec<domain::AlertAction>> {
        storage::AlertAction::update_priorities_by_rule_id(
            &self.connection().await?,
            rule_id,
            action_ids,
            last_modified_by,
            last_modified_at,
        )
        .await
        .and_then(|actions| actions.into_iter().map(to_domain).collect())
    }

    async fn insert_alert_action_data(
        &self,
        data: domain::AlertActionData,
    ) -> StorageResult<domain::AlertActionData> {
        data_storage::AlertActionDataNew::from(data)
            .insert(&self.connection().await?)
            .await
            .map(domain::AlertActionData::from)
    }

    async fn find_alert_action_data_by_occurrence_id_action_ids_optional(
        &self,
        occurrence_id: String,
        action_ids: Vec<String>,
    ) -> StorageResult<Option<domain::AlertActionData>> {
        data_storage::AlertActionData::find_optional_by_occurrence_id_action_ids(
            &self.connection().await?,
            occurrence_id,
            action_ids,
        )
        .await
        .map(|data| data.map(domain::AlertActionData::from))
    }

    async fn find_previous_alert_occurrence_id_by_rule_id_labels_optional(
        &self,
        rule_id: String,
        occurrence_id: String,
        group: Vec<(String, String)>,
    ) -> StorageResult<Option<String>> {
        alert_label::AlertLabel::find_optional_previous_occurrence_id_by_rule_id_labels(
            &self.connection().await?,
            rule_id,
            occurrence_id,
            group,
        )
        .await
    }
}

fn to_domain(row: storage::AlertAction) -> StorageResult<domain::AlertAction> {
    domain::AlertAction::try_from(row).change_context(DatabaseError::Others)
}
