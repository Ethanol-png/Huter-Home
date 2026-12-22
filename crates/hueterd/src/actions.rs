use hu_fix::{Actions, Reach};

/// Everything the service can do. A module adds its list with a line here.
///
/// Actions for the user's own settings are left out: the service would change
/// the system account's settings instead.
pub fn actions() -> Actions {
    Actions::new()
        .and(hu_settings::actions(&hu_settings::this_pc()))
        .and(hu_firewall::actions(&hu_firewall::this_pc()))
        .and(hu_defender::actions(&hu_defender::this_pc()))
        .and(hu_dns::actions(&hu_dns::this_pc()))
        .only(Reach::Pc)
}
