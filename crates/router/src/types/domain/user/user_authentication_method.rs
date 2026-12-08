use std::{collections::HashSet, sync::LazyLock};

use common_enums::{Owner, UserAuthType};
use common_types::user::user_auth::{
    AuthConfig, AuthConfigV1, AuthMethod, AuthMethodV1, AuthType, EmailRestriction,
    MagicLinkConfig, Restriction, RoleRestriction, SsoConfig, SsoConfigV1,
};
use diesel_models::{user_role::UserRole, UserAuthenticationMethod};
use error_stack::{report, ResultExt};
use hyperswitch_masking::{PeekInterface, Secret};
use router_env::logger;

use crate::{
    core::errors::{UserErrors, UserResult},
    db::user_role::ListUserRolesByUserIdPayload,
    routes::SessionState,
    types::domain::UserFromStorage,
};

/// Longest `owner_name` the column holds.
const OWNER_NAME_MAX_LENGTH: usize = 64;

/// Shown in place of SSO secrets in admin responses.
const REDACTED_SECRET: &str = "*****";

pub static DEFAULT_USER_AUTH_METHOD: LazyLock<UserAuthenticationMethod> =
    LazyLock::new(|| UserAuthenticationMethod {
        id: String::from("hyperswitch_default"),
        auth_id: String::from("hyperswitch"),
        owner_id: String::from("hyperswitch"),
        owner_type: Owner::Tenant,
        auth_type: UserAuthType::Password,
        private_config: None,
        public_config: None,
        allow_signup: true,
        created_at: common_utils::date_time::now(),
        last_modified_at: common_utils::date_time::now(),
        email_domain: String::from("hyperswitch"),
        org_id: None,
        config: None,
        owner_name: None,
    });

pub trait AuthConfigExt: Sized {
    fn from_stored_value(value: serde_json::Value) -> UserResult<Self>;

    fn from_request_value(value: serde_json::Value) -> UserResult<Self>;

    fn auth_methods(&self) -> &[AuthMethod];

    fn redacted(&self) -> Self;
}

impl AuthConfigExt for AuthConfig {
    fn from_stored_value(mut value: serde_json::Value) -> UserResult<Self> {
        if let Some(entries) = value
            .get_mut("auth_methods")
            .and_then(serde_json::Value::as_array_mut)
        {
            let stored_count = entries.len();
            entries.retain(|entry| serde_json::from_value::<AuthMethod>(entry.clone()).is_ok());

            let skipped = stored_count.saturating_sub(entries.len());
            if skipped > 0 {
                logger::warn!(
                    skipped,
                    "Skipped unrecognised entries in stored auth config"
                );
            }
        }

        serde_json::from_value(value)
            .change_context(UserErrors::InternalServerError)
            .attach_printable("Failed to parse stored auth config")
    }

    fn from_request_value(value: serde_json::Value) -> UserResult<Self> {
        // Parse each entry on its own first, so the admin gets the reason and the index.
        if let Some(entries) = value
            .get("auth_methods")
            .and_then(serde_json::Value::as_array)
        {
            for (index, entry) in entries.iter().enumerate() {
                serde_json::from_value::<AuthMethod>(entry.clone()).map_err(|error| {
                    report!(UserErrors::InvalidAuthMethodOperationWithMessage(format!(
                        "Invalid auth method at index {index}: {error}"
                    )))
                })?;
            }
        }

        let config: Self = serde_json::from_value(value).map_err(|error| {
            report!(UserErrors::InvalidAuthMethodOperationWithMessage(format!(
                "Invalid auth config: {error}"
            )))
        })?;

        let mut seen = HashSet::new();
        for name in config.auth_methods().iter().map(AuthMethod::name) {
            if !seen.insert(name) {
                return Err(report!(UserErrors::InvalidAuthMethodOperationWithMessage(
                    format!("Auth method `{name}` is listed more than once")
                )));
            }
        }

        Ok(config)
    }

    fn auth_methods(&self) -> &[AuthMethod] {
        match self {
            Self::V1(config) => &config.auth_methods,
        }
    }

    fn redacted(&self) -> Self {
        match self {
            Self::V1(config) => Self::V1(AuthConfigV1 {
                auth_methods: config.auth_methods.iter().map(redact_auth_method).collect(),
            }),
        }
    }
}

#[async_trait::async_trait]
pub trait AuthMethodExt {
    /// The method's JSON key, e.g. `okta`.
    fn name(&self) -> &'static str;

    async fn is_restricted_for(
        &self,
        user: &UserFromStorage,
        state: &SessionState,
    ) -> UserResult<bool>;
}

#[async_trait::async_trait]
impl AuthMethodExt for AuthMethod {
    fn name(&self) -> &'static str {
        match self {
            Self::V1(AuthMethodV1::MagicLink(_)) => "magic_link",
            Self::V1(AuthMethodV1::Okta(_)) => "okta",
            Self::V1(AuthMethodV1::Google(_)) => "google",
        }
    }

    async fn is_restricted_for(
        &self,
        user: &UserFromStorage,
        state: &SessionState,
    ) -> UserResult<bool> {
        let restrictions = match self {
            AuthMethod::V1(AuthMethodV1::MagicLink(MagicLinkConfig::V1(config))) => {
                &config.restrictions
            }
            AuthMethod::V1(
                AuthMethodV1::Okta(SsoConfig::V1(config))
                | AuthMethodV1::Google(SsoConfig::V1(config)),
            ) => &config.restrictions,
        };

        let user_roles = state
            .global_store
            .list_user_roles_by_user_id(ListUserRolesByUserIdPayload {
                user_id: user.get_user_id(),
                tenant_id: &state.tenant.tenant_id,
                org_id: None,
                merchant_id: None,
                profile_id: None,
                entity_id: None,
                version: None,
                status: None,
                limit: None,
            })
            .await
            .change_context(UserErrors::InternalServerError)?;

        Ok(restrictions
            .iter()
            .any(|restriction| restriction.is_restricted(user, &user_roles)))
    }
}

fn redact_auth_method(auth_method: &AuthMethod) -> AuthMethod {
    match auth_method {
        AuthMethod::V1(AuthMethodV1::MagicLink(config)) => {
            AuthMethod::V1(AuthMethodV1::MagicLink(config.clone()))
        }
        AuthMethod::V1(AuthMethodV1::Okta(config)) => {
            AuthMethod::V1(AuthMethodV1::Okta(redact_sso_config(config)))
        }
        AuthMethod::V1(AuthMethodV1::Google(config)) => {
            AuthMethod::V1(AuthMethodV1::Google(redact_sso_config(config)))
        }
    }
}

fn redact_sso_config(sso_config: &SsoConfig) -> SsoConfig {
    match sso_config {
        SsoConfig::V1(config) => SsoConfig::V1(SsoConfigV1 {
            client_secret: Secret::new(REDACTED_SECRET.to_string()),
            private_key: config
                .private_key
                .as_ref()
                .map(|_| Secret::new(REDACTED_SECRET.to_string())),
            ..config.clone()
        }),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerName(String);

impl OwnerName {
    pub fn new(name: &str) -> UserResult<Self> {
        let name = name.trim().to_ascii_lowercase();
        let is_valid = !name.is_empty()
            && name.len() <= OWNER_NAME_MAX_LENGTH
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');

        if is_valid {
            Ok(Self(name))
        } else {
            Err(report!(UserErrors::InvalidAuthMethodOperationWithMessage(
                format!(
                    "Invalid owner name: use 1-{OWNER_NAME_MAX_LENGTH} characters from a-z, 0-9 and -"
                )
            )))
        }
    }

    pub fn get_inner(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

pub trait AuthTypeExt {
    fn is_sso(self) -> bool;
}

impl AuthTypeExt for AuthType {
    fn is_sso(self) -> bool {
        match self {
            Self::MagicLink => false,
            Self::Okta | Self::Google => true,
        }
    }
}

pub trait RestrictionExt {
    fn is_restricted(&self, user: &UserFromStorage, user_roles: &[UserRole]) -> bool;
}

impl RestrictionExt for Restriction {
    fn is_restricted(&self, user: &UserFromStorage, user_roles: &[UserRole]) -> bool {
        match self {
            Self::Email(restriction) => restriction.is_restricted(user, user_roles),
            Self::Role(restriction) => restriction.is_restricted(user, user_roles),
        }
    }
}

impl RestrictionExt for EmailRestriction {
    fn is_restricted(&self, user: &UserFromStorage, _user_roles: &[UserRole]) -> bool {
        match self {
            Self::Contains(value) => !email_contains(user, value),
            Self::NotContains(value) => email_contains(user, value),
        }
    }
}

impl RestrictionExt for RoleRestriction {
    fn is_restricted(&self, _user: &UserFromStorage, user_roles: &[UserRole]) -> bool {
        match self {
            Self::NotHasRole(role_id) => user_roles
                .iter()
                .any(|user_role| &user_role.role_id == role_id),
        }
    }
}

fn email_contains(user: &UserFromStorage, value: &str) -> bool {
    user.get_email()
        .peek()
        .to_lowercase()
        .contains(&value.to_lowercase())
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct SsoStateV2 {
    pub id: String,
    pub sso_type: AuthType,
}
