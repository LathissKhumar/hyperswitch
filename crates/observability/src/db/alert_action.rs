use diesel_models::{observability::alert_action as storage, StorageResult};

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

    async fn insert_alert_action_with_update_by_id_status(
        &self,
        action: domain::AlertAction,
        id: String,
        status: domain::AlertActionStatus,
        update: domain::AlertActionUpdate,
    ) -> StorageResult<domain::AlertAction>;

    async fn update_alert_action_by_id_status(
        &self,
        id: String,
        status: domain::AlertActionStatus,
        update: domain::AlertActionUpdate,
    ) -> StorageResult<domain::AlertAction>;

    async fn update_alert_actions_by_rule_id_status_ids(
        &self,
        rule_id: String,
        status: domain::AlertActionStatus,
        updates: Vec<(String, domain::AlertActionUpdate)>,
    ) -> StorageResult<Vec<domain::AlertAction>>;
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

    async fn insert_alert_action_with_update_by_id_status(
        &self,
        action: domain::AlertAction,
        id: String,
        status: domain::AlertActionStatus,
        update: domain::AlertActionUpdate,
    ) -> StorageResult<domain::AlertAction> {
        storage::AlertActionNew::from(action)
            .insert_with_update_by_id_status(&self.connection().await?, id, status, update)
            .await
            .map(domain::AlertAction::from)
    }

    async fn update_alert_action_by_id_status(
        &self,
        id: String,
        status: domain::AlertActionStatus,
        update: domain::AlertActionUpdate,
    ) -> StorageResult<domain::AlertAction> {
        storage::AlertAction::update_by_id_status(&self.connection().await?, id, status, update)
            .await
            .map(domain::AlertAction::from)
    }

    async fn update_alert_actions_by_rule_id_status_ids(
        &self,
        rule_id: String,
        status: domain::AlertActionStatus,
        updates: Vec<(String, domain::AlertActionUpdate)>,
    ) -> StorageResult<Vec<domain::AlertAction>> {
        storage::AlertAction::update_by_rule_id_status_ids(
            &self.connection().await?,
            rule_id,
            status,
            updates,
        )
        .await
        .map(|actions| actions.into_iter().map(domain::AlertAction::from).collect())
    }
}
