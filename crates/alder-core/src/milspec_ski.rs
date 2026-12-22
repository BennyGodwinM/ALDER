//! MIL-A-8863C(AS) 3.14.4 load distribution on skis, Navy version: Figure 11 (lengthwise shapes A to G) and Figure 12
//! (treadwise), read from the page images (printed pp. 29 and 31).
//!
//! Each shape of Figure 11 is taken as drawn: straight sides over the ski length `X`, D and E over half of it.
//! `x` is measured from the left end of the figure; the figure does not say which end is forward, and the mirrored
//! pairs (A and B, D and E) cover both.
//!
//! Treadwise: Figure 12 is a trapezoid with `2P` on one edge and `P` on the other. 3.14.4(b) says that for rolled
//! landings "the distribution shown on Figure 12 shall be 3 to 1 from edge to edge" (the text and the figure differ),
//! and refers the treadwise distribution of the other conditions to Figure 11, which is a lengthwise figure. ALDER
//! therefore takes the edge-load ratio as an input, [`DEFAULT_RATIO`] (the more severe) unless you choose 2.

/// Edge-to-edge load ratio used unless another is chosen: 3 to 1 (3.14.4(b) text), more severe than the 2 to 1 of Figure 12.
pub const DEFAULT_RATIO: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
}

pub const SHAPES: [Shape; 7] = [
    Shape::A,
    Shape::B,
    Shape::C,
    Shape::D,
    Shape::E,
    Shape::F,
    Shape::G,
];

impl Shape {
    pub fn description(self) -> &'static str {
        match self {
            Self::A => "triangle, peak at x = 0",
            Self::B => "triangle, peak at x = X",
            Self::C => "uniform",
            Self::D => "triangle over 0 to X/2, peak at x = 0",
            Self::E => "triangle over X/2 to X, peak at x = X",
            Self::F => "two triangles, peaks at both ends, zero at X/2",
            Self::G => "one triangle, peak at X/2",
        }
    }

    /// Peak intensity divided by `W / X`, and the resultant position divided by `X`.
    pub fn factors(self) -> (f64, f64) {
        match self {
            Self::A => (2.0, 1.0 / 3.0),
            Self::B => (2.0, 2.0 / 3.0),
            Self::C => (1.0, 0.5),
            Self::D => (4.0, 1.0 / 6.0),
            Self::E => (4.0, 5.0 / 6.0),
            Self::F => (2.0, 0.5),
            Self::G => (2.0, 0.5),
        }
    }

    /// Intensity divided by `W / X` at `s = x / X` (0 to 1).
    pub fn ordinate(self, s: f64) -> f64 {
        match self {
            Self::A => 2.0 * (1.0 - s),
            Self::B => 2.0 * s,
            Self::C => 1.0,
            Self::D => 4.0 * (1.0 - 2.0 * s).max(0.0),
            Self::E => 4.0 * (2.0 * s - 1.0).max(0.0),
            Self::F => 2.0 * (1.0 - 2.0 * s).abs(),
            Self::G => 2.0 * (1.0 - (1.0 - 2.0 * s).abs()),
        }
    }
}

/// Offset of the resultant from the ski centreline, toward the heavier edge, for an edge-load ratio `k` to 1 over the
/// width `b`: `b (k - 1) / (6 (k + 1))`.
pub fn treadwise_offset_m(ratio: f64, width_m: f64) -> f64 {
    width_m * (ratio - 1.0) / (6.0 * (ratio + 1.0))
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkiShape {
    pub shape: Shape,
    /// Line load N/m at x/X = 0, 1/4, 1/2, 3/4, 1.
    pub line_n_m: [f64; 5],
    pub peak_n_m: f64,
    /// Peak pressure on the heavier edge, Pa.
    pub peak_pa: f64,
    pub x_resultant_m: f64,
    /// Load times `(x_resultant - x_pivot)`.
    pub moment_nm: f64,
}

/// The seven shapes for one load component `load_n` (vertical, drag or side) on a ski of length `length_m` and width
/// `width_m`, with moments about `x_pivot_m` from the left end.
pub fn distributions(
    load_n: f64,
    length_m: f64,
    width_m: f64,
    x_pivot_m: f64,
    ratio: f64,
) -> Vec<SkiShape> {
    let unit = load_n / length_m;
    SHAPES
        .iter()
        .map(|&shape| {
            let (peak, centroid) = shape.factors();
            let mut line = [0.0; 5];
            for (i, v) in line.iter_mut().enumerate() {
                *v = unit * shape.ordinate(i as f64 / 4.0);
            }
            let x = centroid * length_m;
            SkiShape {
                shape,
                line_n_m: line,
                peak_n_m: peak * unit,
                peak_pa: peak * unit / width_m * 2.0 * ratio / (ratio + 1.0),
                x_resultant_m: x,
                moment_nm: load_n * (x - x_pivot_m),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6 * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn every_shape_integrates_to_the_load_and_its_centroid() {
        for s in SHAPES {
            let (peak, centroid) = s.factors();
            let n = 20_000;
            let (mut area, mut first, mut max) = (0.0, 0.0, 0.0_f64);
            for i in 0..n {
                let x = (i as f64 + 0.5) / n as f64;
                let w = s.ordinate(x);
                area += w / n as f64;
                first += w * x / n as f64;
                max = max.max(w);
            }
            assert!((area - 1.0).abs() < 1e-4, "{s:?} {area}");
            assert!((first / area - centroid).abs() < 1e-4, "{s:?}");
            assert!((max - peak).abs() < 1e-3, "{s:?} {max}");
        }
    }

    #[test]
    fn hand_values() {
        // 12 kN on a 3 m x 0.5 m ski, moments about mid-length.
        let d = distributions(12_000.0, 3.0, 0.5, 1.5, 3.0);
        // A: peak 2W/X = 8000 N/m, resultant at 1 m, moment 12000 * -0.5.
        close(d[0].peak_n_m, 8000.0);
        close(d[0].x_resultant_m, 1.0);
        close(d[0].moment_nm, -6000.0);
        // peak pressure: 8000 / 0.5 * 1.5 (3:1 puts 1.5 times the mean on the heavy edge).
        close(d[0].peak_pa, 24_000.0);
        // D: peak 4W/X, resultant X/6.
        close(d[3].peak_n_m, 16_000.0);
        close(d[3].x_resultant_m, 0.5);
    }

    #[test]
    fn treadwise_offsets() {
        close(treadwise_offset_m(1.0, 0.6), 0.0);
        close(treadwise_offset_m(2.0, 0.6), 0.6 / 18.0);
        close(treadwise_offset_m(3.0, 0.6), 0.05);
    }
}
