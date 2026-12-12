use chrono::{DateTime, Duration, Utc};

pub fn is_due(last: Option<DateTime<Utc>>, interval_minutes: u32, now: DateTime<Utc>) -> bool {
    let last = match last {
        Some(last) => last,
        None => return true,
    };

    let interval = Duration::minutes(i64::from(interval_minutes));
    now >= last + interval
}

pub fn next_run(
    last: Option<DateTime<Utc>>,
    interval_minutes: u32,
    now: DateTime<Utc>,
) -> DateTime<Utc> {
    let last = match last {
        Some(last) => last,
        None => return now,
    };

    let interval = Duration::minutes(i64::from(interval_minutes));
    last + interval
}

pub fn parse_timestamp(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|parsed| parsed.with_timezone(&Utc))
}

pub fn now() -> DateTime<Utc> {
    Utc::now()
}

pub fn format_local(timestamp: &DateTime<Utc>) -> String {
    timestamp
        .with_timezone(&chrono::Local)
        .format("%d/%m/%Y %H:%M")
        .to_string()
}

pub fn humanize_minutes(minutes: u32) -> String {
    if minutes < 60 {
        return format!("{minutes} minutos");
    }

    let hours = minutes / 60;
    if hours < 24 {
        return format!("{hours} horas");
    }

    let days = hours / 24;
    format!("{days} dias")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(minutes_ago: i64) -> DateTime<Utc> {
        Utc::now() - Duration::minutes(minutes_ago)
    }

    #[test]
    fn first_run_is_due() {
        assert!(is_due(None, 60, Utc::now()));
    }

    #[test]
    fn recent_run_is_not_due() {
        let now = Utc::now();
        assert!(!is_due(Some(stamp(10)), 60, now));
    }

    #[test]
    fn old_run_is_due() {
        let now = Utc::now();
        assert!(is_due(Some(stamp(61)), 60, now));
    }

    #[test]
    fn next_run_adds_interval() {
        let last = stamp(30);
        let next = next_run(Some(last), 120, Utc::now());
        assert!(next > last);
    }

    #[test]
    fn humanizes_intervals() {
        assert_eq!(humanize_minutes(30), "30 minutos");
        assert_eq!(humanize_minutes(120), "2 horas");
        assert_eq!(humanize_minutes(2880), "2 dias");
    }

    #[test]
    fn parses_rfc3339() {
        assert!(parse_timestamp("2026-01-02T03:04:05Z").is_some());
        assert!(parse_timestamp("texto").is_none());
    }
}
