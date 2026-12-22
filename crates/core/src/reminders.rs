//! When an event's on-screen notifications fall, as the web and the phone app give them.
//!
//! Google keeps the notifications of each event (or "the calendar's usual ones"); it
//! does not deliver on-screen ones to a desktop app. The app works out when they fall
//! and shows them itself while it runs.

use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;

use crate::model::{Event, EventTime, Reminder, ResponseStatus};

/// The longest a notification may come before its event, in Google's own limit (four
/// weeks). Events further ahead need not be looked at.
pub const MAX_MINUTES: i64 = 40_320;

/// Minutes before the start of `event` at which its on-screen notifications fall. The
/// calendar's usual ones (`calendar_defaults`) apply to timed events only, as at Google;
/// an all-day event has only those of its own. An invitation the account declined gets
/// none.
pub fn popup_minutes(event: &Event, calendar_defaults: &[Reminder]) -> Vec<i64> {
    let declined = event
        .attendees
        .iter()
        .any(|a| a.is_self && a.response_status == ResponseStatus::Declined);
    if declined {
        return Vec::new();
    }
    let own = event.reminders.as_ref();
    let list: &[Reminder] = match own {
        Some(reminders) if !reminders.use_default => &reminders.overrides,
        _ if event.is_all_day() => &[],
        _ => calendar_defaults,
    };
    let mut minutes: Vec<i64> = list
        .iter()
        .filter(|r| r.method.as_deref() == Some("popup"))
        .filter_map(|r| r.minutes)
        .filter(|m| (0..=MAX_MINUTES).contains(m))
        .collect();
    minutes.sort_unstable();
    minutes.dedup();
    minutes
}

/// The moments those notifications fall for an occurrence starting at `start`. An
/// all-day event counts from the start of its day in `zone`.
pub fn fire_times(start: EventTime, minutes: &[i64], zone: Tz) -> Vec<DateTime<Utc>> {
    let start = match start {
        EventTime::Timed(start) => start,
        EventTime::AllDay(day) => match day
            .and_time(chrono::NaiveTime::MIN)
            .and_local_timezone(zone)
            .earliest()
        {
            Some(local) => local.with_timezone(&Utc),
            None => return Vec::new(),
        },
    };
    minutes
        .iter()
        .map(|m| start - Duration::minutes(*m))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Attendee, EventDateTime, EventReminders};

    const ZONE: Tz = chrono_tz::Europe::Prague;

    fn popup(minutes: i64) -> Reminder {
        Reminder {
            method: Some("popup".into()),
            minutes: Some(minutes),
        }
    }

    fn timed() -> Event {
        Event {
            start: Some(EventDateTime {
                date_time: Some("2026-12-22T09:00:00Z".parse().unwrap()),
                ..Default::default()
            }),
            ..Event::default()
        }
    }

    #[test]
    fn a_timed_event_takes_the_calendars_usual_notifications_unless_it_has_its_own() {
        let defaults = [
            popup(10),
            Reminder {
                method: Some("email".into()),
                minutes: Some(30),
            },
        ];
        assert_eq!(popup_minutes(&timed(), &defaults), [10]);
        let usual = Event {
            reminders: Some(EventReminders {
                use_default: true,
                overrides: vec![],
            }),
            ..timed()
        };
        assert_eq!(popup_minutes(&usual, &defaults), [10]);
        let own = Event {
            reminders: Some(EventReminders {
                use_default: false,
                overrides: vec![popup(60), popup(5), popup(60)],
            }),
            ..timed()
        };
        assert_eq!(popup_minutes(&own, &defaults), [5, 60]);
        let none = Event {
            reminders: Some(EventReminders {
                use_default: false,
                overrides: vec![],
            }),
            ..timed()
        };
        assert!(popup_minutes(&none, &defaults).is_empty());
    }

    #[test]
    fn an_all_day_event_has_only_its_own_and_counts_from_local_midnight() {
        let all_day = Event {
            start: Some(EventDateTime {
                date: Some("2026-12-24".parse().unwrap()),
                ..Default::default()
            }),
            ..Event::default()
        };
        assert!(popup_minutes(&all_day, &[popup(10)]).is_empty());
        let start = EventTime::AllDay("2026-12-24".parse().unwrap());
        // 15 hours before midnight in Prague (UTC+1) is 08:00 UTC the day before.
        assert_eq!(
            fire_times(start, &[900], ZONE),
            ["2026-12-23T08:00:00Z".parse::<DateTime<Utc>>().unwrap()]
        );
    }

    #[test]
    fn a_declined_invitation_and_odd_values_give_no_notification() {
        let declined = Event {
            attendees: vec![Attendee {
                is_self: true,
                response_status: ResponseStatus::Declined,
                ..Attendee::default()
            }],
            ..timed()
        };
        assert!(popup_minutes(&declined, &[popup(10)]).is_empty());
        assert!(popup_minutes(&timed(), &[popup(-5), popup(MAX_MINUTES + 1)]).is_empty());
    }

    #[test]
    fn a_timed_event_counts_back_from_its_start() {
        let start = EventTime::Timed("2026-12-22T09:00:00Z".parse().unwrap());
        assert_eq!(
            fire_times(start, &[0, 30], ZONE),
            [
                "2026-12-22T09:00:00Z".parse::<DateTime<Utc>>().unwrap(),
                "2026-12-22T08:30:00Z".parse().unwrap(),
            ]
        );
    }
}
