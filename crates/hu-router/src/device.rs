//! Which router is this, exactly?

use serde::{Deserialize, Serialize};

use crate::firmware::Title;

/// What a router that runs OpenWrt says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouterIdentity {
    /// OpenWrt's name for the exact board and hardware version, such as
    /// `tplink,archer-c7-v2`. It comes from the firmware that is running, so
    /// it is right whenever OpenWrt itself is.
    pub board: String,
    pub model: String,
    /// Chip family, such as `ath79/generic`.
    pub target: String,
    pub version: String,
    pub revision: String,
    /// How the system files are stored: `squashfs`, `ext4`...
    pub filesystem: String,
    /// Only matters for PCs: whether it starts through UEFI. `None` when the
    /// router has no agent that could tell.
    pub efi: Option<bool>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LabelError {
    #[error("that's a different model than {expected}")]
    OtherModel { expected: String },
    #[error("the hardware version is missing; look for something like {variant} on the label")]
    VersionMissing { variant: String },
}

/// Compares what a person typed from the label under the router with the build
/// that was picked. Spaces, dashes and capitals don't matter, everything else
/// does: "Archer C7 v2" and "Archer C7 v5" need different firmware.
pub fn check_label(typed: &str, titles: &[Title]) -> Result<(), LabelError> {
    let typed = plain(typed);
    let expected =
        || titles.first().map(ToString::to_string).unwrap_or_else(|| "this router".to_owned());

    for t in titles {
        let model = if t.title.is_empty() { &t.model } else { &t.title };
        let short = plain(model) + &plain(&t.variant);
        let long = plain(&t.vendor) + &short;
        if !short.is_empty() && (typed == short || typed == long) {
            return Ok(());
        }
    }
    for t in titles.iter().filter(|t| !t.variant.is_empty()) {
        let model = plain(&t.model);
        if typed == model || typed == plain(&t.vendor) + &model {
            return Err(LabelError::VersionMissing { variant: t.variant.clone() });
        }
    }
    Err(LabelError::OtherModel { expected: expected() })
}

fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(vendor: &str, model: &str, variant: &str) -> Title {
        Title {
            vendor: vendor.into(),
            model: model.into(),
            variant: variant.into(),
            title: String::new(),
        }
    }

    #[test]
    fn accepts_the_label_however_it_is_written() {
        let titles = [title("TP-Link", "Archer C7", "v2")];
        for typed in ["Archer C7 v2", "archer c7 V2", "TP-LINK ArcherC7-v2", "tplink archer c7v2"] {
            assert_eq!(check_label(typed, &titles), Ok(()), "{typed}");
        }
    }

    #[test]
    fn asks_for_the_hardware_version_and_refuses_another_one() {
        let titles = [title("TP-Link", "Archer C7", "v2")];
        assert_eq!(
            check_label("Archer C7", &titles),
            Err(LabelError::VersionMissing { variant: "v2".into() })
        );
        for typed in ["Archer C7 v5", "Archer C7 v21", "", "yes", "v2"] {
            assert!(
                matches!(check_label(typed, &titles), Err(LabelError::OtherModel { .. })),
                "{typed}"
            );
        }
    }

    #[test]
    fn a_router_sold_under_two_names_accepts_both() {
        let titles = [title("Linksys", "E8450", ""), title("Belkin", "RT3200", "")];
        assert_eq!(check_label("Belkin RT3200", &titles), Ok(()));
        assert_eq!(check_label("e8450", &titles), Ok(()));
    }

    #[test]
    fn nothing_matches_when_there_is_no_title() {
        assert!(check_label("", &[]).is_err());
        assert!(check_label("", &[title("", "", "")]).is_err());
    }
}
