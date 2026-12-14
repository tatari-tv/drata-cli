//! The `--review-deadline-at` value parser. The spec types `reviewDeadlineAt`
//! `format: date-time`; a bare `YYYY-MM-DD` is expanded to midnight UTC
//! (`YYYY-MM-DDT00:00:00.000Z`), an RFC 3339 date-time passes through
//! unchanged, and anything else is a usage error (exit 2).

/// Parse a review deadline: `YYYY-MM-DD` (expanded to midnight UTC) or an
/// RFC 3339 date-time (returned as given). Pure.
pub fn review_deadline(value: &str) -> Result<String, String> {
    if is_date(value) {
        return Ok(format!("{value}T00:00:00.000Z"));
    }
    if is_date_time(value) {
        return Ok(value.to_string());
    }
    Err(format!(
        "`{value}` is neither a date (YYYY-MM-DD) nor an RFC 3339 date-time (e.g. 2026-12-31T00:00:00.000Z)"
    ))
}

/// `n` ASCII digits as a number, or `None`.
fn digits(s: &str, n: usize) -> Option<u32> {
    (s.len() == n && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// `YYYY-MM-DD` naming a real calendar day.
fn is_date(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let (Some(year), Some(month), Some(day)) = (digits(&s[0..4], 4), digits(&s[5..7], 2), digits(&s[8..10], 2)) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// RFC 3339 `date-time`: `full-date "T" HH:MM:SS [.fraction] (Z | +HH:MM | -HH:MM)`.
fn is_date_time(s: &str) -> bool {
    if s.len() < 20 || !s.is_char_boundary(10) || !is_date(&s[..10]) {
        return false;
    }
    let rest = &s[10..];
    let Some(rest) = rest.strip_prefix('T').or_else(|| rest.strip_prefix('t')) else {
        return false;
    };
    if rest.len() < 8 || !rest.is_char_boundary(8) || !is_time(&rest[..8]) {
        return false;
    }
    let mut rest = &rest[8..];
    if let Some(fraction) = rest.strip_prefix('.') {
        let len = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if len == 0 {
            return false;
        }
        rest = &fraction[len..];
    }
    match rest {
        "Z" | "z" => true,
        _ => {
            let Some(offset) = rest.strip_prefix('+').or_else(|| rest.strip_prefix('-')) else {
                return false;
            };
            let bytes = offset.as_bytes();
            bytes.len() == 5
                && bytes[2] == b':'
                && digits(&offset[0..2], 2).is_some_and(|h| h < 24)
                && digits(&offset[3..5], 2).is_some_and(|m| m < 60)
        }
    }
}

/// `HH:MM:SS` (a leap second, `:60`, allowed as RFC 3339 does).
fn is_time(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 8
        && bytes[2] == b':'
        && bytes[5] == b':'
        && digits(&s[0..2], 2).is_some_and(|h| h < 24)
        && digits(&s[3..5], 2).is_some_and(|m| m < 60)
        && digits(&s[6..8], 2).is_some_and(|sec| sec <= 60)
}

#[cfg(test)]
mod tests;
