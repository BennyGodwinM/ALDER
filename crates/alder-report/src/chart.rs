//! Chart geometry shared by the SVG (HTML and Markdown) and PDF renderers.

use crate::model::Chart;

pub const PALETTE: [u32; 8] = [
    0x4e8cf5, 0xf28e2b, 0x3fb27a, 0xe0555d, 0xa978d6, 0x2fb5c4, 0xd9b32f, 0x9c755f,
];

/// "Nice" tick values covering [lo, hi] with about `target` intervals.
pub fn nice_ticks(lo: f64, hi: f64, target: usize) -> Vec<f64> {
    let (lo, hi) = if (hi - lo).abs() < 1e-12 {
        (lo - 1.0, hi + 1.0)
    } else {
        (lo, hi)
    };
    let raw = (hi - lo) / target.max(1) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    let step = mag
        * if f <= 1.0 {
            1.0
        } else if f <= 2.0 {
            2.0
        } else if f <= 5.0 {
            5.0
        } else {
            10.0
        };
    let start = (lo / step).floor() as i64;
    let end = (hi / step).ceil() as i64;
    (start..=end).map(|i| i as f64 * step).collect()
}

pub fn tick_label(v: f64) -> String {
    let t = format!("{v:.4}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() || t == "-0" {
        "0".into()
    } else {
        t.to_string()
    }
}

pub struct Axes {
    pub xt: Vec<f64>,
    pub yt: Vec<f64>,
}

impl Axes {
    pub fn xmin(&self) -> f64 {
        self.xt[0]
    }
    pub fn xmax(&self) -> f64 {
        self.xt[self.xt.len() - 1]
    }
    pub fn ymin(&self) -> f64 {
        self.yt[0]
    }
    pub fn ymax(&self) -> f64 {
        self.yt[self.yt.len() - 1]
    }
}

pub fn axes(c: &Chart) -> Axes {
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for s in &c.series {
        for &(x, y) in &s.points {
            if x.is_finite() && y.is_finite() {
                xs.push(x);
                ys.push(y);
            }
        }
    }
    for m in &c.markers {
        if m.x.is_finite() && m.y.is_finite() {
            xs.push(m.x);
            ys.push(m.y);
        }
    }
    let rng = |v: &[f64]| {
        let lo = v.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        if lo.is_finite() {
            (lo, hi)
        } else {
            (0.0, 1.0)
        }
    };
    let (x0, x1) = rng(&xs);
    let (y0, y1) = rng(&ys);
    // Include zero on y so a load axis shows its sign, unless every value is positive and far from
    // zero (aircraft mass on the weight and CG envelope), where it would squash the plot.
    let (lo, hi) = if y0 > 0.5 * y1 && y1 > 0.0 {
        (y0, y1)
    } else {
        (y0.min(0.0), y1.max(0.0))
    };
    Axes {
        xt: nice_ticks(x0, x1, 6),
        yt: nice_ticks(lo, hi, 5),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Self-contained SVG, 520 x 290.
pub fn svg(c: &Chart) -> String {
    let (w, h) = (520.0, 290.0);
    let (ml, mr, mt, mb) = (54.0, 16.0, 14.0, 62.0);
    let a = axes(c);
    let pw = w - ml - mr;
    let ph = h - mt - mb;
    let px = |x: f64| ml + (x - a.xmin()) / (a.xmax() - a.xmin()) * pw;
    let py = |y: f64| mt + ph - (y - a.ymin()) / (a.ymax() - a.ymin()) * ph;
    let mut o = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" font-family=\"Helvetica,Arial,sans-serif\" font-size=\"9\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"#fff\" stroke=\"#d8dee7\" stroke-width=\"0.5\"/>\n"
    );
    for &t in &a.xt {
        let x = px(t);
        o.push_str(&format!("<line x1=\"{x:.1}\" y1=\"{mt}\" x2=\"{x:.1}\" y2=\"{:.1}\" stroke=\"#e6eaf0\"/><text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#56606e\">{}</text>\n", mt + ph, mt + ph + 12.0, tick_label(t)));
    }
    for &t in &a.yt {
        let y = py(t);
        let zero = t == 0.0;
        o.push_str(&format!("<line x1=\"{ml}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\" stroke=\"{}\"/><text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" fill=\"#56606e\">{}</text>\n", ml + pw, if zero { "#9ca3af" } else { "#e6eaf0" }, ml - 4.0, y + 3.0, tick_label(t)));
    }
    o.push_str(&format!("<rect x=\"{ml}\" y=\"{mt}\" width=\"{pw}\" height=\"{ph}\" fill=\"none\" stroke=\"#9ca3af\" stroke-width=\"0.6\"/>\n"));
    for (i, s) in c.series.iter().enumerate() {
        let pts: Vec<String> = s
            .points
            .iter()
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|&(x, y)| format!("{:.1},{:.1}", px(x), py(y)))
            .collect();
        o.push_str(&format!(
            "<polyline points=\"{}\" fill=\"none\" stroke=\"#{:06x}\" stroke-width=\"1.4\"/>\n",
            pts.join(" "),
            PALETTE[i % 8]
        ));
    }
    for m in &c.markers {
        o.push_str(&format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"2.6\" fill=\"#f28e2b\"/><text x=\"{:.1}\" y=\"{:.1}\" fill=\"#11151b\">{}</text>\n", px(m.x), py(m.y), px(m.x) + 4.0, py(m.y) - 4.0, esc(&m.label)));
    }
    o.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#11151b\">{}</text>\n",
        ml + pw / 2.0,
        mt + ph + 28.0,
        esc(&c.x_label)
    ));
    o.push_str(&format!("<text transform=\"translate(12 {:.1}) rotate(-90)\" text-anchor=\"middle\" fill=\"#11151b\">{}</text>\n", mt + ph / 2.0, esc(&c.y_label)));
    // legend
    let mut lx = ml;
    let mut ly = h - 18.0;
    for (i, s) in c.series.iter().enumerate() {
        let wlab = 18.0 + s.name.chars().count() as f64 * 5.0 + 10.0;
        if lx + wlab > w - mr {
            lx = ml;
            ly += 11.0;
        }
        o.push_str(&format!("<line x1=\"{lx:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#{:06x}\" stroke-width=\"1.6\"/><text x=\"{:.1}\" y=\"{ly:.1}\" fill=\"#11151b\">{}</text>\n", ly - 3.0, lx + 14.0, ly - 3.0, PALETTE[i % 8], lx + 18.0, esc(&s.name)));
        lx += wlab;
    }
    o.push_str("</svg>\n");
    o
}
