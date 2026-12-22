//! What a drive says about itself: its temperature and, for NVMe drives, the
//! health log that the NVMe standard defines (log page 2).
//!
//! Both go through one Windows request that can only read and needs no
//! administrator rights. The numbers come from the documentation of
//! `STORAGE_PROPERTY_QUERY`, `STORAGE_PROTOCOL_SPECIFIC_DATA` and
//! `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`.

use serde::Serialize;

use super::Health;
use crate::probe::{Probe, Read, ReadError};

/// How worn an NVMe drive is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "DriveWear"))]
pub struct Wear {
    /// Percent of the life the maker rated it for. Can go past 100.
    pub used: u8,
    /// Percent of the spare blocks that are left.
    pub spare: u8,
    /// The maker's limit for `spare`.
    pub spare_limit: u8,
    /// How often data couldn't be read back correctly.
    pub media_errors: u64,
    pub hours_on: u64,
    pub written_bytes: u64,
    #[serde(skip)]
    warnings: u8,
}

const TOO_HOT: u8 = 1 << 1;
/// Spare blocks used up, not reliable any more, read-only, or its protection
/// against power cuts is broken.
const FAILING: u8 = 1 | 1 << 2 | 1 << 3 | 1 << 4;
/// Past this share of its rated life, a drive is worth watching.
const WORN: u8 = 90;

impl Wear {
    pub fn health(&self) -> Health {
        if self.warnings & FAILING != 0 || self.spare < self.spare_limit {
            Health::ReplaceSoon
        } else if self.warnings & TOO_HOT != 0 || self.used >= WORN || self.media_errors > 0 {
            Health::Watch
        } else {
            Health::Good
        }
    }
}

const DEVICE_PROTOCOL_SPECIFIC: u32 = 50;
const DEVICE_TEMPERATURE: u32 = 52;
const NVME: u32 = 3;
const LOG_PAGE: u32 = 2;
const HEALTH_LOG: u32 = 2;
/// The size of `STORAGE_PROTOCOL_SPECIFIC_DATA`.
const PROTOCOL_DATA: usize = 40;
const LOG_LENGTH: usize = 512;

fn query(numbers: &[u32]) -> Vec<u8> {
    numbers.iter().flat_map(|number| number.to_le_bytes()).collect()
}

fn number<const N: usize>(bytes: &[u8], at: usize) -> Read<[u8; N]> {
    bytes
        .get(at..)
        .and_then(|rest| rest.first_chunk())
        .copied()
        .ok_or_else(|| ReadError::Failed("the drive's answer is too short".to_owned()))
}

pub(super) fn read(probe: &dyn Probe, drive: u32) -> Read<Wear> {
    let mut query = query(&[
        DEVICE_PROTOCOL_SPECIFIC,
        0,
        NVME,
        LOG_PAGE,
        HEALTH_LOG,
        0,
        PROTOCOL_DATA as u32,
        LOG_LENGTH as u32,
        0,
        0,
        0,
        0,
    ]);
    query.resize(query.len() + LOG_LENGTH, 0);
    let answer = probe.drive_property(drive, &query, 8 + PROTOCOL_DATA + LOG_LENGTH)?;
    // Version and size come first, then the protocol data, which says where
    // the log starts.
    let offset = u32::from_le_bytes(number(&answer, 8 + 16)?) as usize;
    let length = u32::from_le_bytes(number(&answer, 8 + 20)?) as usize;
    let log = answer.get(offset.saturating_add(8)..).unwrap_or_default();
    if length < LOG_LENGTH || log.len() < LOG_LENGTH {
        return Err(ReadError::Unsupported);
    }
    parse(log)
}

/// Offsets from the NVMe base specification, "SMART / Health Information".
fn parse(log: &[u8]) -> Read<Wear> {
    let large = |at| -> Read<u64> {
        Ok(u64::try_from(u128::from_le_bytes(number(log, at)?)).unwrap_or(u64::MAX))
    };
    let spare = number::<1>(log, 3)?[0];
    let spare_limit = number::<1>(log, 4)?[0];
    let hours_on = large(128)?;
    let written_bytes = large(48)?.saturating_mul(512_000);
    // Some virtual drives fill in little or nothing. No real drive has no spare
    // blocks, no limit for them, and has never been on or written to.
    if spare == 0 && spare_limit == 0 && hours_on == 0 && written_bytes == 0 {
        return Err(ReadError::Unsupported);
    }
    Ok(Wear {
        warnings: number::<1>(log, 0)?[0],
        spare,
        spare_limit,
        used: number::<1>(log, 5)?[0],
        // Counted in thousands of 512-byte blocks.
        written_bytes,
        hours_on,
        media_errors: large(160)?,
    })
}

/// In degrees Celsius. `None` if the drive has no sensor.
pub(super) fn temperature(probe: &dyn Probe, drive: u32) -> Read<Option<i16>> {
    const HEADER: usize = 24;
    const SENSOR: usize = 16;
    const NOT_REPORTED: i16 = i16::MIN;
    let mut query = query(&[DEVICE_TEMPERATURE, 0]);
    query.resize(12, 0);
    let answer = probe.drive_property(drive, &query, HEADER + 8 * SENSOR)?;
    if u16::from_le_bytes(number(&answer, 12)?) == 0 {
        return Ok(None);
    }
    let degrees = i16::from_le_bytes(number(&answer, HEADER + 2)?);
    // Drives without a sensor often say 0.
    Ok((degrees != NOT_REPORTED && degrees != 0).then_some(degrees))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::probe::fake::Fake;

    /// The answer of a healthy drive, with some bytes of its log changed.
    pub(crate) fn answer(changes: &[(usize, u8)]) -> Vec<u8> {
        let mut log = vec![0u8; LOG_LENGTH];
        log[1..3].copy_from_slice(&311u16.to_le_bytes());
        log[3] = 100;
        log[4] = 10;
        log[5] = 3;
        log[48..52].copy_from_slice(&20_000_000u32.to_le_bytes());
        log[128..130].copy_from_slice(&4200u16.to_le_bytes());
        for (at, byte) in changes {
            log[*at] = *byte;
        }
        let head = [48, 560, NVME, LOG_PAGE, HEALTH_LOG, 0, 40, 512, 0, 0, 0, 0];
        [query(&head), log].concat()
    }

    fn sensor(degrees: i16) -> Vec<u8> {
        let mut answer = vec![0u8; 40];
        answer[12] = 1;
        answer[26..28].copy_from_slice(&degrees.to_le_bytes());
        answer
    }

    #[test]
    fn the_log_is_read() {
        let pc = Fake::default().drive_answer(0, DEVICE_PROTOCOL_SPECIFIC, answer(&[]));
        let wear = read(&pc, 0).unwrap();
        assert_eq!((wear.used, wear.spare, wear.spare_limit), (3, 100, 10));
        assert_eq!((wear.hours_on, wear.media_errors), (4200, 0));
        assert_eq!(wear.written_bytes, 10_240_000_000_000);
        assert_eq!(wear.health(), Health::Good);
        assert_eq!(read(&pc, 1), Err(ReadError::Unsupported));
    }

    #[test]
    fn worn_and_failing_drives_are_told_apart() {
        let health = |changes: &[(usize, u8)]| {
            let pc = Fake::default().drive_answer(0, DEVICE_PROTOCOL_SPECIFIC, answer(changes));
            read(&pc, 0).unwrap().health()
        };
        assert_eq!(health(&[(5, 89)]), Health::Good);
        assert_eq!(health(&[(5, 104)]), Health::Watch);
        assert_eq!(health(&[(0, 0b10)]), Health::Watch);
        assert_eq!(health(&[(160, 1)]), Health::Watch);
        assert_eq!(health(&[(3, 9)]), Health::ReplaceSoon);
        assert_eq!(health(&[(0, 0b1000)]), Health::ReplaceSoon);
    }

    #[test]
    fn a_log_with_only_a_temperature_is_no_log() {
        // What a virtual drive on a Windows test machine answered.
        let blank = [3, 4, 5, 48, 49, 50, 51, 128, 129].map(|at| (at, 0));
        let pc = Fake::default().drive_answer(0, DEVICE_PROTOCOL_SPECIFIC, answer(&blank));
        assert_eq!(read(&pc, 0), Err(ReadError::Unsupported));
        // A drive that really has used up its spare blocks still says so.
        let pc = Fake::default().drive_answer(0, DEVICE_PROTOCOL_SPECIFIC, answer(&[(3, 0)]));
        assert_eq!(read(&pc, 0).unwrap().health(), Health::ReplaceSoon);
    }

    #[test]
    fn answers_without_a_log_are_not_a_healthy_drive() {
        let whole = answer(&[]);
        for answer in [&whole[..100], &whole[..20], &[], &[&whole[..48], &[0; 512][..]].concat()] {
            let pc = Fake::default().drive_answer(0, DEVICE_PROTOCOL_SPECIFIC, answer.to_vec());
            assert!(read(&pc, 0).is_err(), "{} bytes", answer.len());
        }
    }

    #[test]
    fn a_drive_without_a_sensor_has_no_temperature() {
        let read = |answer| {
            temperature(&Fake::default().drive_answer(0, DEVICE_TEMPERATURE, answer), 0).unwrap()
        };
        assert_eq!(read(sensor(41)), Some(41));
        assert_eq!(read(sensor(i16::MIN)), None);
        assert_eq!(read(vec![0; 40]), None);
    }
}
