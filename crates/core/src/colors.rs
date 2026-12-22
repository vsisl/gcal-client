//! Google's calendar colours as the web app shows them today.
//!
//! The API still answers with the classic palette of 24 calendar colours
//! (`backgroundColor`); the web app draws each of them in its modern counterpart. The
//! pairs were read from the web app's colour menu (December 2026), whose swatches carry
//! indices 67–90 in the order of the classic `colorId`s 1–24.

/// Classic colour (as the API sends it), modern colour (as the web draws it), name.
const CALENDAR_COLORS: [(&str, &str, &str); 24] = [
    ("#ac725e", "#795548", "Cocoa"),
    ("#d06b64", "#e67c73", "Flamingo"),
    ("#f83a22", "#d50000", "Tomato"),
    ("#fa573c", "#f4511e", "Tangerine"),
    ("#ff7537", "#ef6c00", "Pumpkin"),
    ("#ffad46", "#f09300", "Mango"),
    ("#42d692", "#009688", "Eucalyptus"),
    ("#16a765", "#0b8043", "Basil"),
    ("#7bd148", "#7cb342", "Pistachio"),
    ("#b3dc6c", "#c0ca33", "Avocado"),
    ("#fbe983", "#e4c441", "Citron"),
    ("#fad165", "#f6bf26", "Banana"),
    ("#92e1c0", "#33b679", "Sage"),
    ("#9fe1e7", "#039be5", "Peacock"),
    ("#9fc6e7", "#4285f4", "Cobalt"),
    ("#4986e7", "#3f51b5", "Blueberry"),
    ("#9a9cff", "#7986cb", "Lavender"),
    ("#b99aff", "#b39ddb", "Wisteria"),
    ("#c2c2c2", "#616161", "Graphite"),
    ("#cabdbf", "#a79b8e", "Birch"),
    ("#cca6ac", "#ad1457", "Beetroot"),
    ("#f691b2", "#d81b60", "Cherry blossom"),
    ("#cd74e6", "#8e24aa", "Grape"),
    ("#a47ae2", "#9e69af", "Amethyst"),
];

/// The order of the web's colour menu, six to a row (read from it, December 2026).
const MENU_ORDER: [&str; 24] = [
    "Beetroot",
    "Tangerine",
    "Citron",
    "Basil",
    "Blueberry",
    "Grape",
    "Cherry blossom",
    "Pumpkin",
    "Avocado",
    "Eucalyptus",
    "Lavender",
    "Cocoa",
    "Tomato",
    "Mango",
    "Pistachio",
    "Peacock",
    "Wisteria",
    "Graphite",
    "Flamingo",
    "Banana",
    "Sage",
    "Cobalt",
    "Amethyst",
    "Birch",
];

/// The 24 calendar colours as the web's menu offers them, in its order: `colorId`
/// (1–24), the colour drawn, its name.
pub fn calendar_palette() -> impl Iterator<Item = (u32, &'static str, &'static str)> {
    MENU_ORDER.iter().filter_map(|wanted| {
        CALENDAR_COLORS
            .iter()
            .zip(1..)
            .find(|((_, _, name), _)| name == wanted)
            .map(|((_, modern, name), id)| (id, *modern, *name))
    })
}

/// The colour the web app draws a calendar in, given the API's `backgroundColor`. A
/// colour of the user's own choosing (not one of the classic 24) is drawn as it is.
pub fn modern_calendar_color(api_color: &str) -> &str {
    CALENDAR_COLORS
        .iter()
        .find(|(classic, _, _)| classic.eq_ignore_ascii_case(api_color))
        .map_or(api_color, |(_, modern, _)| modern)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_colours_are_drawn_in_their_modern_counterparts() {
        assert_eq!(modern_calendar_color("#16a765"), "#0b8043"); // Basil
        assert_eq!(modern_calendar_color("#9FE1E7"), "#039be5"); // Peacock, any case
        assert_eq!(modern_calendar_color("#a47ae2"), "#9e69af"); // Amethyst
    }

    #[test]
    fn a_colour_of_the_users_own_is_kept() {
        assert_eq!(modern_calendar_color("#123456"), "#123456");
        assert_eq!(modern_calendar_color(""), "");
    }

    #[test]
    fn the_palette_numbers_colours_as_the_api_does() {
        let palette: Vec<_> = calendar_palette().collect();
        assert_eq!(palette.len(), 24);
        assert_eq!(palette[0], (21, "#ad1457", "Beetroot"));
        assert_eq!(palette[3], (8, "#0b8043", "Basil"));
        assert_eq!(palette[11], (1, "#795548", "Cocoa"));
        let mut ids: Vec<u32> = palette.iter().map(|(id, _, _)| *id).collect();
        ids.sort_unstable();
        assert_eq!(ids, (1..=24).collect::<Vec<_>>());
    }

    #[test]
    fn each_classic_colour_appears_once() {
        for (i, (a, _, _)) in CALENDAR_COLORS.iter().enumerate() {
            for (b, _, _) in &CALENDAR_COLORS[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
