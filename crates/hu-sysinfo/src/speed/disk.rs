//! Drive speed, measured on one temporary file.
//!
//! The file can't be left behind. On Windows it's opened so that Windows
//! deletes it as soon as it's closed, even if Hüter is killed. On Linux it
//! loses its name right after it's made.

use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use super::{DiskResult, Length, Sequence, Stopped, check, median};
use crate::drives::{Drive, Health, Volume};

/// Reads and writes must be this big and start at multiples of it, because
/// they go around Windows' cache.
const PAGE: usize = 4096;
const BLOCK: usize = 1 << 20;

/// Why a drive wasn't tested.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, thiserror::Error)]
#[serde(rename_all = "kebab-case")]
pub enum NotTested {
    #[error("less than 5% of the drive is free")]
    TooFull,
    #[error("Hüter can't confirm that the drive is healthy")]
    NotKnownHealthy,
}

/// Whether testing is safe for this drive. A worn drive shouldn't be written
/// to without need, and a full one has no room for the file.
pub fn may_test(drive: &Drive, volume: &Volume, length: &Length) -> Result<(), NotTested> {
    if drive.health != Health::Good {
        return Err(NotTested::NotKnownHealthy);
    }
    let left = volume.free.saturating_sub(length.disk_file);
    if (left as f64) < volume.bytes as f64 * 0.05 {
        return Err(NotTested::TooFull);
    }
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum DiskError {
    #[error(transparent)]
    Stopped(#[from] Stopped),
    #[error("the drive gave an error: {0}")]
    Io(#[from] io::Error),
}

/// Tests the drive that holds `folder`. The folder must exist and be writable.
pub fn measure(
    volume: &str,
    folder: &Path,
    length: &Length,
    stop: &AtomicBool,
) -> Result<DiskResult, DiskError> {
    let file = open_temporary(folder)?;
    // Whole blocks, and at least one.
    let blocks = (length.disk_file / BLOCK as u64).max(1);
    let mut memory = vec![0; BLOCK + PAGE];
    let aligned = memory.as_ptr().align_offset(PAGE);
    let block = &mut memory[aligned..aligned + BLOCK];
    fill(block);

    // The whole file is written once in any case, so that the reads below
    // find real data.
    let write = over_time(length.disk, Some(blocks), stop, |index| {
        write_at(&file, block, index % blocks * BLOCK as u64)
    })?;
    file.sync_data()?;
    let read = over_time(length.disk, None, stop, |index| {
        read_at(&file, block, index % blocks * BLOCK as u64)
    })?;
    let pages = blocks * (BLOCK / PAGE) as u64;
    let mut sequence = Sequence(1);
    let random_reads = over_time(length.disk, None, stop, |_| {
        read_at(&file, &mut block[..PAGE], sequence.below(pages) * PAGE as u64)
    })?;
    let random_writes = over_time(length.disk, None, stop, |_| {
        write_at(&file, &block[..PAGE], sequence.below(pages) * PAGE as u64)
    })?;
    Ok(DiskResult {
        volume: volume.to_owned(),
        read_mb_per_s: read * BLOCK as f64 / 1e6,
        write_mb_per_s: write * BLOCK as f64 / 1e6,
        random_reads_per_s: random_reads,
        random_writes_per_s: random_writes,
    })
}

/// Repeats `step` for `length`, and at least `least` times. Returns steps per
/// second: the median over ten parts, so one pause doesn't spoil the result.
fn over_time(
    length: Duration,
    least: Option<u64>,
    stop: &AtomicBool,
    mut step: impl FnMut(u64) -> io::Result<()>,
) -> Result<f64, DiskError> {
    let start = Instant::now();
    let part = length / 10;
    let mut speeds = Vec::new();
    let (mut part_start, mut part_steps) = (start, 0u64);
    let mut steps = 0;
    while start.elapsed() < length || steps < least.unwrap_or(1) {
        check(stop)?;
        step(steps)?;
        steps += 1;
        part_steps += 1;
        let elapsed = part_start.elapsed();
        if elapsed >= part && !elapsed.is_zero() {
            speeds.push(part_steps as f64 / elapsed.as_secs_f64());
            (part_start, part_steps) = (Instant::now(), 0);
        }
    }
    if speeds.is_empty() {
        speeds.push(steps as f64 / start.elapsed().as_secs_f64().max(1e-9));
    }
    Ok(median(speeds))
}

/// Some drives squeeze repeating data, so the test writes data that can't be.
fn fill(block: &mut [u8]) {
    let mut sequence = Sequence(42);
    for part in block.chunks_exact_mut(8) {
        part.copy_from_slice(&sequence.next().to_le_bytes());
    }
}

fn file_name() -> String {
    format!("hueter-speed-test-{}.tmp", std::process::id())
}

#[cfg(windows)]
fn open_temporary(folder: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_TEMPORARY, FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_NO_BUFFERING,
        FILE_FLAG_WRITE_THROUGH,
    };
    File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .attributes(FILE_ATTRIBUTE_TEMPORARY.0)
        .custom_flags(
            (FILE_FLAG_DELETE_ON_CLOSE | FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH).0,
        )
        .open(folder.join(file_name()))
}

#[cfg(unix)]
fn open_temporary(folder: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let path = folder.join(file_name());
    let open = |flags: i32| {
        File::options().read(true).write(true).create_new(true).custom_flags(flags).open(&path)
    };
    #[cfg(target_os = "linux")]
    let file = open(rustix::fs::OFlags::DIRECT.bits() as i32).or_else(|error| {
        // Memory-backed file systems have no cache to go around.
        if error.kind() == io::ErrorKind::InvalidInput {
            let _ = std::fs::remove_file(&path);
            open(0)
        } else {
            Err(error)
        }
    })?;
    #[cfg(not(target_os = "linux"))]
    let file = open(0)?;
    std::fs::remove_file(&path)?;
    Ok(file)
}

#[cfg(windows)]
fn read_at(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    whole(file.seek_read(buffer, offset)?, buffer.len())
}

#[cfg(windows)]
fn write_at(file: &File, buffer: &[u8], offset: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    whole(file.seek_write(buffer, offset)?, buffer.len())
}

#[cfg(unix)]
fn read_at(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    whole(file.read_at(buffer, offset)?, buffer.len())
}

#[cfg(unix)]
fn write_at(file: &File, buffer: &[u8], offset: u64) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    whole(file.write_at(buffer, offset)?, buffer.len())
}

/// A short read or write would count as a fast one.
fn whole(done: usize, wanted: usize) -> io::Result<()> {
    if done == wanted { Ok(()) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drives::Kind;
    use std::sync::atomic::Ordering;

    const SHORT: Length = Length {
        cpu: Duration::ZERO,
        memory: Duration::ZERO,
        disk: Duration::from_millis(50),
        disk_file: 4 << 20,
    };

    #[test]
    fn a_short_run_gives_a_result_and_leaves_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let result = measure("C:", folder.path(), &SHORT, &AtomicBool::new(false)).unwrap();
        for speed in [
            result.read_mb_per_s,
            result.write_mb_per_s,
            result.random_reads_per_s,
            result.random_writes_per_s,
        ] {
            assert!(speed > 0.0 && speed.is_finite());
        }
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn stopping_midway_leaves_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let endless = Length { disk: Duration::from_secs(600), ..SHORT };
        std::thread::scope(|scope| {
            let test = scope.spawn(|| measure("C:", folder.path(), &endless, &stop));
            std::thread::sleep(Duration::from_millis(300));
            stop.store(true, Ordering::Relaxed);
            assert!(matches!(test.join().unwrap(), Err(DiskError::Stopped(_))));
        });
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn an_error_ends_the_test() {
        let missing = Path::new("/no/such/folder");
        let result = measure("C:", missing, &SHORT, &AtomicBool::new(false));
        assert!(matches!(result, Err(DiskError::Io(_))));
    }

    #[test]
    fn full_and_doubtful_drives_are_left_alone() {
        let volume = |free| Volume { letter: 'C', bytes: 100 << 30, free };
        let drive = |health| Drive {
            number: 0,
            id: String::new(),
            temperature: None,
            wear: None,
            name: "Drive".to_owned(),
            kind: Kind::NvmeSsd,
            bytes: 100 << 30,
            health,
            volumes: Vec::new(),
        };
        let length = Length::NORMAL;
        assert_eq!(may_test(&drive(Health::Good), &volume(50 << 30), &length), Ok(()));
        // 5.5 GB is over 5%, but not once the 1 GB file is there.
        assert_eq!(
            may_test(&drive(Health::Good), &volume((11 << 30) / 2), &length),
            Err(NotTested::TooFull)
        );
        for health in [Health::NotShared, Health::Watch, Health::ReplaceSoon] {
            assert_eq!(
                may_test(&drive(health), &volume(50 << 30), &length),
                Err(NotTested::NotKnownHealthy)
            );
        }
    }
}
