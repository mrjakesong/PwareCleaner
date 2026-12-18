//! Hours shown as the Mac shows them (port of PwareCleaner/Logic/ClockFormat.swift). The
//! locale's pattern for the "j" template comes from the macOS layer
//! (`DateFormatter.dateFormat(fromTemplate: "j", …)`), which follows the region and the
//! "24-hour time" setting.

/// True when the pattern shows hours from 1 to 12 ("h") or 0 to 11 ("K"). The period of the
/// day is not a reliable sign: Taiwan and India write it "B", not "a". Quoted text ('h' in
/// some languages) is not a field.
pub fn pattern_uses_twelve_hour_clock(pattern: &str) -> bool {
    pattern
        .split('\'')
        .step_by(2)
        .any(|fields| fields.contains('h') || fields.contains('K'))
}

/// The hours a picker offers: 0 to 23, or 1 to 12 next to an AM/PM picker.
pub fn hour_choices(twelve_hour: bool) -> Vec<u32> {
    if twelve_hour { (1..=12).collect() } else { (0..=23).collect() }
}

/// The hour shown for a stored hour from 0 to 23.
pub fn shown_hour(hour: u32, twelve_hour: bool) -> u32 {
    if !twelve_hour {
        return hour;
    }
    match hour % 12 {
        0 => 12,
        h => h,
    }
}

/// The stored hour (0 to 23) for a shown hour, and AM/PM on a 12-hour clock.
pub fn stored_hour(shown: u32, pm: bool, twelve_hour: bool) -> u32 {
    if !twelve_hour {
        return shown;
    }
    shown % 12 + if pm { 12 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_of_the_regions() {
        // Patterns of the kinds the regions give for "j" (written here, not read from ICU).
        assert!(!pattern_uses_twelve_hour_clock("HH"), "French shows a 24-hour clock");
        assert!(pattern_uses_twelve_hour_clock("h a"), "US English shows a 12-hour clock");
        assert!(pattern_uses_twelve_hour_clock("Bh時"), "Taiwan writes the period with B");
        assert!(pattern_uses_twelve_hour_clock("B h"), "India writes the period with B");
        assert!(!pattern_uses_twelve_hour_clock("H時"), "Japanese shows a 24-hour clock");
        assert!(pattern_uses_twelve_hour_clock("K a"), "K counts from 0 to 11");
        assert!(!pattern_uses_twelve_hour_clock("H 'h'"), "a quoted h is text, not a field");
        assert!(!pattern_uses_twelve_hour_clock("k"), "k counts from 1 to 24");
    }

    // The checks of ClockFormatTests.
    #[test]
    fn hours_shown_and_stored() {
        assert_eq!(hour_choices(false), (0..=23).collect::<Vec<_>>());
        assert_eq!(hour_choices(true), (1..=12).collect::<Vec<_>>());
        for hour in 0..=23 {
            assert_eq!(shown_hour(hour, false), hour);
        }
        assert_eq!((shown_hour(0, true), shown_hour(12, true)), (12, 12), "midnight and noon show 12");
        assert_eq!((shown_hour(13, true), shown_hour(9, true)), (1, 9));
        for hour in 0..=23 {
            let pm = hour >= 12;
            assert_eq!(stored_hour(shown_hour(hour, true), pm, true), hour);
            assert_eq!(stored_hour(hour, pm, false), hour);
        }
    }
}
