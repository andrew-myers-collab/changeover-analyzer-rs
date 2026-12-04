//! Date-time input: YYYY-MM-DDTHH:MM[:SS], local time, no time zone.
//! The error texts are the texts that the original tool gives.

const DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i64, m: i64) -> i64 {
    if m == 2 && is_leap(y) {
        29
    } else {
        DAYS[(m - 1) as usize]
    }
}

/// Days from 1970-01-01 to the given civil date (proleptic Gregorian).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn to_seconds(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> i64 {
    days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + s
}

/// True when the text has the shape dddd-dd-ddTdd:dd or dddd-dd-ddTdd:dd:dd.
fn shape_ok(b: &[u8]) -> bool {
    if b.len() != 16 && b.len() != 19 {
        return false;
    }
    let mut pattern = String::from("dddd-dd-ddTdd:dd");
    if b.len() == 19 {
        pattern.push_str(":dd");
    }
    for (c, p) in b.iter().zip(pattern.bytes()) {
        let ok = if p == b'd' { c.is_ascii_digit() } else { *c == p };
        if !ok {
            return false;
        }
    }
    true
}

/// Parse one date-time. Return seconds from 1970-01-01, or the error text.
pub fn parse_dt(text: &str) -> Result<i64, String> {
    let t = text.trim();
    let b = t.as_bytes();
    if !shape_ok(b) {
        return Err(format!("bad date-time '{}'", t));
    }
    let full = b.len() == 19;
    let fmt = if full { "%Y-%m-%dT%H:%M:%S" } else { "%Y-%m-%dT%H:%M" };
    let two = |at: usize| -> i64 { ((b[at] - b'0') as i64) * 10 + ((b[at + 1] - b'0') as i64) };
    let year = two(0) * 100 + two(2);
    let month = two(5);
    let day = two(8);
    let hour = two(11);
    let minute = two(14);
    let second = if full { two(17) } else { 0 };
    // Field values that the format cannot match.
    if month < 1 || month > 12 || day < 1 || day > 31 || hour > 23 || (full && minute > 59) {
        return Err(format!("time data '{}' does not match format '{}'", t, fmt));
    }
    // The format matches one digit only; the last digit stays.
    if !full && minute > 59 {
        return Err(format!("unconverted data remains: {}", minute % 10));
    }
    if full && second > 61 {
        return Err(format!("unconverted data remains: {}", second % 10));
    }
    if year < 1 {
        return Err(format!("year must be in 1..9999, not {}", year));
    }
    let dim = days_in_month(year, month);
    if day > dim {
        return Err(format!(
            "day {} must be in range 1..{} for month {} in year {}",
            day, dim, month, year
        ));
    }
    if second > 59 {
        return Err(format!("second must be in 0..59, not {}", second));
    }
    Ok(to_seconds(year, month, day, hour, minute, second))
}

/// One or two digits. The day can also be a space and one digit.
fn small_number(s: &str, space_ok: bool) -> Option<i64> {
    let body = if space_ok && s.len() == 2 && s.starts_with(' ') { &s[1..] } else { s };
    if body.is_empty() || body.len() > 2 || !body.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    body.parse::<i64>().ok()
}

/// Parse the --split date YYYY-MM-DD. Return midnight in seconds.
pub fn parse_split(text: &str) -> Option<i64> {
    let parts: Vec<&str> = text.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    if parts[0].len() != 4 || !parts[0].bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let year = parts[0].parse::<i64>().ok()?;
    let month = small_number(parts[1], false)?;
    let day = small_number(parts[2], true)?;
    if year < 1 || month < 1 || month > 12 || day < 1 || day > 31 {
        return None;
    }
    if day > days_in_month(year, month) {
        return None;
    }
    Some(to_seconds(year, month, day, 0, 0, 0))
}
