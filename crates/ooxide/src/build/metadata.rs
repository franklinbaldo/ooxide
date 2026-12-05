//! `<meta>` elements as document properties.

use crate::diagnostics::Diagnostics;
use crate::model::Metadata;
use scraper::{Html, Selector};

/// Word refuses to show longer property values.
const MAX_LENGTH: usize = 32_767;

/// The document properties of the `<head>`; the first element of a name wins.
pub fn read(dom: &Html, diagnostics: &mut Diagnostics) -> Metadata {
    let selector = Selector::parse("head > meta[name][content]").expect("valid selector");
    let mut metadata = Metadata::default();
    for meta in dom.select(&selector) {
        let element = meta.value();
        let name = element
            .attr("name")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let content = element.attr("content").unwrap_or_default().trim();
        if content.is_empty() {
            continue;
        }
        let (field, is_date) = match name.as_str() {
            "author" => (&mut metadata.author, false),
            "description" => (&mut metadata.description, false),
            "keywords" => (&mut metadata.keywords, false),
            "dcterms.subject" => (&mut metadata.subject, false),
            "dcterms.created" => (&mut metadata.created, true),
            "dcterms.modified" => (&mut metadata.modified, true),
            _ => continue,
        };
        if field.is_some() {
            continue;
        }
        if !is_date {
            *field = Some(content.chars().take(MAX_LENGTH).collect());
        } else if is_w3c_date(content) {
            *field = Some(content.to_string());
        } else {
            diagnostics.info(
                "meta.date",
                format!("{name} is ignored: {content:?} is not a date such as 2026-12-05"),
            );
        }
    }
    metadata
}

/// Whether `text` is a W3C date and time format Word reads: a year, a month, a day, or a day
/// with a time and its time zone.
fn is_w3c_date(text: &str) -> bool {
    let (date, time) = match text.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (text, None),
    };
    let number = |part: &str, length: usize| -> Option<u32> {
        (part.len() == length && part.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    let parts: Vec<&str> = date.split('-').collect();
    let Some(year) = parts.first().and_then(|part| number(part, 4)) else {
        return false;
    };
    let month = match parts.get(1) {
        Some(part) => match number(part, 2) {
            Some(month @ 1..=12) => Some(month),
            _ => return false,
        },
        None => None,
    };
    if let Some(part) = parts.get(2) {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = match month {
            Some(2) => 28 + u32::from(leap),
            Some(4 | 6 | 9 | 11) => 30,
            _ => 31,
        };
        if !number(part, 2).is_some_and(|day| (1..=days).contains(&day)) {
            return false;
        }
    }
    if parts.len() > 3 {
        return false;
    }
    let Some(time) = time else {
        return true;
    };
    if parts.len() != 3 {
        return false;
    }
    let (clock, zone) = match time.find(['Z', '+', '-']) {
        Some(at) => time.split_at(at),
        None => return false,
    };
    let within = |part: &str, limit: u32| number(part, 2).is_some_and(|value| value < limit);
    let zone_is_valid = zone == "Z"
        || zone[1..]
            .split_once(':')
            .is_some_and(|(hours, minutes)| within(hours, 15) && within(minutes, 60));
    let clock: Vec<&str> = clock.split(':').collect();
    let clock_is_valid = match clock.as_slice() {
        [hours, minutes] => within(hours, 24) && within(minutes, 60),
        [hours, minutes, seconds] => {
            let (seconds, fraction) = seconds.split_once('.').unwrap_or((seconds, "0"));
            within(hours, 24)
                && within(minutes, 60)
                && within(seconds, 60)
                && !fraction.is_empty()
                && fraction.bytes().all(|byte| byte.is_ascii_digit())
        }
        _ => false,
    };
    zone_is_valid && clock_is_valid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w3c_dates() {
        for date in [
            "2026",
            "2026-12",
            "2026-12-05",
            "2028-02-29",
            "2026-12-05T09:30Z",
            "2026-12-05T09:30:12.5+01:00",
        ] {
            assert!(is_w3c_date(date), "{date}");
        }
        for date in [
            "",
            "today",
            "05/12/2026",
            "2026-13-01",
            "2026-02-29",
            "2026-12-05T09:30",
            "2026-12T09:30Z",
            "2026-12-05T25:00Z",
            "2026-12-05T09:30+1",
            "2026-12-05-01",
            "2026-12-05Té",
        ] {
            assert!(!is_w3c_date(date), "{date}");
        }
    }
}
