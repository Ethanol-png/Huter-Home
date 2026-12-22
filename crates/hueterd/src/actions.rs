use hu_fix::{Actions, Reach};

/// Everything the service can do. A module adds its list with a line here.
///
/// Actions for the user's own settings are left out: the service would change
/// the system account's settings instead.
pub fn actions() -> Actions {
    Actions::new().only(Reach::Pc)
}
