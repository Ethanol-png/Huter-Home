//! What only an administrator may read, for the service to read for the app.

use std::sync::Arc;

use hu_fix::{Actions, Look as ServiceLook, Problem};
use hu_sysinfo::Probe;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::look::{FailedSignIn, failed_sign_ins};

/// One failed sign-in as it goes from the service to the app. There is no
/// account name in it: everyone who is signed in can ask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attempt {
    /// Seconds since 1970.
    pub at: i64,
    pub address: String,
}

impl Attempt {
    /// `None` for a time that no calendar has.
    pub fn sign_in(&self) -> Option<FailedSignIn> {
        let at = OffsetDateTime::from_unix_timestamp(self.at).ok()?;
        Some(FailedSignIn { at, address: self.address.clone() })
    }
}

/// The recent failed sign-ins over the network.
pub struct FailedSignIns(pub Arc<dyn Probe>);

impl ServiceLook for FailedSignIns {
    const NAME: &'static str = "watch.failed-sign-ins";
    type Params = ();
    type Answer = Vec<Attempt>;

    fn look(&self, (): &()) -> Result<Vec<Attempt>, Problem> {
        let failed = failed_sign_ins(&*self.0).map_err(Problem::failed)?;
        Ok(failed
            .into_iter()
            .map(|f| Attempt { at: f.at.unix_timestamp(), address: f.address })
            .collect())
    }
}

/// What the service offers from this crate.
pub fn actions(probe: &Arc<dyn Probe>) -> Actions {
    Actions::new().with_look(FailedSignIns(Arc::clone(probe)))
}
