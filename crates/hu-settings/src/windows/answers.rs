//! Reads what DISM writes. Apart from the rest, so that it is tested everywhere.
#![cfg_attr(not(windows), allow(dead_code))] // Only Windows has DISM.

use crate::Feature;

/// The last percentage in text such as `[=====     10.0%     ]`, from 0 to 1.
pub(super) fn percent(text: &str) -> Option<f64> {
    let (before, _) = text.rsplit_once('%')?;
    let number = before.rsplit(|c: char| !c.is_ascii_digit() && c != '.').next()?;
    Some(number.parse::<f64>().ok()?.clamp(0.0, 100.0) / 100.0)
}

/// The state in the answer to `/Get-FeatureInfo`.
pub(super) fn feature(text: &str) -> Option<Feature> {
    let state = text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim() == "State").then(|| value.trim())
    })?;
    match state {
        "Enabled" => Some(Feature::On),
        "Disabled" | "Disabled with Payload Removed" => Some(Feature::Off),
        "Enable Pending" => Some(Feature::OnAfterRestart),
        "Disable Pending" => Some(Feature::OffAfterRestart),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_percentage_counts() {
        assert_eq!(percent("Version: 10.0.26100.1"), None);
        assert_eq!(percent("\r[==       5.0%       ]\r[====    20.0%      ]"), Some(0.2));
        assert_eq!(percent("[====100.0%====]\r\nDone 1"), Some(1.0));
        assert_eq!(percent("%"), None);
    }

    #[test]
    fn a_state_that_is_not_known_is_not_guessed() {
        let answer = |state: &str| {
            format!("Feature Name : SMB1Protocol\r\nRestart Type : Possible\r\nState : {state}\r\n")
        };
        assert_eq!(feature(&answer("Enabled")), Some(Feature::On));
        assert_eq!(feature(&answer("Disabled with Payload Removed")), Some(Feature::Off));
        assert_eq!(feature(&answer("Disable Pending")), Some(Feature::OffAfterRestart));
        assert_eq!(feature(&answer("Something else")), None);
        assert_eq!(feature("Error: 0x800f080c"), None);
    }
}
