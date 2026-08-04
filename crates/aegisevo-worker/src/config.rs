use std::{env, fmt};

use secrecy::SecretString;

use crate::ModelError;

pub struct ModelConfig {
    credential: SecretString,
    model_name: String,
    endpoint: Option<SecretString>,
}

impl ModelConfig {
    pub fn from_env() -> Result<Self, ModelError> {
        let credential = env::var("OPENAI_API_KEY").map_err(|_| ModelError::MissingCredential)?;
        let model_name = env::var("OPENAI_MODEL").map_err(|_| ModelError::InvalidConfiguration)?;
        let endpoint = env::var("OPENAI_BASE_URL")
            .or_else(|_| env::var("OPENAI_API_BASE"))
            .ok();
        Self::from_values(&credential, &model_name, endpoint.as_deref())
    }

    pub fn from_values(
        credential: &str,
        model_name: &str,
        endpoint: Option<&str>,
    ) -> Result<Self, ModelError> {
        if credential.is_empty() {
            return Err(ModelError::MissingCredential);
        }
        if model_name.is_empty() || endpoint.is_some_and(str::is_empty) {
            return Err(ModelError::InvalidConfiguration);
        }
        Ok(Self {
            credential: SecretString::from(credential.to_owned()),
            model_name: model_name.to_owned(),
            endpoint: endpoint.map(|value| SecretString::from(value.to_owned())),
        })
    }

    pub fn model_name(&self) -> &str {
        &self.model_name
    }
}

impl fmt::Debug for ModelConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _credential = &self.credential;
        formatter
            .debug_struct("ModelConfig")
            .field("credential", &"[REDACTED]")
            .field("model_name", &self.model_name)
            .field("endpoint", &self.endpoint.as_ref().map(|_| "[CONFIGURED]"))
            .finish()
    }
}
