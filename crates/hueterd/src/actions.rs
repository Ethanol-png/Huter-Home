use hu_fix::{Actions, Problem, Reach};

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
        .and(hu_hijack::actions(&hu_hijack::store::this_pc()))
        .and(hu_maintenance::actions(&hu_maintenance::this_pc()))
        .and(hu_watch::service::actions(&hu_sysinfo::probe::this_pc()))
        .and(hu_windows_update::actions(&hu_windows_update::this_pc()))
        .only(Reach::Pc)
}

/// What to take back when Hüter is removed for good: things that only make sense
/// with it, such as firewall rules of its own. Windows' own protection stays on.
/// A module adds its function here. An update of Hüter doesn't run these.
pub const CLEAN_UP: &[fn() -> Result<(), Problem>] =
    &[|| hu_firewall::remove_own_rules(&*hu_firewall::this_pc())];
