//! A calendar as an iCalendar file (RFC 5545), as the web's "Export" gives it, for
//! other calendar programs.
//!
//! A series is written once, with its repeat rule; an occurrence changed on its own is
//! written beside it (same UID, `RECURRENCE-ID`); a cancelled occurrence becomes an
//! `EXDATE` of its series.

use std::collections::HashMap;
use std::fmt::Write as _;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;

use crate::model::{Event, EventDateTime, EventStatus};
use crate::text::plain_text;

/// The whole file for the events of one calendar named `name`. `now` is the stamp
/// every event carries (`DTSTAMP`).
pub fn export(name: &str, events: &[Event], now: DateTime<Utc>) -> String {
    let mut out = String::new();
    line(&mut out, "BEGIN:VCALENDAR");
    line(&mut out, "VERSION:2.0");
    line(&mut out, "PRODID:-//gcal-client//EN");
    line(&mut out, "CALSCALE:GREGORIAN");
    line(&mut out, &format!("X-WR-CALNAME:{}", escape(name)));

    // Cancelled occurrences, by the series they belong to.
    let mut cancelled: HashMap<&str, Vec<&EventDateTime>> = HashMap::new();
    for event in events {
        if event.status == EventStatus::Cancelled
            && let (Some(series), Some(original)) = (
                event.recurring_event_id.as_deref(),
                &event.original_start_time,
            )
        {
            cancelled.entry(series).or_default().push(original);
        }
    }
    let uid_of = |event: &Event| {
        event
            .ical_uid
            .clone()
            .unwrap_or_else(|| format!("{}@gcal-client", event.id))
    };
    let uids: HashMap<&str, String> = events.iter().map(|e| (e.id.as_str(), uid_of(e))).collect();

    for event in events {
        if event.status == EventStatus::Cancelled {
            continue;
        }
        let (Some(start), Some(end)) = (&event.start, &event.end) else {
            continue;
        };
        line(&mut out, "BEGIN:VEVENT");
        // An occurrence shares its series' UID.
        let uid = event
            .recurring_event_id
            .as_deref()
            .and_then(|series| uids.get(series).cloned())
            .unwrap_or_else(|| uid_of(event));
        line(&mut out, &format!("UID:{}", escape(&uid)));
        line(
            &mut out,
            &format!("DTSTAMP:{}", now.format("%Y%m%dT%H%M%SZ")),
        );
        line(&mut out, &format!("DTSTART{}", when(start)));
        line(&mut out, &format!("DTEND{}", when(end)));
        if let Some(original) = &event.original_start_time {
            line(&mut out, &format!("RECURRENCE-ID{}", when(original)));
        }
        // Google's lines are iCalendar already; only the repeat properties are taken,
        // and none with a line break, which could add properties or whole events
        // (the event may come from a stranger's calendar).
        for rule in event.recurrence.iter().filter(|rule| is_repeat_line(rule)) {
            line(&mut out, rule);
        }
        if let Some(gone) = cancelled.get(event.id.as_str()) {
            for original in gone {
                line(&mut out, &format!("EXDATE{}", when(original)));
            }
        }
        if let Some(summary) = &event.summary {
            line(&mut out, &format!("SUMMARY:{}", escape(summary)));
        }
        if let Some(location) = &event.location {
            line(&mut out, &format!("LOCATION:{}", escape(location)));
        }
        if let Some(description) = &event.description {
            line(
                &mut out,
                &format!("DESCRIPTION:{}", escape(&plain_text(description))),
            );
        }
        if event.status == EventStatus::Tentative {
            line(&mut out, "STATUS:TENTATIVE");
        }
        line(&mut out, "END:VEVENT");
    }
    line(&mut out, "END:VCALENDAR");
    out
}

/// Whether `text` is one repeat property (RRULE, EXRULE, RDATE, EXDATE) and nothing
/// more.
fn is_repeat_line(text: &str) -> bool {
    let name = text.split([':', ';']).next().unwrap_or("");
    matches!(
        name.to_ascii_uppercase().as_str(),
        "RRULE" | "EXRULE" | "RDATE" | "EXDATE"
    ) && text.contains(':')
        && !text.chars().any(char::is_control)
}

/// A start or end as a property's parameters and value: `;VALUE=DATE:20261224`,
/// `;TZID=Europe/Prague:20261222T090000` (when Google named a zone it knows, so that
/// a series keeps its time across a clock change), else `:20261222T080000Z`.
fn when(at: &EventDateTime) -> String {
    if let (None, Some(date)) = (at.date_time, at.date) {
        return format!(";VALUE=DATE:{}", date.format("%Y%m%d"));
    }
    let Some(instant) = at.date_time else {
        return String::new();
    };
    match at
        .time_zone
        .as_deref()
        .and_then(|name| name.parse::<Tz>().ok())
    {
        Some(zone) => format!(
            ";TZID={}:{}",
            zone.name(),
            instant.with_timezone(&zone).format("%Y%m%dT%H%M%S")
        ),
        None => format!(":{}", instant.format("%Y%m%dT%H%M%SZ")),
    }
}

/// Text as a property value: backslash, semicolon, comma and line breaks escaped.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Adds one content line, folded so that no line is longer than 75 octets (never in
/// the middle of a character), with CRLF endings as the standard asks.
fn line(out: &mut String, content: &str) {
    let mut used = 0;
    for c in content.chars() {
        if used + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(c);
        used += c.len_utf8();
    }
    let _ = write!(out, "\r\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> EventDateTime {
        EventDateTime {
            date_time: Some(text.parse().unwrap()),
            ..Default::default()
        }
    }

    fn now() -> DateTime<Utc> {
        "2026-12-22T10:00:00Z".parse().unwrap()
    }

    #[test]
    fn a_plain_and_an_all_day_event() {
        let events = [
            Event {
                id: "a".into(),
                ical_uid: Some("a@google.com".into()),
                summary: Some("Lunch, with; Giulia".into()),
                location: Some("Canteen".into()),
                start: Some(at("2026-12-22T11:30:00Z")),
                end: Some(at("2026-12-22T12:30:00Z")),
                ..Event::default()
            },
            Event {
                id: "b".into(),
                summary: Some("Holiday".into()),
                start: Some(EventDateTime {
                    date: Some("2026-12-24".parse().unwrap()),
                    ..Default::default()
                }),
                end: Some(EventDateTime {
                    date: Some("2026-12-25".parse().unwrap()),
                    ..Default::default()
                }),
                ..Event::default()
            },
        ];
        let text = export("Work", &events, now());
        assert!(text.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n"));
        assert!(text.ends_with("END:VCALENDAR\r\n"));
        assert!(text.contains("X-WR-CALNAME:Work\r\n"));
        assert!(text.contains("UID:a@google.com\r\n"));
        assert!(text.contains("DTSTART:20261222T113000Z\r\nDTEND:20261222T123000Z\r\n"));
        assert!(text.contains("SUMMARY:Lunch\\, with\\; Giulia\r\n"));
        assert!(text.contains("UID:b@gcal-client\r\n"));
        assert!(text.contains("DTSTART;VALUE=DATE:20261224\r\nDTEND;VALUE=DATE:20261225\r\n"));
    }

    #[test]
    fn a_series_with_a_changed_and_a_cancelled_occurrence() {
        let zoned = |text: &str| EventDateTime {
            time_zone: Some("Europe/Prague".into()),
            ..at(text)
        };
        let events = [
            Event {
                id: "s".into(),
                ical_uid: Some("s@google.com".into()),
                summary: Some("Stand-up".into()),
                start: Some(zoned("2026-12-21T08:00:00Z")),
                end: Some(zoned("2026-12-21T08:30:00Z")),
                recurrence: vec!["RRULE:FREQ=DAILY".into()],
                ..Event::default()
            },
            Event {
                id: "s_1".into(),
                recurring_event_id: Some("s".into()),
                original_start_time: Some(zoned("2026-12-22T08:00:00Z")),
                start: Some(zoned("2026-12-22T09:00:00Z")),
                end: Some(zoned("2026-12-22T09:30:00Z")),
                summary: Some("Stand-up (late)".into()),
                ..Event::default()
            },
            Event {
                id: "s_2".into(),
                status: EventStatus::Cancelled,
                recurring_event_id: Some("s".into()),
                original_start_time: Some(zoned("2026-12-23T08:00:00Z")),
                ..Event::default()
            },
        ];
        let text = export("Team", &events, now());
        assert!(text.contains("DTSTART;TZID=Europe/Prague:20261221T090000\r\n"));
        assert!(text.contains("RRULE:FREQ=DAILY\r\n"));
        assert!(text.contains("EXDATE;TZID=Europe/Prague:20261223T090000\r\n"));
        assert!(text.contains("RECURRENCE-ID;TZID=Europe/Prague:20261222T090000\r\n"));
        // Two VEVENTs, both with the series' UID; the cancelled one is no VEVENT.
        assert_eq!(text.matches("BEGIN:VEVENT").count(), 2);
        assert_eq!(text.matches("UID:s@google.com").count(), 2);
    }

    #[test]
    fn long_lines_are_folded_between_characters() {
        let mut out = String::new();
        line(&mut out, &format!("SUMMARY:{}", "ž".repeat(60)));
        for part in out.split("\r\n") {
            assert!(part.len() <= 75, "{} octets", part.len());
        }
        let unfolded = out.replace("\r\n ", "");
        assert_eq!(unfolded, format!("SUMMARY:{}\r\n", "ž".repeat(60)));
    }

    #[test]
    fn only_plain_repeat_lines_are_written() {
        assert!(is_repeat_line("RRULE:FREQ=WEEKLY;BYDAY=MO"));
        assert!(is_repeat_line("EXDATE;TZID=Europe/Prague:20261223T090000"));
        assert!(!is_repeat_line(
            "RRULE:FREQ=DAILY\r\nEND:VEVENT\r\nBEGIN:VEVENT"
        ));
        assert!(!is_repeat_line("ATTACH:https://example.com/x"));
        assert!(!is_repeat_line("RRULE"));
        let event = Event {
            id: "x".into(),
            start: Some(at("2026-12-21T08:00:00Z")),
            end: Some(at("2026-12-21T08:30:00Z")),
            recurrence: vec!["RRULE:FREQ=DAILY\nSUMMARY:injected".into()],
            ..Event::default()
        };
        let text = export("x", &[event], now());
        assert!(!text.contains("injected"));
    }

    #[test]
    fn line_breaks_and_backslashes_are_escaped() {
        assert_eq!(escape("a\\b\r\nc"), "a\\\\b\\nc");
    }
}
