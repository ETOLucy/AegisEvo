use aegisevo_storage::PgStore;

use crate::LocalTokenAuthenticator;

#[derive(Clone)]
pub struct ApiState {
    pub store: PgStore,
    pub authenticator: LocalTokenAuthenticator,
}

impl ApiState {
    pub fn new(store: PgStore, authenticator: LocalTokenAuthenticator) -> Self {
        Self {
            store,
            authenticator,
        }
    }
}
