//! Makes sense of what Windows' tools answer. Plain functions, so that they are
//! tested on every system.

use time::{Date, Month, Time, UtcOffset};

/// A time as WMI writes it, such as `20261222101500.000000+060`, in seconds
/// since 1970. The last part is how many minutes the clock is ahead of UTC.
pub(crate) fn wmi_time(text: &str) -> Option<i64> {
    let digits = |from: usize, length: usize| text.get(from..from + length)?.parse::<u16>().ok();
    let date = Date::from_calendar_date(
        i32::from(digits(0, 4)?),
        Month::try_from(u8::try_from(digits(4, 2)?).ok()?).ok()?,
        u8::try_from(digits(6, 2)?).ok()?,
    )
    .ok()?;
    let small = |from| u8::try_from(digits(from, 2)?).ok();
    let time = Time::from_hms(small(8)?, small(10)?, small(12)?).ok()?;
    let sign = match text.get(21..22)? {
        "+" => 1,
        "-" => -1,
        _ => return None,
    };
    let minutes = sign * i32::from(digits(22, 3)?);
    let offset = UtcOffset::from_whole_seconds(minutes.checked_mul(60)?).ok()?;
    Some(date.with_time(time).assume_offset(offset).unix_timestamp())
}

/// How far DISM is, from 0 to 1, from the last bar it drew, such as
/// `[=====          25.0%          ]`.
pub(crate) fn percent(output: &str) -> Option<f64> {
    let before = &output[..output.rfind('%')?];
    let start = before.rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |at| at + 1);
    let percent: f64 = before.get(start..)?.parse().ok()?;
    (0.0..=100.0).contains(&percent).then_some(percent / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wmi_times_keep_their_offset() {
        let utc = wmi_time("20261222101500.000000+000").unwrap();
        assert_eq!(wmi_time("20261222111500.000000+060"), Some(utc));
        assert_eq!(wmi_time("20261222051500.000000-300"), Some(utc));
        assert_eq!(wmi_time("19700101000000.000000+000"), Some(0));
        for broken in ["", "2026", "20261322101500.000000+000", "20261222101500.000000 000"] {
            assert_eq!(wmi_time(broken), None, "{broken}");
        }
    }

    #[test]
    fn progress_is_read_from_the_last_bar() {
        assert_eq!(percent("Image Version: 10.0.26100.1\n"), None);
        assert_eq!(percent("[== 3.8%  ]\r[======   25.0%   ]"), Some(0.25));
        assert_eq!(percent("[=====100.0%=====]"), Some(1.0));
        assert_eq!(percent("%"), None);
        assert_eq!(percent("900%"), None);
    }
}
