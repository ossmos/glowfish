//! `--highlight SPEC`: comma-separated `key=value` items, e.g.
//! `t=120..180,f=20k..40k,style=box,color=orange,label=crack` or `a>2000,style=fill`.
//!
//! - `t=START..END`: time in ms from the start of the file (`s` and `ms` suffixes allowed)
//! - `f=LOW..HIGH`: frequency in Hz (`k` / `M` and `Hz` suffixes allowed, e.g. `20kHz`)
//! - `a=MIN..MAX` or `a>MIN`: raw amplitude of the cell maximum
//! - `style=tint|fill|box|outline` (default `tint`)
//! - `color=NAME|#RRGGBB` (default: a colour per highlight)
//! - `label=TEXT` (no commas)
//!
//! Range ends may be left out: `t=120..` is everything from 120 ms on.

use bevy::color::{Color, Srgba};
use glowfish_viz::{Highlight, HighlightStyle, Span};

/// Colours of highlights without `color=`, in order; they stand out against viridis and jet.
const PALETTE: [&str; 6] = [
    "#ff7f0e", "#ff4fd8", "#ffffff", "#e31a1c", "#17becf", "#bcbd22",
];

/// A parsed `--highlight`; the colour is picked from [`PALETTE`] when none is given.
#[derive(Debug, Clone, PartialEq)]
pub struct HighlightSpec {
    pub highlight: Highlight,
    pub color_given: bool,
}

impl HighlightSpec {
    /// The highlight, coloured from the palette by its position `index` if it has no colour.
    pub fn resolve(&self, index: usize) -> Highlight {
        let mut highlight = self.highlight.clone();
        if !self.color_given {
            highlight.color = parse_color(PALETTE[index % PALETTE.len()]).expect("valid palette");
        }
        highlight
    }
}

pub fn parse_highlight(text: &str) -> Result<HighlightSpec, String> {
    let mut highlight = Highlight {
        time_ms: None,
        freq_hz: None,
        amplitude: None,
        style: HighlightStyle::default(),
        color: Color::WHITE,
        label: None,
    };
    let mut color_given = false;
    for item in text.split(',').map(str::trim).filter(|i| !i.is_empty()) {
        if let Some(min) = item.strip_prefix("a>=").or_else(|| item.strip_prefix("a>")) {
            highlight.amplitude = Some(Span::new(Some(number(min, &[])?), None));
            continue;
        }
        let (key, value) = item
            .split_once('=')
            .ok_or_else(|| format!("expected KEY=VALUE, got {item:?}"))?;
        let value = value.trim();
        match key.trim() {
            "t" | "time" => highlight.time_ms = Some(span(value, TIME_UNITS)?),
            "f" | "freq" | "frequency" => highlight.freq_hz = Some(span(value, FREQ_UNITS)?),
            "a" | "amplitude" => highlight.amplitude = Some(span(value, &[])?),
            "style" => {
                highlight.style = match value {
                    "tint" => HighlightStyle::Tint,
                    "fill" => HighlightStyle::Fill,
                    "box" => HighlightStyle::Box,
                    "outline" => HighlightStyle::Outline,
                    _ => {
                        return Err(format!(
                            "unknown style {value:?}; use tint, fill, box or outline"
                        ));
                    }
                }
            }
            "color" | "colour" => {
                highlight.color = parse_color(value)?;
                color_given = true;
            }
            "label" => highlight.label = Some(value.to_string()),
            other => {
                return Err(format!(
                    "unknown key {other:?}; use t, f, a, style, color or label"
                ));
            }
        }
    }
    if highlight.time_ms.is_none() && highlight.freq_hz.is_none() && highlight.amplitude.is_none() {
        return Err("a highlight needs a time (t=), frequency (f=) or amplitude (a=) range".into());
    }
    Ok(HighlightSpec {
        highlight,
        color_given,
    })
}

/// Unit suffixes and their factors; longer suffixes first.
const TIME_UNITS: &[(&str, f64)] = &[("ms", 1.0), ("s", 1e3)];
const FREQ_UNITS: &[(&str, f64)] = &[
    ("khz", 1e3),
    ("mhz", 1e6),
    ("hz", 1.0),
    ("k", 1e3),
    ("m", 1e6),
];

/// `START..END` with optional ends.
fn span(text: &str, units: &[(&str, f64)]) -> Result<Span, String> {
    let (start, end) = text
        .split_once("..")
        .ok_or_else(|| format!("expected a range START..END, got {text:?}"))?;
    let bound = |v: &str| {
        let v = v.trim();
        if v.is_empty() {
            Ok(None)
        } else {
            number(v, units).map(Some)
        }
    };
    let span = Span::new(bound(start)?, bound(end)?);
    if let (Some(start), Some(end)) = (span.start, span.end)
        && start >= end
    {
        return Err(format!(
            "the range {text:?} is empty: the start must be below the end"
        ));
    }
    if span.start.is_none() && span.end.is_none() {
        return Err(format!(
            "the range {text:?} has no ends; leave the key out instead"
        ));
    }
    Ok(span)
}

/// A number with an optional unit suffix (case-insensitive except `m`/`M` for frequencies,
/// where only `M` means mega: `m` alone would read as milli).
fn number(text: &str, units: &[(&str, f64)]) -> Result<f64, String> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    for &(suffix, factor) in units {
        if lower.ends_with(suffix) {
            let digits = &text[..text.len() - suffix.len()];
            // "m" without "hz" is only mega when written as "M"
            if suffix == "m" && !text.ends_with('M') {
                continue;
            }
            return parse_f64(digits, text).map(|v| v * factor);
        }
    }
    parse_f64(text, text)
}

fn parse_f64(digits: &str, text: &str) -> Result<f64, String> {
    digits
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("{text:?} is not a number"))
}

/// A colour name or `#RRGGBB`.
pub fn parse_color(text: &str) -> Result<Color, String> {
    let hex = match text.to_ascii_lowercase().as_str() {
        "red" => "#e31a1c",
        "orange" => "#ff7f0e",
        "yellow" => "#ffe119",
        "green" => "#2ca02c",
        "cyan" => "#17becf",
        "blue" => "#1f78ff",
        "magenta" | "pink" => "#ff4fd8",
        "white" => "#ffffff",
        "black" => "#000000",
        "gray" | "grey" => "#909090",
        _ => text,
    };
    Srgba::hex(hex)
        .map(Color::from)
        .map_err(|_| format!("unknown colour {text:?}; use a name like orange or #RRGGBB"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Highlight {
        parse_highlight(text).unwrap().highlight
    }

    #[test]
    fn time_and_frequency_region() {
        let h = parse("t=120..180, f=20k..40kHz, style=box, color=#ff0000, label=crack");
        assert_eq!(h.time_ms, Some(Span::new(Some(120.0), Some(180.0))));
        assert_eq!(h.freq_hz, Some(Span::new(Some(20e3), Some(40e3))));
        assert_eq!(h.amplitude, None);
        assert_eq!(h.style, HighlightStyle::Box);
        assert_eq!(h.color, Color::srgb(1.0, 0.0, 0.0));
        assert_eq!(h.label.as_deref(), Some("crack"));
    }

    #[test]
    fn units_and_open_ends() {
        assert_eq!(
            parse("t=1.5s..").time_ms,
            Some(Span::new(Some(1500.0), None))
        );
        assert_eq!(parse("t=..20ms").time_ms, Some(Span::new(None, Some(20.0))));
        assert_eq!(
            parse("f=500Hz..1.2M").freq_hz,
            Some(Span::new(Some(500.0), Some(1.2e6)))
        );
        assert_eq!(
            parse("f=1MHz..2mhz").freq_hz,
            Some(Span::new(Some(1e6), Some(2e6)))
        );
    }

    #[test]
    fn amplitude_threshold() {
        let h = parse("a>2000");
        assert_eq!(h.amplitude, Some(Span::new(Some(2000.0), None)));
        assert_eq!(h.style, HighlightStyle::Tint);
        assert_eq!(
            parse("a=-5..5,f=..10k").amplitude,
            Some(Span::new(Some(-5.0), Some(5.0)))
        );
    }

    #[test]
    fn errors() {
        for bad in [
            "",
            "style=box",
            "t=10",
            "t=20..10",
            "t=..",
            "f=1m..2m",
            "t=a..b",
            "x=1..2",
            "t=1..2,style=cube",
            "t=1..2,color=nope",
            "t=1..2,label",
        ] {
            assert!(parse_highlight(bad).is_err(), "{bad:?} was accepted");
        }
    }

    #[test]
    fn palette_colours_unless_given() {
        let spec = parse_highlight("t=1..2").unwrap();
        assert_ne!(spec.resolve(0).color, spec.resolve(1).color);
        let spec = parse_highlight("t=1..2,color=white").unwrap();
        assert_eq!(spec.resolve(3).color, Color::srgb(1.0, 1.0, 1.0));
    }
}
