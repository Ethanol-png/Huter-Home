//! Which Wi-Fi networks are around, how strong they are, and whether another
//! channel would be quieter.

use serde::{Deserialize, Serialize};

use crate::{LookError, Mac, os, plain};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Band {
    #[serde(rename = "2.4")]
    Ghz2,
    #[serde(rename = "5")]
    Ghz5,
    #[serde(rename = "6")]
    Ghz6,
}

/// One radio of a router or repeater.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct AccessPoint {
    /// Nothing for a hidden network.
    pub name: Option<String>,
    pub address: Mac,
    pub band: Band,
    pub channel: u16,
    /// How much of the band it uses, in MHz.
    pub width: u16,
    /// The middle of what it uses, in MHz.
    pub center: u32,
    /// Signal strength in dBm. −30 is next to it, −90 is barely there.
    pub signal: i32,
}

/// The access point this PC uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Joined {
    pub point: Mac,
    pub receive_mbps: u32,
    pub send_mbps: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Nearby {
    pub points: Vec<AccessPoint>,
    pub joined: Option<Joined>,
}

/// What would help, if anything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Advice {
    /// This PC isn't on Wi-Fi.
    NotJoined,
    /// Too far away. No channel will help.
    Weak,
    /// The same network is there on a faster band, and strong enough.
    FasterBand {
        band: Band,
    },
    /// Neighbours use the same channel. This one is much quieter.
    Channel {
        channel: u16,
    },
    Fine,
}

/// Weaker than this, video calls start to stutter.
const WEAK: i32 = -72;
/// Weaker than this, a network doesn't get in the way.
const FAINT: i32 = -90;

/// Looks around for about four seconds.
pub fn look() -> Result<Nearby, LookError> {
    let mut nearby = os::nearby_wifi()?;
    nearby.points.sort_by_key(|p| -p.signal);
    Ok(nearby)
}

/// Why there is nothing to look at, going by what Windows' Wi-Fi functions
/// answered. `None` for every other answer.
#[cfg_attr(not(windows), allow(dead_code))] // Only Windows gives them.
pub(crate) fn why_no_wifi(code: u32) -> Option<LookError> {
    match code {
        // ERROR_SERVICE_NOT_ACTIVE: "WLAN AutoConfig" is stopped.
        1062 => Some(LookError::WifiServiceStopped),
        // ERROR_NDIS_DOT11_POWER_STATE_INVALID: the radio is off.
        0x8034_2002 => Some(LookError::WifiOff),
        _ => None,
    }
}

impl AccessPoint {
    /// From what the radio sends out. `elements` are its "information
    /// elements", which say how wide it really is.
    #[cfg_attr(not(windows), allow(dead_code))] // Only Windows gives it.
    pub(crate) fn new(
        name: &[u8],
        address: Mac,
        frequency: u32,
        signal: i32,
        elements: &[u8],
    ) -> Option<Self> {
        let (band, channel) = channel(frequency)?;
        let (width, center) = width(band, channel, frequency, elements);
        let name = plain(&String::from_utf8_lossy(name));
        Some(Self { name, address, band, channel, width, center, signal })
    }

    fn overlaps(&self, center: u32, width: u16) -> bool {
        self.center.abs_diff(center) < u32::from(self.width + width) / 2
    }
}

/// Band and channel of a 20 MHz channel's middle.
fn channel(frequency: u32) -> Option<(Band, u16)> {
    let (band, start) = match frequency {
        2484 => return Some((Band::Ghz2, 14)),
        2412..=2472 => (Band::Ghz2, 2407),
        5160..=5885 => (Band::Ghz5, 5000),
        5955..=7115 => (Band::Ghz6, 5950),
        _ => return None,
    };
    Some((band, u16::try_from((frequency - start) / 5).ok()?))
}

/// How wide the channel is and where its middle is. Assumes the smallest width
/// when the elements don't say.
fn width(band: Band, channel: u16, frequency: u32, elements: &[u8]) -> (u16, u32) {
    let middle = |of: u8| match band {
        Band::Ghz2 => 2407 + 5 * u32::from(of),
        Band::Ghz5 => 5000 + 5 * u32::from(of),
        Band::Ghz6 => 5950 + 5 * u32::from(of),
    };
    const HT_OPERATION: u8 = 61;
    const VHT_OPERATION: u8 = 192;
    const EXTENSION: u8 = 255;
    const HE_OPERATION: u8 = 36;
    let mut best = (20, frequency);
    let mut rest = elements;
    while let [id, length, after @ ..] = rest {
        let Some((data, next)) = after.split_at_checked(usize::from(*length)) else { break };
        rest = next;
        let found = match (*id, data) {
            // The second byte says whether the other half is above or below.
            (HT_OPERATION, [primary, flags, ..]) if u16::from(*primary) == channel => {
                match flags & 0b11 {
                    1 => Some((40, frequency + 10)),
                    3 => Some((40, frequency - 10)),
                    _ => None,
                }
            }
            (VHT_OPERATION, [kind, first, second, ..]) if *kind > 0 && *first > 0 => {
                Some(wide(*kind, middle(*first), middle(*second), *second))
            }
            // Parameters (3), colour (1), basic rates (2), then for 6 GHz:
            // primary channel, control, first and second middle, rate.
            (EXTENSION, [HE_OPERATION, he @ ..]) if band == Band::Ghz6 => he_six(he, &middle),
            _ => None,
        };
        best = found.filter(|(width, _)| *width > best.0).unwrap_or(best);
    }
    best
}

/// 80 MHz, or 160 MHz where the second middle is 40 MHz away from the first.
fn wide(kind: u8, first: u32, second: u32, second_channel: u8) -> (u16, u32) {
    if kind == 2 || (second_channel > 0 && first.abs_diff(second) == 40) {
        (160, if second_channel > 0 { second } else { first })
    } else {
        (80, first)
    }
}

fn he_six(he: &[u8], middle: &impl Fn(u8) -> u32) -> Option<(u16, u32)> {
    let has_vht = he.get(1)? & 0b0100_0000 != 0;
    let has_co_hosted = he.get(1)? & 0b1000_0000 != 0;
    let has_six = he.get(2)? & 0b10 != 0;
    let start = 6 + usize::from(has_vht) * 3 + usize::from(has_co_hosted);
    let [_primary, control, first, second, ..] = *he.get(start..)? else { return None };
    match control & 0b11 {
        _ if !has_six => None,
        1 => Some((40, middle(first))),
        2 => Some((80, middle(first))),
        3 => Some(wide(1, middle(first), middle(second), second)),
        _ => None,
    }
}

impl Nearby {
    pub fn own(&self) -> Option<&AccessPoint> {
        let joined = self.joined.as_ref()?;
        self.points.iter().find(|p| p.address == joined.point)
    }

    /// How busy a place in the band is because of other networks. 100 is one
    /// neighbour as strong as if it stood in the same room.
    fn busy(&self, band: Band, center: u32, width: u16) -> u32 {
        let own = self.own();
        self.points
            .iter()
            .filter(|p| p.band == band && p.overlaps(center, width))
            // Other radios of the same network move along with it.
            .filter(|p| {
                !own.is_some_and(|own| {
                    own.address == p.address || own.name.is_some() && own.name == p.name
                })
            })
            .map(|p| (p.signal.clamp(FAINT, -40) - FAINT) as u32 * 2)
            .sum()
    }

    pub fn advice(&self) -> Advice {
        let Some(own) = self.own() else { return Advice::NotJoined };
        let same = |band: Band| {
            self.points.iter().any(|p| {
                p.band == band && own.name.is_some() && p.name == own.name && p.signal >= -65
            })
        };
        if own.band == Band::Ghz2
            && let Some(&band) = [Band::Ghz6, Band::Ghz5].iter().find(|&&band| same(band))
        {
            return Advice::FasterBand { band };
        }
        if own.signal < WEAK {
            return Advice::Weak;
        }
        // These don't overlap each other, and every router offers them. On
        // 5 GHz the others are shared with radar.
        let choices: &[u16] = match own.band {
            Band::Ghz2 => &[1, 6, 11],
            Band::Ghz5 => &[36, 149],
            Band::Ghz6 => return Advice::Fine,
        };
        let now = self.busy(own.band, own.center, own.width);
        let quietest = choices
            .iter()
            .map(|&channel| {
                let width = own.width.min(80);
                let center = match own.band {
                    Band::Ghz2 => 2407 + 5 * u32::from(channel),
                    _ => 5000 + 5 * u32::from(channel) + u32::from(width) / 2 - 10,
                };
                (self.busy(own.band, center, width), channel, center)
            })
            .filter(|(_, _, center)| !own.overlaps(*center, 0))
            .min();
        match quietest {
            // Changing a channel cuts everybody off for a moment, so only for
            // a clear gain.
            Some((busy, channel, _)) if now >= 40 && busy * 2 <= now => Advice::Channel { channel },
            _ => Advice::Fine,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(name: &str, last: u8, frequency: u32, signal: i32) -> AccessPoint {
        AccessPoint::new(name.as_bytes(), Mac([0, 0, 0, 0, 0, last]), frequency, signal, &[])
            .unwrap()
    }

    fn nearby(points: Vec<AccessPoint>) -> Nearby {
        let joined = Joined { point: points[0].address, receive_mbps: 100, send_mbps: 100 };
        Nearby { points, joined: Some(joined) }
    }

    #[test]
    fn windows_says_why_there_is_no_wifi_to_look_at() {
        assert_eq!(why_no_wifi(1062), Some(LookError::WifiServiceStopped));
        assert_eq!(why_no_wifi(0x8034_2002), Some(LookError::WifiOff));
        // "Access is denied" and success are handled like any other answer.
        assert_eq!(why_no_wifi(5), None);
        assert_eq!(why_no_wifi(0), None);
    }

    #[test]
    fn channels_and_bands() {
        assert_eq!(channel(2412), Some((Band::Ghz2, 1)));
        assert_eq!(channel(2484), Some((Band::Ghz2, 14)));
        assert_eq!(channel(5180), Some((Band::Ghz5, 36)));
        assert_eq!(channel(5955), Some((Band::Ghz6, 1)));
        assert_eq!(channel(900), None);
    }

    #[test]
    fn widths_come_from_the_radio_itself() {
        let of = |frequency, elements: &[u8]| {
            let p = AccessPoint::new(b"x", Mac([0; 6]), frequency, -50, elements).unwrap();
            (p.width, p.center)
        };
        assert_eq!(of(2437, &[]), (20, 2437));
        assert_eq!(of(2437, &[61, 2, 6, 0b01]), (40, 2447));
        assert_eq!(of(2437, &[61, 2, 6, 0b11]), (40, 2427));
        // Channel 36 as part of 36 to 48 (middle 42), then of 36 to 64 (50).
        assert_eq!(of(5180, &[61, 2, 36, 0b01, 192, 5, 1, 42, 0, 0, 0]), (80, 5210));
        assert_eq!(of(5180, &[192, 5, 1, 42, 50, 0, 0]), (160, 5250));
        // 6 GHz channel 1, 80 MHz with its middle at channel 7.
        let he = [255, 12, 36, 0, 0, 0b10, 0, 0, 0, 1, 2, 7, 0, 0];
        assert_eq!(of(5955, &he), (80, 5985));
        // Cut short, or with a length that lies.
        assert_eq!(of(2437, &[61, 200, 6, 1]), (20, 2437));
        assert_eq!(of(5955, &he[..8]), (20, 5955));
    }

    #[test]
    fn suggests_a_quieter_channel_only_for_a_clear_gain() {
        let crowded = nearby(vec![
            point("home", 1, 2437, -50),
            point("a", 2, 2437, -45),
            point("b", 3, 2442, -55),
            point("c", 4, 2462, -80),
        ]);
        assert_eq!(crowded.advice(), Advice::Channel { channel: 1 });
        let quiet = nearby(vec![point("home", 1, 2437, -50), point("a", 2, 2437, -85)]);
        assert_eq!(quiet.advice(), Advice::Fine);
        let everywhere = nearby(vec![
            point("home", 1, 2437, -50),
            point("a", 2, 2412, -50),
            point("b", 3, 2437, -50),
            point("c", 4, 2462, -50),
        ]);
        assert_eq!(everywhere.advice(), Advice::Fine);
    }

    #[test]
    fn own_repeaters_are_not_neighbours() {
        let mesh = nearby(vec![point("home", 1, 2437, -50), point("home", 2, 2437, -45)]);
        assert_eq!(mesh.advice(), Advice::Fine);
    }

    #[test]
    fn a_faster_band_or_a_better_place_comes_first() {
        let both = nearby(vec![point("home", 1, 2437, -80), point("home", 2, 5180, -60)]);
        assert_eq!(both.advice(), Advice::FasterBand { band: Band::Ghz5 });
        let far = nearby(vec![point("home", 1, 2437, -80), point("home", 2, 5180, -85)]);
        assert_eq!(far.advice(), Advice::Weak);
        assert_eq!(Nearby::default().advice(), Advice::NotJoined);
    }
}
