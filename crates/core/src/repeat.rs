//! The repeat rules the editor's "Custom recurrence" card can show and make, as the
//! web's card offers them: every N days, weeks (on chosen weekdays), months (on the
//! same day, or on the n-th or last weekday) or years; ending never, on a date, or
//! after a number of times.
//!
//! A rule with anything else in it (BYSETPOS, BYHOUR, several weekdays in a month...)
//! is not one of these: [`Repeat::parse`] gives `None`, and the editor keeps such a
//! rule as it is.

use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Weekday};
use chrono_tz::Tz;

/// The unit a rule repeats in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// How a monthly rule picks its day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonthlyBy {
    /// The same day of the month as the start.
    Day,
    /// The n-th (1 to 4) such weekday of the month, or the last one (-1).
    Weekday(i8, Weekday),
}

/// When a rule stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Never,
    /// The last day an occurrence may start on.
    Until(NaiveDate),
    /// After so many occurrences.
    Count(u32),
}

/// The most the card lets one type, as large as anyone needs and small enough that no
/// rule runs away.
pub const MAX_INTERVAL: u32 = 99;
pub const MAX_COUNT: u32 = 730;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeat {
    pub freq: Freq,
    /// Every how many units: 1 to [`MAX_INTERVAL`].
    pub interval: u32,
    /// For a weekly rule, the weekdays, in Monday-first order; never empty.
    pub weekdays: Vec<Weekday>,
    /// For a monthly rule.
    pub monthly: MonthlyBy,
    pub end: End,
    /// The week's first day, as the rule says it (WKST): it decides which weeks an
    /// every-other-week rule falls in, so it is kept, never dropped.
    pub week_start: Option<Weekday>,
    /// The `UNTIL` value as the rule had it. Written back unchanged while the end
    /// day stays the same and it suits the event (a date for an all-day event, an
    /// instant for a timed one): a series cut just before an occurrence must stay cut
    /// there, not at the end of that day.
    pub until_text: Option<String>,
}

const DAYS: [(&str, Weekday); 7] = [
    ("MO", Weekday::Mon),
    ("TU", Weekday::Tue),
    ("WE", Weekday::Wed),
    ("TH", Weekday::Thu),
    ("FR", Weekday::Fri),
    ("SA", Weekday::Sat),
    ("SU", Weekday::Sun),
];

fn day_code(day: Weekday) -> &'static str {
    DAYS[day.num_days_from_monday() as usize].0
}

fn day_of(code: &str) -> Option<Weekday> {
    DAYS.iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(code))
        .map(|(_, day)| *day)
}

/// Which weekday of its month `day` is: 1 to 5.
pub fn nth_of_month(day: NaiveDate) -> i8 {
    ((day.day() - 1) / 7 + 1) as i8
}

/// Whether `day` is the last such weekday of its month.
pub fn last_of_month(day: NaiveDate) -> bool {
    (day + Duration::days(7)).month() != day.month()
}

/// The monthly choices the web offers for a start on `day`: the same day of the month,
/// the n-th weekday (when it is the first to fourth), the last weekday (when it is
/// the last).
pub fn monthly_choices(day: NaiveDate) -> Vec<MonthlyBy> {
    let mut choices = vec![MonthlyBy::Day];
    let n = nth_of_month(day);
    if n <= 4 {
        choices.push(MonthlyBy::Weekday(n, day.weekday()));
    }
    if last_of_month(day) {
        choices.push(MonthlyBy::Weekday(-1, day.weekday()));
    }
    choices
}

impl Repeat {
    /// The rule the card starts from for an event starting on `start`: every week on
    /// its weekday, never ending (as the web's card opens).
    pub fn default_for(start: NaiveDate) -> Repeat {
        Repeat {
            freq: Freq::Weekly,
            interval: 1,
            weekdays: vec![start.weekday()],
            monthly: MonthlyBy::Day,
            end: End::Never,
            week_start: None,
            until_text: None,
        }
    }

    /// The `RRULE:` line. `UNTIL` is the end of the chosen day: in UTC for a timed
    /// event (in `zone`, the event's), as a date for an all-day one, the two forms
    /// Google takes.
    pub fn to_rrule(&self, all_day: bool, zone: Tz) -> String {
        let freq = match self.freq {
            Freq::Daily => "DAILY",
            Freq::Weekly => "WEEKLY",
            Freq::Monthly => "MONTHLY",
            Freq::Yearly => "YEARLY",
        };
        let mut parts = vec![format!("FREQ={freq}")];
        if self.interval > 1 {
            parts.push(format!("INTERVAL={}", self.interval.min(MAX_INTERVAL)));
        }
        match self.freq {
            Freq::Weekly if !self.weekdays.is_empty() => {
                let mut days = self.weekdays.clone();
                days.sort_by_key(Weekday::num_days_from_monday);
                days.dedup();
                let days: Vec<&str> = days.into_iter().map(day_code).collect();
                parts.push(format!("BYDAY={}", days.join(",")));
            }
            Freq::Monthly => {
                if let MonthlyBy::Weekday(n, day) = self.monthly {
                    parts.push(format!("BYDAY={n}{}", day_code(day)));
                }
            }
            _ => {}
        }
        match self.end {
            End::Never => {}
            End::Count(count) => parts.push(format!("COUNT={}", count.clamp(1, MAX_COUNT))),
            End::Until(day) => {
                let kept = self.until_text.as_deref().filter(|text| {
                    let suits = if all_day {
                        text.len() == 8
                    } else {
                        text.ends_with('Z')
                    };
                    suits && until_day(text, zone) == Some(day)
                });
                match kept {
                    Some(text) => parts.push(format!("UNTIL={text}")),
                    None if all_day => parts.push(format!("UNTIL={}", day.format("%Y%m%d"))),
                    None => parts.push(format!("UNTIL={}", end_of_day(day, zone))),
                }
            }
        }
        if let Some(day) = self.week_start {
            parts.push(format!("WKST={}", day_code(day)));
        }
        format!("RRULE:{}", parts.join(";"))
    }

    /// Reads a rule the card can show. `zone` is the event's, for an `UNTIL` given as
    /// an instant. Anything the card has no control for gives `None`.
    pub fn parse(line: &str, zone: Tz) -> Option<Repeat> {
        let rule = line.strip_prefix("RRULE:")?;
        let mut freq = None;
        let mut interval = 1;
        let mut byday: Option<&str> = None;
        let mut end = End::Never;
        let mut week_start = None;
        let mut until_text = None;
        for part in rule.split(';').filter(|part| !part.is_empty()) {
            let (key, value) = part.split_once('=')?;
            match key.to_ascii_uppercase().as_str() {
                "FREQ" => {
                    freq = Some(match value.to_ascii_uppercase().as_str() {
                        "DAILY" => Freq::Daily,
                        "WEEKLY" => Freq::Weekly,
                        "MONTHLY" => Freq::Monthly,
                        "YEARLY" => Freq::Yearly,
                        _ => return None,
                    })
                }
                "INTERVAL" => {
                    interval = value
                        .parse()
                        .ok()
                        .filter(|n| (1..=MAX_INTERVAL).contains(n))?
                }
                "BYDAY" => byday = Some(value),
                "COUNT" => {
                    end = End::Count(value.parse().ok().filter(|n| (1..=MAX_COUNT).contains(n))?)
                }
                "UNTIL" => {
                    end = End::Until(until_day(value, zone)?);
                    until_text = Some(value.to_owned());
                }
                "WKST" => week_start = Some(day_of(value)?),
                _ => return None,
            }
        }
        let freq = freq?;
        let mut repeat = Repeat {
            freq,
            interval,
            weekdays: Vec::new(),
            monthly: MonthlyBy::Day,
            end,
            week_start,
            until_text,
        };
        match (freq, byday) {
            (_, None) => {}
            (Freq::Weekly, Some(list)) => {
                for code in list.split(',') {
                    repeat.weekdays.push(day_of(code)?);
                }
                repeat.weekdays.sort_by_key(Weekday::num_days_from_monday);
                repeat.weekdays.dedup();
            }
            (Freq::Monthly, Some(one)) if !one.contains(',') => {
                // "4TU", "-1FR": a number from -1 to 4, then the day. Split by
                // characters, the text being a stranger's.
                let split = one.char_indices().find(|(_, c)| c.is_ascii_alphabetic())?.0;
                let (number, code) = one.split_at(split);
                let n: i8 = number.trim_start_matches('+').parse().ok()?;
                if !(n == -1 || (1..=4).contains(&n)) {
                    return None;
                }
                repeat.monthly = MonthlyBy::Weekday(n, day_of(code)?);
            }
            _ => return None,
        }
        Some(repeat)
    }

    /// The rule in the web's words, for an event starting on `start`: "Every 2 weeks
    /// on Monday, Thursday, 5 times".
    pub fn describe(&self, start: NaiveDate) -> String {
        let unit = |one: &str, many: &str| {
            if self.interval == 1 {
                one.to_owned()
            } else {
                format!("Every {} {many}", self.interval)
            }
        };
        let mut text = match self.freq {
            Freq::Daily => unit("Daily", "days"),
            Freq::Weekly => {
                let days: Vec<String> = self.weekdays.iter().map(|d| day_name(*d)).collect();
                if self.interval == 1 && is_workweek(&self.weekdays) {
                    "Every weekday (Monday to Friday)".to_owned()
                } else {
                    format!("{} on {}", unit("Weekly", "weeks"), days.join(", "))
                }
            }
            Freq::Monthly => {
                let on = match self.monthly {
                    MonthlyBy::Day => format!("day {}", start.day()),
                    MonthlyBy::Weekday(n, day) => format!("the {} {}", ordinal(n), day_name(day)),
                };
                format!("{} on {on}", unit("Monthly", "months"))
            }
            Freq::Yearly => format!(
                "{} on {}",
                unit("Annually", "years"),
                start.format("%B %-d")
            ),
        };
        match self.end {
            End::Never => {}
            End::Count(1) => text.push_str(", once"),
            End::Count(count) => text.push_str(&format!(", {count} times")),
            End::Until(day) => text.push_str(&format!(", until {}", day.format("%-d %B %Y"))),
        }
        text
    }
}

/// The last second of `day` in `zone`, in UTC, as an `UNTIL` value. Where the clock
/// skips that second (a change of the clocks at midnight), the second before the
/// next day begins.
fn end_of_day(day: NaiveDate, zone: Tz) -> String {
    let next = (day + Duration::days(1)).and_time(NaiveTime::MIN);
    let last = next
        .and_local_timezone(zone)
        .earliest()
        .map(|start| start.with_timezone(&chrono::Utc) - Duration::seconds(1))
        .unwrap_or_else(|| next.and_utc() - Duration::seconds(1));
    last.format("%Y%m%dT%H%M%SZ").to_string()
}

/// The day an `UNTIL` value falls on in `zone`: a date as it is, an instant in UTC
/// ("…Z") as the day it is there, a floating time as written.
fn until_day(value: &str, zone: Tz) -> Option<NaiveDate> {
    if value.len() == 8 {
        return NaiveDate::parse_from_str(value, "%Y%m%d").ok();
    }
    if let Some(utc) = value.strip_suffix('Z') {
        let instant = chrono::NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S").ok()?;
        return Some(instant.and_utc().with_timezone(&zone).date_naive());
    }
    chrono::NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S")
        .ok()
        .map(|local| local.date())
}

fn is_workweek(days: &[Weekday]) -> bool {
    days == [
        Weekday::Mon,
        Weekday::Tue,
        Weekday::Wed,
        Weekday::Thu,
        Weekday::Fri,
    ]
}

/// A weekday's English name: "Tuesday".
pub fn day_name(day: Weekday) -> String {
    // 2026-11-16 is a Monday.
    let monday = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap_or_default();
    (monday + Duration::days(i64::from(day.num_days_from_monday())))
        .format("%A")
        .to_string()
}

/// "first" ... "fourth", or "last" for -1.
pub fn ordinal(n: i8) -> &'static str {
    match n {
        1 => "first",
        2 => "second",
        3 => "third",
        4 => "fourth",
        _ => "last",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZONE: Tz = chrono_tz::Europe::Prague;

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn round_trip(repeat: &Repeat, all_day: bool) {
        let line = repeat.to_rrule(all_day, ZONE);
        let mut read = Repeat::parse(&line, ZONE).unwrap();
        // The UNTIL text read along is what was written.
        read.until_text = None;
        assert_eq!(&read, repeat, "{line}");
    }

    #[test]
    fn each_shape_the_card_makes_reads_back_the_same() {
        let start = day("2026-12-22");
        let mut repeat = Repeat::default_for(start);
        round_trip(&repeat, false);
        repeat.interval = 2;
        repeat.weekdays = vec![Weekday::Mon, Weekday::Thu];
        repeat.end = End::Count(5);
        assert_eq!(
            repeat.to_rrule(false, ZONE),
            "RRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH;COUNT=5"
        );
        round_trip(&repeat, false);
        let monthly = Repeat {
            freq: Freq::Monthly,
            monthly: MonthlyBy::Weekday(4, Weekday::Tue),
            end: End::Until(day("2027-03-31")),
            // Weekdays belong to weekly rules only.
            weekdays: vec![],
            ..Repeat::default_for(start)
        };
        // The end of 31 March in Prague (summer time, UTC+2) is 21:59:59 UTC.
        assert_eq!(
            monthly.to_rrule(false, ZONE),
            "RRULE:FREQ=MONTHLY;BYDAY=4TU;UNTIL=20270331T215959Z"
        );
        round_trip(&monthly, false);
        assert_eq!(
            monthly.to_rrule(true, ZONE),
            "RRULE:FREQ=MONTHLY;BYDAY=4TU;UNTIL=20270331"
        );
        round_trip(&monthly, true);
        let last = Repeat {
            monthly: MonthlyBy::Weekday(-1, Weekday::Fri),
            ..monthly.clone()
        };
        round_trip(&last, false);
        let yearly = Repeat {
            freq: Freq::Yearly,
            interval: 3,
            weekdays: vec![],
            ..Repeat::default_for(start)
        };
        assert_eq!(yearly.to_rrule(false, ZONE), "RRULE:FREQ=YEARLY;INTERVAL=3");
        round_trip(&yearly, false);
    }

    #[test]
    fn rules_as_google_writes_them_are_read() {
        let weekly =
            Repeat::parse("RRULE:FREQ=WEEKLY;WKST=SU;BYDAY=TH,MO;INTERVAL=2", ZONE).unwrap();
        assert_eq!(weekly.weekdays, [Weekday::Mon, Weekday::Thu]);
        assert_eq!(weekly.interval, 2);
        let monthly = Repeat::parse("RRULE:FREQ=MONTHLY;BYDAY=4TU", ZONE).unwrap();
        assert_eq!(monthly.monthly, MonthlyBy::Weekday(4, Weekday::Tue));
        let plain = Repeat::parse("RRULE:FREQ=MONTHLY", ZONE).unwrap();
        assert_eq!(plain.monthly, MonthlyBy::Day);
        let until = Repeat::parse("RRULE:FREQ=DAILY;UNTIL=20270101T225959Z", ZONE).unwrap();
        assert_eq!(until.end, End::Until(day("2027-01-01")));
        assert_eq!(
            Repeat::parse("RRULE:FREQ=DAILY;COUNT=13", ZONE)
                .unwrap()
                .end,
            End::Count(13)
        );
    }

    #[test]
    fn the_weeks_first_day_and_an_exact_cut_are_kept() {
        // Every other week on Tuesday and Sunday, weeks from Sunday: WKST changes
        // which Sunday comes next, so it must survive a round trip.
        let line = "RRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,SU;WKST=SU";
        let repeat = Repeat::parse(line, ZONE).unwrap();
        assert_eq!(repeat.week_start, Some(Weekday::Sun));
        assert!(repeat.to_rrule(false, ZONE).contains("WKST=SU"));
        // A series cut just before a 09:00 occurrence stays cut there.
        let cut = Repeat::parse("RRULE:FREQ=DAILY;UNTIL=20270110T075959Z", ZONE).unwrap();
        assert_eq!(
            cut.to_rrule(false, ZONE),
            "RRULE:FREQ=DAILY;UNTIL=20270110T075959Z"
        );
        // Another end day, or an all-day event, gets a new UNTIL.
        let later = Repeat {
            end: End::Until(day("2027-01-11")),
            ..cut.clone()
        };
        assert_eq!(
            later.to_rrule(false, ZONE),
            "RRULE:FREQ=DAILY;UNTIL=20270111T225959Z"
        );
        assert_eq!(cut.to_rrule(true, ZONE), "RRULE:FREQ=DAILY;UNTIL=20270110");
    }

    #[test]
    fn a_day_whose_last_second_the_clock_skips_still_ends() {
        // Nuuk moves its clocks at midnight from 27 to 28 March 2027: 23:59:59 on the
        // 27th exists, so the day ends there; the computation must give a value at all.
        let nuuk = chrono_tz::America::Nuuk;
        let repeat = Repeat {
            end: End::Until(day("2027-03-27")),
            ..Repeat::default_for(day("2027-03-01"))
        };
        assert!(repeat.to_rrule(false, nuuk).contains(";UNTIL=2027032"));
        let line = repeat.to_rrule(false, nuuk);
        let read = Repeat::parse(&line, nuuk).unwrap();
        assert_eq!(read.end, End::Until(day("2027-03-27")));
    }

    #[test]
    fn rules_the_card_cannot_show_are_left_alone() {
        for line in [
            "RRULE:FREQ=MONTHLY;BYSETPOS=-1;BYDAY=MO,TU,WE,TH,FR",
            "RRULE:FREQ=MONTHLY;BYDAY=MO,TU",
            "RRULE:FREQ=MONTHLY;BYDAY=5TU",
            "RRULE:FREQ=HOURLY",
            "RRULE:FREQ=YEARLY;BYDAY=1MO",
            "RRULE:FREQ=DAILY;INTERVAL=0",
            "RRULE:FREQ=WEEKLY;BYDAY=XX",
            "RRULE:FREQ=MONTHLY;BYDAY=ž4",
            "EXDATE:20270101",
            "RRULE:INTERVAL=2",
        ] {
            assert_eq!(Repeat::parse(line, ZONE), None, "{line}");
        }
    }

    #[test]
    fn rules_are_described_in_the_webs_words() {
        let start = day("2026-12-22");
        let describe = |line: &str| Repeat::parse(line, ZONE).unwrap().describe(start);
        assert_eq!(describe("RRULE:FREQ=DAILY"), "Daily");
        assert_eq!(describe("RRULE:FREQ=DAILY;INTERVAL=3"), "Every 3 days");
        assert_eq!(describe("RRULE:FREQ=WEEKLY;BYDAY=TU"), "Weekly on Tuesday");
        assert_eq!(
            describe("RRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH;COUNT=5"),
            "Every 2 weeks on Monday, Thursday, 5 times"
        );
        assert_eq!(
            describe("RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR"),
            "Every weekday (Monday to Friday)"
        );
        assert_eq!(describe("RRULE:FREQ=MONTHLY"), "Monthly on day 22");
        assert_eq!(
            describe("RRULE:FREQ=MONTHLY;BYDAY=4TU;UNTIL=20270331"),
            "Monthly on the fourth Tuesday, until 31 March 2027"
        );
        assert_eq!(describe("RRULE:FREQ=YEARLY"), "Annually on December 22");
        assert_eq!(describe("RRULE:FREQ=DAILY;COUNT=1"), "Daily, once");
    }

    #[test]
    fn the_monthly_choices_follow_the_start() {
        // 22 December 2026: the fourth Tuesday, not the last.
        assert_eq!(
            monthly_choices(day("2026-12-22")),
            [MonthlyBy::Day, MonthlyBy::Weekday(4, Weekday::Tue)]
        );
        // 29 December 2026: the fifth Tuesday, which is the last.
        assert_eq!(
            monthly_choices(day("2026-12-29")),
            [MonthlyBy::Day, MonthlyBy::Weekday(-1, Weekday::Tue)]
        );
        // 22 February 2027: the fourth Monday, and the last.
        assert_eq!(
            monthly_choices(day("2027-02-22")),
            [
                MonthlyBy::Day,
                MonthlyBy::Weekday(4, Weekday::Mon),
                MonthlyBy::Weekday(-1, Weekday::Mon)
            ]
        );
    }
}
