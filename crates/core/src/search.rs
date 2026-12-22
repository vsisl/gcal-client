//! Which events a search finds: those that contain every word typed, in their title,
//! place, description or guests, whatever the case.

use crate::model::Event;
use crate::text::plain_text;

/// The words of a search, in small letters. Empty when nothing was typed.
pub fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether `event` contains every one of `words` (from [`words`]).
pub fn matches(event: &Event, words: &[String]) -> bool {
    if words.is_empty() {
        return false;
    }
    let mut text = String::new();
    for part in [&event.summary, &event.location].into_iter().flatten() {
        text.push_str(part);
        text.push('\n');
    }
    if let Some(description) = &event.description {
        text.push_str(&plain_text(description));
        text.push('\n');
    }
    for guest in &event.attendees {
        for part in [&guest.display_name, &guest.email].into_iter().flatten() {
            text.push_str(part);
            text.push('\n');
        }
    }
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Attendee;

    fn event() -> Event {
        Event {
            summary: Some("Design review".into()),
            location: Some("Room Kepler".into()),
            description: Some("<b>Agenda</b>: onboarding".into()),
            attendees: vec![Attendee {
                email: Some("giulia@example.com".into()),
                display_name: Some("Giulia Bianchi".into()),
                ..Attendee::default()
            }],
            ..Event::default()
        }
    }

    #[test]
    fn every_word_must_be_somewhere_in_the_event() {
        let found = |query: &str| matches(&event(), &words(query));
        assert!(found("review"));
        assert!(found("DESIGN kepler"));
        assert!(found("agenda onboarding"));
        assert!(found("giulia"));
        assert!(found("bianchi example.com"));
        assert!(!found("review lunch"));
        // Markup of the description is not searched, only its text.
        assert!(!found("<b>"));
        assert!(!found("   "));
    }
}
