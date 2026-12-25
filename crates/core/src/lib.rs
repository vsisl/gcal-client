//! Pure calendar logic with no I/O: model, recurrence, event layout, shortcuts.

pub mod colors;
pub mod ical;
pub mod model;
pub mod month;
pub mod recurrence;
pub mod reminders;
pub mod repeat;
pub mod schedule;
pub mod search;
pub mod text;
pub mod week;

pub use model::{
    Attachment, Attendee, CalendarListEntry, Event, EventDateTime, EventReminders, EventStatus,
    EventTime, Reminder, ResponseStatus,
};
