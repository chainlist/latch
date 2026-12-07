//! What every command needs: the database and the provider. Cheap to clone,
//! so work can move to a blocking thread.

use std::sync::Arc;

use crate::db::Db;
use crate::provider::{Configured, Provider};

#[derive(Clone)]
pub struct Services {
    pub db: Arc<Db>,
    pub provider: Arc<dyn Provider>,
}

impl Services {
    pub fn new(db: Db, provider: Arc<dyn Provider>) -> Self {
        Services { db: Arc::new(db), provider }
    }

    /// The app's services: extraction follows the choice made in Settings.
    pub fn configured(db: Db) -> Self {
        let db = Arc::new(db);
        Services { provider: Arc::new(Configured::new(Arc::clone(&db))), db }
    }

    /// Same database, another provider (the sample map's prepared proposals).
    pub fn with_provider(&self, provider: Arc<dyn Provider>) -> Self {
        Services { db: Arc::clone(&self.db), provider }
    }
}
