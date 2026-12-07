use diesel_models::{observability::alert_action as storage, StorageResult};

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
}
