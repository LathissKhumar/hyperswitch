use diesel_models::{
    observability::{alert_action as storage, alert_action_data as data_storage, alert_label},
    StorageResult,
};

use crate::{db::Store, domain_models::alert_action as domain};

#[async_trait::async_trait]
pub trait AlertActionInterface {
    async fn insert_alert_action(
        &self,
        action: domain::AlertAction,
    ) -> StorageResult<domain::AlertAction>;

    async fn insert_alert_actions(&self, actions: Vec<domain::AlertAction>) -> StorageResult<()>;

    async fn find_alert_action_by_id(&self, id: String) -> StorageResult<domain::AlertAction>;

    async fn list_alert_actions_by_rule_id(
        &self,
        rule_id: String,
        status: Option<domain::AlertActionStatus>,
    ) -> StorageResult<Vec<domain::AlertAction>>;

    async fn insert_alert_action_data(
        &self,
        data: domain::AlertActionData,
    ) -> StorageResult<domain::AlertActionData>;

    async fn find_alert_action_data_by_occurrence_id_action_id_optional(
        &self,
        occurrence_id: String,
        action_id: String,
    ) -> StorageResult<Option<domain::AlertActionData>>;

    async fn find_previous_alert_occurrence_id_by_rule_id_labels_optional(
        &self,
        rule_id: String,
        occurrence_id: String,
        labels: Vec<(domain::LabelKey, String)>,
    ) -> StorageResult<Option<String>>;
}

#[async_trait::async_trait]
impl AlertActionInterface for Store {
    async fn insert_alert_action(
        &self,
        action: domain::AlertAction,
    ) -> StorageResult<domain::AlertAction> {
        storage::AlertActionNew::from(action)
            .insert(&self.connection().await?)
            .await
            .map(domain::AlertAction::from)
    }

    async fn insert_alert_actions(&self, actions: Vec<domain::AlertAction>) -> StorageResult<()> {
        storage::AlertActionNew::batch_insert(
            actions
                .into_iter()
                .map(storage::AlertActionNew::from)
                .collect(),
            &self.connection().await?,
        )
        .await
    }

    async fn find_alert_action_by_id(&self, id: String) -> StorageResult<domain::AlertAction> {
        storage::AlertAction::find_by_id(&self.connection().await?, id)
            .await
            .map(domain::AlertAction::from)
    }

    async fn list_alert_actions_by_rule_id(
        &self,
        rule_id: String,
        status: Option<domain::AlertActionStatus>,
    ) -> StorageResult<Vec<domain::AlertAction>> {
        storage::AlertAction::list_by_rule_id(&self.connection().await?, rule_id, status)
            .await
            .map(|actions| actions.into_iter().map(domain::AlertAction::from).collect())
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

    async fn find_alert_action_data_by_occurrence_id_action_id_optional(
        &self,
        occurrence_id: String,
        action_id: String,
    ) -> StorageResult<Option<domain::AlertActionData>> {
        data_storage::AlertActionData::find_optional_by_occurrence_id_action_id(
            &self.connection().await?,
            occurrence_id,
            action_id,
        )
        .await
        .map(|data| data.map(domain::AlertActionData::from))
    }

    async fn find_previous_alert_occurrence_id_by_rule_id_labels_optional(
        &self,
        rule_id: String,
        occurrence_id: String,
        labels: Vec<(domain::LabelKey, String)>,
    ) -> StorageResult<Option<String>> {
        alert_label::AlertLabel::find_optional_previous_occurrence_id_by_rule_id_labels(
            &self.connection().await?,
            rule_id,
            occurrence_id,
            labels,
        )
        .await
    }
}
