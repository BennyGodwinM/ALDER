//! Dependency-free SVG plots. SVG renders in every target (desktop, iPad, web) and embeds in
//! reports, so the plotting layer needs no native graphics library.

use crate::vn::{PointKind, VnDiagram};
use std::fmt::Write;

const W: f64 = 900.0;
const H: f64 = 560.0;
const ML: f64 = 70.0;
const MR: f64 = 30.0;
const MT: f64 = 56.0;
const MB: f64 = 60.0;
const INK: &str = "#1b2430";
const MUTED: &str = "#6b7785";
const GRID: &str = "#e3e8ee";
const BLUE: &str = "#1f6fc4";
const FILL: &str = "#338ced";
const ORANGE: &str = "#c25a00";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn nice_step(range: f64, target: f64) -> f64 {
    let raw = range / target;
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    let m = if f < 1.5 {
        1.0
    } else if f < 3.5 {
        2.0
    } else if f < 7.5 {
        5.0
    } else {
        10.0
    };
    m * mag
}

/// A generic axes frame: returns (svg header, x mapper, y mapper) as a closure pair via struct.
pub struct Axes {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

impl Axes {
    pub fn px(&self, x: f64) -> f64 {
        ML + (x - self.x0) / (self.x1 - self.x0) * (W - ML - MR)
    }
    pub fn py(&self, y: f64) -> f64 {
        H - MB - (y - self.y0) / (self.y1 - self.y0) * (H - MT - MB)
    }
}

fn poly(ax: &Axes, pts: &[(f64, f64)]) -> String {
    pts.iter()
        .map(|&(x, y)| format!("{:.2},{:.2}", ax.px(x), ax.py(y)))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn frame(
    out: &mut String,
    ax: &Axes,
    title: &str,
    subtitle: &str,
    xlabel: &str,
    ylabel: &str,
) {
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="IBM Plex Sans, Helvetica, Arial, sans-serif"><rect width="{W}" height="{H}" fill="white"/>"#
    );
    let _ = write!(
        out,
        r#"<text x="{ML}" y="26" font-size="17" font-weight="700" fill="{INK}">{}</text><text x="{ML}" y="44" font-size="12" fill="{MUTED}">{}</text>"#,
        esc(title),
        esc(subtitle)
    );
    let xs = nice_step(ax.x1 - ax.x0, 8.0);
    let mut x = (ax.x0 / xs).ceil() * xs;
    while x <= ax.x1 + 1e-9 {
        let _ = write!(
            out,
            r#"<line x1="{px:.1}" y1="{t}" x2="{px:.1}" y2="{b}" stroke="{GRID}"/><text x="{px:.1}" y="{ty}" font-size="11" fill="{MUTED}" text-anchor="middle">{}</text>"#,
            fmt_tick(x),
            px = ax.px(x),
            t = MT,
            b = H - MB,
            ty = H - MB + 16.0
        );
        x += xs;
    }
    let ys = nice_step(ax.y1 - ax.y0, 8.0);
    let mut y = (ax.y0 / ys).ceil() * ys;
    while y <= ax.y1 + 1e-9 {
        let stroke = if y.abs() < 1e-9 { MUTED } else { GRID };
        let _ = write!(
            out,
            r#"<line x1="{l}" y1="{py:.1}" x2="{r}" y2="{py:.1}" stroke="{stroke}"/><text x="{tx}" y="{py2:.1}" font-size="11" fill="{MUTED}" text-anchor="end">{}</text>"#,
            fmt_tick(y),
            l = ML,
            r = W - MR,
            tx = ML - 8.0,
            py = ax.py(y),
            py2 = ax.py(y) + 4.0
        );
        y += ys;
    }
    let _ = write!(
        out,
        r#"<text x="{}" y="{}" font-size="12" fill="{INK}" text-anchor="middle">{}</text><text transform="translate(18 {}) rotate(-90)" font-size="12" fill="{INK}" text-anchor="middle">{}</text>"#,
        (ML + W - MR) / 2.0,
        H - 14.0,
        esc(xlabel),
        (MT + H - MB) / 2.0,
        esc(ylabel)
    );
}

fn fmt_tick(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

/// V-n diagram: envelope, gust lines, manoeuvre boundaries and labelled critical points.
pub fn vn_svg(d: &VnDiagram, title: &str) -> String {
    let vmax = d.envelope.iter().map(|p| p.0).fold(0.0, f64::max) * 1.06;
    let nmax = d.envelope.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let nmin = d.envelope.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let ax = Axes {
        x0: 0.0,
        x1: vmax,
        y0: (nmin - 0.6).floor(),
        y1: (nmax + 0.6).ceil(),
    };
    let mut s = String::new();
    frame(
        &mut s,
        &ax,
        title,
        &format!(
            "{} - {:.0} kg - W/S {:.0} Pa - Vs1 {:.1} m/s",
            d.condition, d.mass_kg, d.wing_loading_pa, d.vs1_eas_ms
        ),
        "Equivalent airspeed (m/s)",
        "Load factor n",
    );
    let _ = write!(
        s,
        r##"<polygon points="{}" fill="{FILL}" fill-opacity="0.12" stroke="{BLUE}" stroke-width="2.2"/>"##,
        poly(&ax, &d.envelope)
    );
    for (pts, dash) in [(&d.gust_upper, "6 4"), (&d.gust_lower, "6 4")] {
        let _ = write!(
            s,
            r#"<polyline points="{}" fill="none" stroke="{ORANGE}" stroke-width="1.4" stroke-dasharray="{dash}"/>"#,
            poly(&ax, pts)
        );
    }
    for pts in [&d.maneuver_upper, &d.maneuver_lower] {
        let _ = write!(
            s,
            r#"<polyline points="{}" fill="none" stroke="{MUTED}" stroke-width="1.4" stroke-dasharray="2 3"/>"#,
            poly(&ax, pts)
        );
    }
    for p in &d.points {
        let (x, y) = (ax.px(p.v_eas_ms), ax.py(p.n));
        let col = if p.kind == PointKind::Gust {
            ORANGE
        } else {
            BLUE
        };
        let (fill, r) = if p.governs {
            (col, 4.5)
        } else {
            ("#ffffff", 3.5)
        };
        let above = p.n >= 0.5;
        let dy = if above { -9.0 } else { 17.0 };
        let _ = write!(
            s,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r}" fill="{fill}" stroke="{col}" stroke-width="1.6"/><text x="{tx:.1}" y="{ty:.1}" font-size="12" font-weight="600" fill="{INK}" text-anchor="{anchor}">{}</text>"#,
            esc(&p.label),
            tx = if p.kind == PointKind::Gust {
                x + 9.0
            } else {
                x - 9.0
            },
            anchor = if p.kind == PointKind::Gust {
                "start"
            } else {
                "end"
            },
            ty = y + dy
        );
    }
    let ly = H - MB - 8.0;
    let _ = write!(
        s,
        r#"<g font-size="11" fill="{INK}"><line x1="{a}" y1="{ly}" x2="{b}" y2="{ly}" stroke="{BLUE}" stroke-width="2.2"/><text x="{c}" y="{l2}">combined limit envelope</text><line x1="{d}" y1="{ly}" x2="{e}" y2="{ly}" stroke="{ORANGE}" stroke-dasharray="6 4"/><text x="{f}" y="{l2}">gust lines</text><line x1="{g}" y1="{ly}" x2="{h}" y2="{ly}" stroke="{MUTED}" stroke-dasharray="2 3"/><text x="{i}" y="{l2}">manoeuvre boundary</text></g>"#,
        a = W - 470.0,
        b = W - 445.0,
        c = W - 440.0,
        d = W - 300.0,
        e = W - 275.0,
        f = W - 270.0,
        g = W - 200.0,
        h = W - 175.0,
        i = W - 170.0,
        l2 = ly + 4.0
    );
    s.push_str("</svg>\n");
    s
}

/// Spanwise load plot: shaded band between the minimum and maximum over all critical cases, with
/// the lines of the case that gives the root extreme drawn on top.
pub fn span_loads_svg(
    title: &str,
    subtitle: &str,
    ylabel: &str,
    y_m: &[f64],
    lo: &[f64],
    hi: &[f64],
    lines: &[(&str, Vec<f64>)],
) -> String {
    let ymax = hi
        .iter()
        .chain(lines.iter().flat_map(|l| l.1.iter()))
        .cloned()
        .fold(0.0, f64::max);
    let ymin = lo
        .iter()
        .chain(lines.iter().flat_map(|l| l.1.iter()))
        .cloned()
        .fold(0.0, f64::min);
    let pad = 0.08 * (ymax - ymin).max(1e-9);
    let ax = Axes {
        x0: 0.0,
        x1: y_m[y_m.len() - 1],
        y0: ymin - pad,
        y1: ymax + pad,
    };
    let mut s = String::new();
    frame(
        &mut s,
        &ax,
        title,
        subtitle,
        "Span station y (m from the centreline)",
        ylabel,
    );
    let mut band: Vec<(f64, f64)> = y_m.iter().zip(hi).map(|(&x, &v)| (x, v)).collect();
    band.extend(y_m.iter().zip(lo).rev().map(|(&x, &v)| (x, v)));
    let _ = write!(
        s,
        r##"<polygon points="{}" fill="{FILL}" fill-opacity="0.15" stroke="{BLUE}" stroke-width="1.6"/>"##,
        poly(&ax, &band)
    );
    let cols = [ORANGE, INK];
    for (i, (name, v)) in lines.iter().enumerate() {
        let pts: Vec<(f64, f64)> = y_m.iter().zip(v).map(|(&x, &v)| (x, v)).collect();
        let col = cols[i % cols.len()];
        let _ = write!(
            s,
            r#"<polyline points="{}" fill="none" stroke="{col}" stroke-width="2"/><text x="{}" y="{}" font-size="11" fill="{col}">{}</text>"#,
            poly(&ax, &pts),
            ML + 8.0,
            H - MB - 10.0 - 14.0 * i as f64,
            esc(name)
        );
    }
    s.push_str("</svg>\n");
    s
}
