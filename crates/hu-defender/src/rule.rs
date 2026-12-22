use serde::{Deserialize, Serialize};

/// Defender's rules against what attacks have in common ("attack surface
/// reduction"). Rules that only make sense in a company are left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "defender/"))]
pub enum Rule {
    /// No program may save a driver that is known to be unsafe.
    UnsafeDrivers,
    /// No program may read passwords from Windows' memory.
    PasswordTheft,
    /// No program may hide in Windows' event system to come back after a
    /// restart.
    HiddenRestart,
    /// Programs that arrive by email don't start.
    EmailPrograms,
    /// Scripts don't start programs they downloaded.
    ScriptDownloads,
    /// Scripts that hide what they do don't run.
    HiddenScripts,
    /// Office macros don't reach into Windows.
    MacrosInWindows,
    /// Office doesn't start other programs.
    OfficeStartsPrograms,
    /// Office doesn't save programs.
    OfficeSavesPrograms,
    /// Office doesn't put code into other programs.
    OfficeInjectsCode,
    /// Outlook doesn't start other programs.
    MailStartsPrograms,
    /// The PDF reader doesn't start other programs.
    PdfStartsPrograms,
    /// Unknown programs on a USB stick don't start.
    UsbPrograms,
    /// Files that look like ransomware are stopped until they are known.
    LooksLikeRansomware,
}

impl Rule {
    pub const ALL: &[Self] = &[
        Self::UnsafeDrivers,
        Self::PasswordTheft,
        Self::HiddenRestart,
        Self::EmailPrograms,
        Self::ScriptDownloads,
        Self::HiddenScripts,
        Self::MacrosInWindows,
        Self::OfficeStartsPrograms,
        Self::OfficeSavesPrograms,
        Self::OfficeInjectsCode,
        Self::MailStartsPrograms,
        Self::PdfStartsPrograms,
        Self::UsbPrograms,
        Self::LooksLikeRansomware,
    ];

    /// Microsoft's id, from its "Attack surface reduction rules reference".
    pub fn id(self) -> &'static str {
        match self {
            Self::UnsafeDrivers => "56a863a9-875e-4185-98a7-b882c64b5ce5",
            Self::PasswordTheft => "9e6c4e1f-7d60-472f-ba1a-a39ef669e4b2",
            Self::HiddenRestart => "e6db77e5-3df2-4cf1-b95a-636979351e5b",
            Self::EmailPrograms => "be9ba2d9-53ea-4cdc-84e5-9b1eeee46550",
            Self::ScriptDownloads => "d3e037e1-3eb8-44c8-a917-57927947596d",
            Self::HiddenScripts => "5beb7efe-fd9a-4556-801d-275e5ffc04cc",
            Self::MacrosInWindows => "92e97fa1-2edf-4476-bdd6-9dd0b4dddc7b",
            Self::OfficeStartsPrograms => "d4f940ab-401b-4efc-aadc-ad5f3c50688a",
            Self::OfficeSavesPrograms => "3b576869-a4ec-4529-8536-b80a7769e899",
            Self::OfficeInjectsCode => "75668c1f-73b5-4cf0-bb93-3ecf5cb7cc84",
            Self::MailStartsPrograms => "26190899-1602-49e8-8b27-eb1d0a1ce869",
            Self::PdfStartsPrograms => "7674ba52-37eb-4a4f-a9a1-f0f9a1619a2c",
            Self::UsbPrograms => "b2b3f03d-6a65-4f7b-a9c7-1c7ef74a9ba4",
            Self::LooksLikeRansomware => "c1db55ab-c21a-4637-bb3f-a12568109d35",
        }
    }

    /// The first three are what Microsoft calls its standard protection, which
    /// it recommends without a trial. The rest can get in the way of some apps.
    pub fn is_recommended(self) -> bool {
        matches!(self, Self::UnsafeDrivers | Self::PasswordTheft | Self::HiddenRestart)
    }
}
