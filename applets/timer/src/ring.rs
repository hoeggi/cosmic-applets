// SPDX-License-Identifier: MPL-2.0

//! The ring around a running timer: the part of its time still left, drawn clockwise
//! from 12 o'clock. Like the Transmission applet's ring, a single-colour SVG marked
//! symbolic, so it is painted in the colour of its surroundings; the count in the panel
//! is a text widget stacked on top.

use cosmic::widget::icon;
use std::f32::consts::TAU;

const RADIUS: f32 = 7.0;
const STROKE: &str = r#"fill="none" stroke="currentColor" stroke-width="1.3""#;

pub fn handle(percent: u8) -> icon::Handle {
    let mut handle = icon::from_svg_bytes(svg(percent).into_bytes());
    handle.symbolic = true;
    handle
}

fn svg(percent: u8) -> String {
    let track = format!(r#"<circle cx="8" cy="8" r="{RADIUS}" {STROKE} opacity=".3"/>"#);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">{track}{}</svg>"#,
        arc(percent)
    )
}

/// Clockwise arc from 12 o'clock covering `percent` of the ring.
fn arc(percent: u8) -> String {
    let percent = f32::from(percent.min(100));
    if percent == 0.0 {
        return String::new();
    }
    if percent >= 99.9 {
        return format!(r#"<circle cx="8" cy="8" r="{RADIUS}" {STROKE}/>"#);
    }
    // Keep a visible dot for tiny values.
    let angle = TAU * percent.max(1.0) / 100.0;
    let (x, y) = (8.0 + RADIUS * angle.sin(), 8.0 - RADIUS * angle.cos());
    let large = u8::from(percent > 50.0);
    format!(
        r#"<path d="M8 1A{RADIUS} {RADIUS} 0 {large} 1 {x:.2} {y:.2}" {STROKE} stroke-linecap="round"/>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svgs_are_well_formed() {
        for percent in [0, 1, 37, 50, 51, 99, 100] {
            let svg = svg(percent);
            assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
            assert_eq!(svg.matches('<').count(), svg.matches('>').count());
        }
    }

    #[test]
    fn arc_uses_large_flag_past_half() {
        assert!(arc(25).contains(" 0 1 "));
        assert!(arc(75).contains(" 1 1 "));
        assert!(arc(0).is_empty());
    }
}
