//! Which page of Windows' Settings app belongs to a check.

/// The page to open for a check, or `None` if Windows has none for it.
///
/// The app opens only what this returns. A screen can name a check, never an
/// address. The addresses are from Microsoft's list of `ms-settings:` pages.
pub fn settings_page(check_id: &str) -> Option<&'static str> {
    Some(match check_id {
        "checkup.antivirus"
        | "checkup.virus-definitions"
        | "checkup.tamper-protection"
        | "checkup.unwanted-apps"
        | "checkup.cloud-protection"
        | "checkup.ransomware-shield"
        | "checkup.memory-integrity"
        | "checkup.driver-blocklist"
        | "checkup.exploit-protection"
        | "checkup.firewall"
        | "checkup.smartscreen" => "ms-settings:windowsdefender",
        "checkup.windows-update"
        | "checkup.windows-version"
        | "checkup.secure-boot-certificates" => "ms-settings:windowsupdate",
        "checkup.drive-encryption" => "ms-settings:deviceencryption",
        "checkup.remote-desktop" => "ms-settings:remotedesktop",
        "checkup.smb1" => "ms-settings:optionalfeatures",
        "checkup.autoplay" => "ms-settings:autoplay",
        "checkup.advertising-id" => "ms-settings:privacy",
        "checkup.activity-history" => "ms-settings:privacy-activityhistory",
        "checkup.diagnostic-data" => "ms-settings:privacy-feedback",
        "checkup.clipboard-sync" => "ms-settings:clipboard",
        "checkup.app-permissions" => "ms-settings:privacy-webcam",
        "watch.camera" => "ms-settings:privacy-webcam",
        "watch.microphone" => "ms-settings:privacy-microphone",
        "watch.admin" => "ms-settings:otherusers",
        "watch.apps" => "ms-settings:appsfeatures",
        "watch.sign-ins" => "ms-settings:remotedesktop",
        "clean.startup" => "ms-settings:startupapps",
        "clean.devices" => "ms-settings:windowsupdate-optionalupdates",
        "clean.free-space" => "ms-settings:storagesense",
        _ => return crate::permissions::page(check_id),
    })
}
