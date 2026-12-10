//! Date values in JSON-LD (#167): ISO 8601 syntax, a time and zone where Google expects
//! them (errors, as Google reports such values as invalid), real calendar days and a sensible
//! order. Walks every object of a block, so entities
//! nested in `@graph`, `mainEntity`, `author` and the like are covered as well.

use serde_json::Value;

use crate::report::{Finding, Location, Severity};

/// Properties that hold a date or date-time under any type; their syntax is always checked.
const DATE_PROPERTIES: &[&str] = &[
    "datePublished",
    "dateModified",
    "dateCreated",
    "dateIssued",
    "datePosted",
    "dateDeleted",
    "uploadDate",
    "startDate",
    "endDate",
    "foundingDate",
    "dissolutionDate",
    "birthDate",
    "deathDate",
    "priceValidUntil",
    "validFrom",
    "validThrough",
    "expires",
    "coverageStartTime",
    "coverageEndTime",
];

/// Types and the properties for which Google expects a full date-time with time and zone.
const DATE_TIME_EXPECTED: &[(&[&str], &[&str])] = &[
    (
        &[
            "Article",
            "NewsArticle",
            "BlogPosting",
            "TechArticle",
            "ScholarlyArticle",
            "LiveBlogPosting",
            "DiscussionForumPosting",
            "SocialMediaPosting",
            "ProfilePage",
        ],
        &["datePublished", "dateModified", "dateCreated"],
    ),
    (
        &["LiveBlogPosting"],
        &["coverageStartTime", "coverageEndTime"],
    ),
    (&["VideoObject"], &["uploadDate"]),
    // `Event` is not listed: Google accepts a date alone for an all-day event. A time without
    // zone is still reported by `date-timezone-missing`.
    (&["BroadcastEvent"], &["startDate", "endDate"]),
];

/// A parsed ISO 8601 value. `time` and `zone` are `None` where the value has none.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Parsed {
    year: i32,
    month: Option<u32>,
    day: Option<u32>,
    time: Option<(u32, u32, u32)>,
    /// Offset from UTC in minutes.
    zone: Option<i32>,
}

impl Parsed {
    fn is_full_date(&self) -> bool {
        self.day.is_some()
    }

    /// Days since 1970-01-01 (missing month and day count as 1).
    fn days(&self) -> i64 {
        days_from_civil(self.year, self.month.unwrap_or(1), self.day.unwrap_or(1))
    }

    /// Seconds since the epoch in UTC; a missing zone counts as UTC.
    fn instant(&self) -> Option<i64> {
        let (h, m, s) = self.time?;
        Some(
            self.days() * 86_400 + i64::from(h) * 3600 + i64::from(m) * 60 + i64::from(s)
                - i64::from(self.zone.unwrap_or(0)) * 60,
        )
    }
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(if month <= 2 { year - 1 } else { year });
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(month) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        _ => 28,
    }
}

fn number(s: &str, len: usize) -> Option<u32> {
    (s.len() == len && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok())?
}

/// `YYYY`, `YYYY-MM`, `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM[:SS[.fff]]` with an optional zone
/// (`Z`, `±HH:MM`, `±HHMM`, `±HH`). `None` when the text is not such a value or names a
/// day, hour, minute or second that does not exist.
fn parse(text: &str) -> Option<Parsed> {
    let (date, rest) = match text.split_once('T') {
        Some((d, r)) => (d, Some(r)),
        None => (text, None),
    };
    let mut parts = date.split('-');
    let year = number(parts.next()?, 4)? as i32;
    let month = match parts.next() {
        None => None,
        Some(m) => Some(number(m, 2)?),
    };
    let day = match parts.next() {
        None => None,
        Some(d) => Some(number(d, 2)?),
    };
    if parts.next().is_some() || (day.is_some() && month.is_none()) {
        return None;
    }
    if month.is_some_and(|m| !(1..=12).contains(&m)) {
        return None;
    }
    if let (Some(m), Some(d)) = (month, day) {
        if d < 1 || d > days_in_month(year, m) {
            return None;
        }
    }
    let mut parsed = Parsed {
        year,
        month,
        day,
        time: None,
        zone: None,
    };
    let Some(rest) = rest else {
        return Some(parsed);
    };
    day?; // a time needs a full date
    let (clock, zone) = match rest.find(['Z', '+', '-']) {
        Some(i) => (&rest[..i], Some(&rest[i..])),
        None => (rest, None),
    };
    let mut c = clock.split(':');
    let hour = number(c.next()?, 2)?;
    let minute = number(c.next()?, 2)?;
    let second = match c.next() {
        None => 0,
        Some(s) => {
            let whole = s.split_once('.').map_or(s, |(w, f)| {
                if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
                    ""
                } else {
                    w
                }
            });
            number(whole, 2)?
        }
    };
    if c.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    parsed.time = Some((hour, minute, second));
    parsed.zone = match zone {
        None => None,
        Some("Z") => Some(0),
        Some(z) => {
            let sign = if z.starts_with('-') { -1 } else { 1 };
            let digits = &z[1..];
            let (h, m) = match digits.len() {
                2 => (number(digits, 2)?, 0),
                4 => (number(&digits[..2], 2)?, number(&digits[2..], 2)?),
                5 if digits.as_bytes()[2] == b':' => {
                    (number(&digits[..2], 2)?, number(&digits[3..], 2)?)
                }
                _ => return None,
            };
            if h > 23 || m > 59 {
                return None;
            }
            Some(sign * (h as i32 * 60 + m as i32))
        }
    };
    Some(parsed)
}

fn short_type(t: &str) -> &str {
    t.rsplit(['/', '#', ':']).next().unwrap_or(t)
}

fn types_of(object: &serde_json::Map<String, Value>) -> Vec<&str> {
    match object.get("@type") {
        Some(Value::String(t)) => vec![short_type(t)],
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(short_type)
            .collect(),
        _ => Vec::new(),
    }
}

/// Findings for every date value in `value` and the objects nested in it.
pub fn date_findings(value: &Value, at: &Location) -> Vec<Finding> {
    let mut findings = Vec::new();
    walk(value, at, &mut findings);
    findings
}

fn walk(value: &Value, at: &Location, findings: &mut Vec<Finding>) {
    match value {
        Value::Array(items) => items.iter().for_each(|v| walk(v, at, findings)),
        Value::Object(object) => {
            check_object(object, at, findings);
            for (key, v) in object {
                if key != "@context" {
                    walk(v, at, findings);
                }
            }
        }
        _ => {}
    }
}

fn check_object(
    object: &serde_json::Map<String, Value>,
    at: &Location,
    findings: &mut Vec<Finding>,
) {
    let types = types_of(object);
    let label = types.first().copied().unwrap_or("entity");
    let expects_date_time = |property: &str| {
        DATE_TIME_EXPECTED.iter().any(|(kinds, properties)| {
            properties.contains(&property) && types.iter().any(|t| kinds.contains(t))
        })
    };
    let mut parsed_of: Vec<(&str, Parsed)> = Vec::new();
    for property in DATE_PROPERTIES {
        let Some(Value::String(text)) = object.get(*property) else {
            continue;
        };
        let report = |rule: &str, severity: Severity, message: String, help: &str| {
            Finding::fail(rule, message)
                .with_severity(severity)
                .at(at.clone())
                .with_help(help.to_string())
        };
        let Some(parsed) = parse(text.trim()) else {
            findings.push(report(
                "structured-data/date-invalid",
                Severity::High,
                format!("JSON-LD {label} '{property}' is not a valid ISO 8601 date: '{text}'"),
                "Use YYYY-MM-DD or YYYY-MM-DDTHH:MM:SS±HH:MM with a day that exists",
            ));
            continue;
        };
        if expects_date_time(property) && parsed.time.is_none() {
            findings.push(report(
                "structured-data/date-time-missing",
                Severity::High,
                format!("JSON-LD {label} '{property}' has no time of day: '{text}'"),
                "Google expects a full ISO 8601 date-time with time zone, e.g. 2026-11-15T10:00:00+01:00",
            ));
        } else if parsed.time.is_some() && parsed.zone.is_none() {
            findings.push(report(
                "structured-data/date-timezone-missing",
                Severity::High,
                format!("JSON-LD {label} '{property}' has a time but no time zone: '{text}'"),
                "Append Z or an offset such as +01:00, e.g. 2026-11-15T10:00:00+01:00",
            ));
        }
        parsed_of.push((property, parsed));
    }
    for (earlier, later) in [("datePublished", "dateModified"), ("startDate", "endDate")] {
        let find = |name: &str| parsed_of.iter().find(|(p, _)| *p == name).map(|(_, v)| *v);
        let (Some(a), Some(b)) = (find(earlier), find(later)) else {
            continue;
        };
        let before = match (a.instant(), b.instant()) {
            (Some(x), Some(y)) if a.is_full_date() && b.is_full_date() => y < x,
            _ => b.days() < a.days(),
        };
        if before {
            findings.push(
                Finding::review(
                    "structured-data/date-order",
                    format!("JSON-LD {label} '{later}' is earlier than '{earlier}'"),
                )
                .with_severity(Severity::Medium)
                .at(at.clone())
                .with_help(format!("'{later}' must not be before '{earlier}'")),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dates_and_date_times() {
        assert!(parse("2026-11-15").is_some());
        assert!(parse("2026").is_some());
        assert!(parse("2026-11").is_some());
        assert!(parse("2026-11-15T10:00:00Z").is_some());
        assert!(parse("2026-11-15T10:00:00.123+01:00").is_some());
        assert!(parse("2026-11-15T10:00-0500").is_some());
        assert!(parse("2024-02-29").is_some());
        for bad in [
            "2026-02-30",
            "2026-13-01",
            "2025-02-29",
            "2026-11-15T24:00:00Z",
            "2026-11-15T10:61:00Z",
            "2026-11-15 10:00:00",
            "15.11.2026",
            "2026-11-15T10:00:00+25:00",
            "2026-11-15T10",
            "2026-11-15T10:00:00.Z",
            "tomorrow",
            "",
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn orders_by_instant_with_zones() {
        let a = parse("2026-11-15T10:00:00+02:00").unwrap();
        let b = parse("2026-11-15T09:00:00Z").unwrap();
        assert!(b.instant() > a.instant());
    }
}
