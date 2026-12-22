//! FICTIONAL example compute module for ALDER. Source of gust.wasm. Build from this folder with:
//!
//!     rustc --edition 2021 --target wasm32-unknown-unknown --crate-type cdylib \
//!         -C opt-level=z -C lto -C panic=abort -C strip=symbols -o gust.wasm gust.rs
//!
//! It stands in for a company algorithm that needs a loop, so it cannot be a plugin expression:
//! the plunge response of a rigid aircraft to a one-minus-cosine gust with a gradient distance of
//! 12.5 mean geometric chords, using quasi-steady lift (no Wagner or Kussner lag):
//!
//!     dw/dt = k (w_g - w),    k = rho0 V a S / (2 m)
//!     w_g   = U/2 (1 - cos(pi V t / H)),    0 <= t <= 2 H / V
//!     n     = 1 + max(dw/dt) / g
//!
//! All numbers are SI base units, as ALDER sends them. No imports, no dependencies.

const RHO0: f64 = 1.225;
const G0: f64 = 9.80665;
const STEPS: u32 = 1000;

/// Peak load factor and the time it occurs.
fn peak(mass: f64, s: f64, span: f64, a: f64, v: f64, ude: f64) -> (f64, f64) {
    let k = RHO0 * v * a * s / (2.0 * mass);
    let h = 12.5 * s / span;
    let omega = core::f64::consts::PI * v / h;
    let gust = |t: f64| 0.5 * ude * (1.0 - (omega * t).cos());
    let dt = 2.0 * h / v / f64::from(STEPS);
    let (mut w, mut best, mut t_best) = (0.0, 0.0, 0.0);
    for i in 0..STEPS {
        let t = f64::from(i) * dt;
        // Classical fourth order Runge-Kutta.
        let k1 = k * (gust(t) - w);
        let k2 = k * (gust(t + 0.5 * dt) - (w + 0.5 * dt * k1));
        let k3 = k * (gust(t + 0.5 * dt) - (w + 0.5 * dt * k2));
        let k4 = k * (gust(t + dt) - (w + dt * k3));
        if k1 > best {
            best = k1;
            t_best = t;
        }
        w += dt / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
    }
    (1.0 + best / G0, t_best)
}

/// The number after `"name":` in ALDER's input message.
fn number(json: &str, name: &str) -> Option<f64> {
    let key = format!("\"{name}\":");
    let rest = &json[json.find(&key)? + key.len()..];
    let end = rest.find([',', '}'])?;
    rest[..end].trim().parse().ok()
}

fn answer(json: &str) -> Option<String> {
    let (n, t) = peak(
        number(json, "mtow_kg")?,
        number(json, "wing_area_m2")?,
        number(json, "wing_span_m")?,
        number(json, "cl_alpha_per_rad")?,
        number(json, "vc_eas_ms")?,
        number(json, "ude_vc")?,
    );
    Some(format!("{{\"outputs\":{{\"n_vc\":{n},\"t_peak_s\":{t}}}}}"))
}

// Each call runs in a fresh instance, so the buffers are never freed.

#[no_mangle]
pub extern "C" fn alloc(len: i32) -> i32 {
    let buf = vec![0u8; len.max(0) as usize].leak();
    buf.as_mut_ptr() as i32
}

/// # Safety
/// `ptr` and `len` are the buffer ALDER got from `alloc` and filled.
#[no_mangle]
pub unsafe extern "C" fn compute(ptr: i32, len: i32) -> i64 {
    let input = core::slice::from_raw_parts(ptr as *const u8, len as usize);
    // A missing input gives an empty answer, which ALDER reports as a missing output.
    let out = core::str::from_utf8(input)
        .ok()
        .and_then(answer)
        .unwrap_or_else(|| "{\"outputs\":{}}".to_string())
        .into_bytes()
        .leak();
    ((out.as_ptr() as u64) << 32 | out.len() as u64) as i64
}
