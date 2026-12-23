//! MIL-A-8860B(AS) general specification (20 May 1987, Navy version): design gross weights (6.3.2), the takeoff and
//! landing-approach limit speed (6.3.3.8), and the general strength rules (3.1.3, 3.1.10, 3.2.1).
//!
//! Read from the page images (printed pp. 4, 6, 7 and 10 to 13). The weights are sums over the user's weight items;
//! how the items split into "external stores", "usable fuel" and so on where the text does not say is stated in the
//! output.

use serde::{Deserialize, Serialize};

/// 3.1.3 ultimate factor of safety.
pub const ULTIMATE_FACTOR: f64 = 1.5;
/// 3.2.1.1 smallest margin of safety of a casting designed with MIL-HDBK-5 "A" values.
pub const CASTING_MARGIN_MIN: f64 = 0.33;

/// Airplane model type, 6.3.1.6.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum ModelType {
    Va,
    Vc,
    Ve,
    Vf,
    Vo,
    Vp,
    Vr,
    Vs,
    Vt,
    Vu,
    Vw,
}

impl ModelType {
    /// 6.3.2.2: these take the full basic mission takeoff weight as the basic flight design weight.
    fn full_basic_mission(self) -> bool {
        matches!(
            self,
            Self::Vt | Self::Vp | Self::Vs | Self::Ve | Self::Vu | Self::Vc | Self::Vr
        )
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Jet,
    Turboprop,
    Reciprocating,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Airplane {
    pub model: ModelType,
    pub engine: Engine,
    #[serde(default)]
    pub carrier_based: bool,
    /// Carrier-based primary or basic trainer (6.3.2.4).
    #[serde(default)]
    pub primary_or_basic_trainer: bool,
}

/// Weight items, kg. Unused items are zero.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weights {
    /// Weight empty (MIL-STD-1374).
    pub empty_kg: f64,
    /// Total crew.
    pub crew_kg: f64,
    /// Minimum crew.
    pub minimum_crew_kg: f64,
    /// Oil at full load.
    #[serde(default)]
    pub oil_kg: f64,
    /// Oil consistent with 5 % internal fuel.
    #[serde(default)]
    pub oil_for_5_percent_fuel_kg: f64,
    /// Maximum internal takeoff fuel.
    pub internal_fuel_kg: f64,
    /// Other internal load: cargo, passengers, internal stores, guns and ammunition.
    #[serde(default)]
    pub internal_load_kg: f64,
    /// Missiles and special weapons carried externally (kept for a carrier landing).
    #[serde(default)]
    pub external_missiles_kg: f64,
    /// Other external stores.
    #[serde(default)]
    pub other_external_stores_kg: f64,
    #[serde(default)]
    pub external_fuel_kg: f64,
    /// Empty external tanks.
    #[serde(default)]
    pub external_tanks_kg: f64,
    /// Takeoff gross weight with the basic mission useful load.
    pub basic_mission_takeoff_kg: f64,
    /// Fuel for a 20 minute sea-level loiter, all engines (6.3.2.4).
    #[serde(default)]
    pub loiter_20_min_fuel_kg: Option<f64>,
    /// Fuel for 10 minutes at static normal thrust at sea level (6.3.2.4).
    #[serde(default)]
    pub static_10_min_fuel_kg: Option<f64>,
    /// 6.3.2.6 items.
    #[serde(default)]
    pub assist_takeoff_fuel_kg: f64,
    #[serde(default)]
    pub droppable_fuel_and_tanks_kg: f64,
    #[serde(default)]
    pub dumpable_fuel_kg: f64,
    #[serde(default)]
    pub expended_at_takeoff_kg: f64,
}

/// The three candidates of 6.3.3.8 (all EAS, m/s).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Speeds {
    /// Fastest speed attainable without going above 200 ft while changing from takeoff to basic configuration.
    pub max_below_200_ft_ms: f64,
    /// Best climb speed at sea level.
    pub best_climb_sea_level_ms: f64,
    /// Stalling speed in the basic configuration.
    pub vs_basic_ms: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Casting {
    pub name: String,
    /// Margins of safety with "A" values, at limit and at ultimate.
    pub margin_limit: f64,
    pub margin_ultimate: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Composite {
    pub name: String,
    pub average: f64,
    pub b_value: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SingleFailure {
    pub name: String,
    /// Strength left after the failure, divided by the limit load of the flight design conditions.
    pub residual_factor: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub airplane: Airplane,
    pub weights: Weights,
    #[serde(default)]
    pub limit_speed: Option<Speeds>,
    #[serde(default)]
    pub castings: Vec<Casting>,
    #[serde(default)]
    pub composites: Vec<Composite>,
    #[serde(default)]
    pub single_failures: Vec<SingleFailure>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Weight {
    pub clause: &'static str,
    pub name: &'static str,
    pub kg: f64,
    /// What the weight is used for.
    pub used_for: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub clause: &'static str,
    pub item: String,
    pub detail: String,
    pub pass: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Output {
    pub weights: Vec<Weight>,
    /// 6.3.3.8, m/s EAS, and which candidate governs.
    pub limit_speed_eas_ms: Option<(f64, &'static str)>,
    pub ultimate_factor: f64,
    pub checks: Vec<Check>,
    pub assumptions: Vec<String>,
}

impl Output {
    pub fn all_pass(&self) -> bool {
        self.checks.iter().all(|c| c.pass)
    }
}

pub fn parse(text: &str) -> Result<Input, String> {
    crate::input::check_toml(text)?;
    toml::from_str(text).map_err(|e| format!("could not read the MIL-A-8860B input file: {e}"))
}

fn check_weights(w: &Weights) -> Result<(), String> {
    let all = [
        ("empty_kg", w.empty_kg),
        ("crew_kg", w.crew_kg),
        ("minimum_crew_kg", w.minimum_crew_kg),
        ("oil_kg", w.oil_kg),
        ("oil_for_5_percent_fuel_kg", w.oil_for_5_percent_fuel_kg),
        ("internal_fuel_kg", w.internal_fuel_kg),
        ("internal_load_kg", w.internal_load_kg),
        ("external_missiles_kg", w.external_missiles_kg),
        ("other_external_stores_kg", w.other_external_stores_kg),
        ("external_fuel_kg", w.external_fuel_kg),
        ("external_tanks_kg", w.external_tanks_kg),
        ("basic_mission_takeoff_kg", w.basic_mission_takeoff_kg),
        ("assist_takeoff_fuel_kg", w.assist_takeoff_fuel_kg),
        ("droppable_fuel_and_tanks_kg", w.droppable_fuel_and_tanks_kg),
        ("dumpable_fuel_kg", w.dumpable_fuel_kg),
        ("expended_at_takeoff_kg", w.expended_at_takeoff_kg),
    ];
    if let Some((n, _)) = all.iter().find(|(_, v)| !(v.is_finite() && *v >= 0.0)) {
        return Err(format!("weights.{n} must be zero or above"));
    }
    for (n, v) in [
        ("loiter_20_min_fuel_kg", w.loiter_20_min_fuel_kg),
        ("static_10_min_fuel_kg", w.static_10_min_fuel_kg),
    ] {
        if v.is_some_and(|v| !(v.is_finite() && v >= 0.0)) {
            return Err(format!("weights.{n} must be zero or above"));
        }
    }
    if w.empty_kg <= 0.0 || w.basic_mission_takeoff_kg <= 0.0 {
        return Err("weights.empty_kg and basic_mission_takeoff_kg must be above zero".into());
    }
    if w.minimum_crew_kg > w.crew_kg {
        return Err("weights.minimum_crew_kg cannot be above crew_kg".into());
    }
    Ok(())
}

pub fn compute(i: &Input) -> Result<Output, String> {
    let (a, w) = (&i.airplane, &i.weights);
    check_weights(w)?;
    let mut assumptions = Vec::new();
    let external_stores = w.external_missiles_kg
        + w.other_external_stores_kg
        + w.external_tanks_kg
        + w.external_fuel_kg;
    let max = w.empty_kg
        + w.crew_kg
        + w.oil_kg
        + w.internal_fuel_kg
        + w.internal_load_kg
        + external_stores;

    let mut weights = Vec::new();
    let mut add = |clause, name, kg, used_for| {
        weights.push(Weight {
            clause,
            name,
            kg,
            used_for,
        })
    };
    add(
        "6.3.2.1",
        "minimum flying gross weight",
        w.empty_kg + 0.05 * w.internal_fuel_kg + w.oil_for_5_percent_fuel_kg + w.minimum_crew_kg,
        "lower bound of the weights to check",
    );
    add(
        "6.3.2.1",
        "minimum flying gross weight, zero fuel",
        w.empty_kg + w.minimum_crew_kg,
        "flying qualities, flutter, divergence and other aeroelastic checks",
    );
    let basic = if a.model.full_basic_mission() {
        w.basic_mission_takeoff_kg
    } else {
        w.basic_mission_takeoff_kg - 0.4 * w.internal_fuel_kg
    };
    add(
        "6.3.2.2",
        "basic flight design gross weight",
        basic,
        "flight loads",
    );
    add(
        "6.3.2.3",
        "maximum design gross weight",
        max,
        "ground, catapult, takeoff, refuelling, wheel jacking, flutter and takeoff-weight flight loads",
    );

    if a.carrier_based {
        let kg = if a.primary_or_basic_trainer {
            max
        } else {
            let without_stores = max - w.other_external_stores_kg;
            let takeoff_fuel = w.internal_fuel_kg + w.external_fuel_kg;
            if a.engine == Engine::Reciprocating {
                assumptions.push("6.3.2.4: for a reciprocating engine 60 % of the takeoff usable fuel (internal and external) is removed; empty tanks stay.".into());
                without_stores - 0.6 * takeoff_fuel
            } else {
                let loiter = w.loiter_20_min_fuel_kg.ok_or(
                    "weights.loiter_20_min_fuel_kg is needed for the carrier landing weight",
                )?;
                let thrust = w.static_10_min_fuel_kg.ok_or(
                    "weights.static_10_min_fuel_kg is needed for the carrier landing weight",
                )?;
                let reserve = (loiter + 0.05 * takeoff_fuel + thrust).min(takeoff_fuel);
                assumptions.push("6.3.2.4: the reserve is the 20 minute loiter fuel, 5 % of the takeoff fuel (internal and external) and the 10 minute static-thrust fuel; external tanks are empty, missiles and internal load stay.".into());
                without_stores - takeoff_fuel + reserve
            }
        };
        add(
            "6.3.2.4",
            "carrier landing design gross weight",
            kg,
            "arrested landing, barricade and shipboard securing",
        );
    }

    let landing = if a.model == ModelType::Vt {
        assumptions.push("6.3.2.5 and 6.3.2.7: \"external stores\" counts missiles, other stores, tanks and their fuel.".into());
        max - external_stores
    } else {
        max - w.external_fuel_kg - 0.6 * w.internal_fuel_kg
    };
    add(
        "6.3.2.5",
        "landplane landing design gross weight",
        landing,
        "landings ashore, field arrest and jacking other than wheel jacking",
    );
    add(
        "6.3.2.6",
        "maximum landplane landing design gross weight",
        max - w.assist_takeoff_fuel_kg
            - w.droppable_fuel_and_tanks_kg
            - w.dumpable_fuel_kg
            - w.expended_at_takeoff_kg,
        "landings ashore at the highest weight",
    );
    if a.model != ModelType::Vt {
        assumptions.push(
            "6.3.2.7: \"external stores\" counts missiles, other stores, tanks and their fuel."
                .into(),
        );
    }
    add(
        "6.3.2.7",
        "hoisting design gross weight",
        max - w.crew_kg - external_stores,
        "hoisting",
    );
    if let Some(x) = weights.iter().find(|x| x.kg <= 0.0) {
        return Err(format!(
            "the {} is not above zero; check the weight items",
            x.name
        ));
    }
    assumptions.push("6.3.2: each loading condition applies at the listed weight and at every lesser weight down to minimum flying weight where the loads are critical.".into());

    let limit_speed = match &i.limit_speed {
        Some(s) => {
            for (n, v) in [
                ("max_below_200_ft_ms", s.max_below_200_ft_ms),
                ("best_climb_sea_level_ms", s.best_climb_sea_level_ms),
                ("vs_basic_ms", s.vs_basic_ms),
            ] {
                if !(v.is_finite() && v > 0.0) {
                    return Err(format!("limit_speed.{n} must be above zero"));
                }
            }
            let c = [
                (
                    1.2 * s.max_below_200_ft_ms,
                    "1.2 x the fastest speed below 200 ft",
                ),
                (
                    1.2 * s.best_climb_sea_level_ms,
                    "1.2 x the best climb speed",
                ),
                (1.75 * s.vs_basic_ms, "1.75 x VS basic"),
            ];
            let best = c
                .iter()
                .copied()
                .fold(c[0], |b, x| if x.0 > b.0 { x } else { b });
            assumptions
                .push("6.3.3.8: the speeds are taken at the maximum design gross weight.".into());
            Some(best)
        }
        None => None,
    };

    let mut checks = Vec::new();
    for c in &i.castings {
        if !(c.margin_limit.is_finite() && c.margin_ultimate.is_finite()) {
            return Err(format!("casting '{}' needs finite margins", c.name));
        }
        checks.push(Check {
            clause: "3.2.1.1",
            item: c.name.clone(),
            detail: format!(
                "casting margin of safety {:.2} at limit and {:.2} at ultimate, at least {CASTING_MARGIN_MIN} with \"A\" values",
                c.margin_limit, c.margin_ultimate
            ),
            pass: c.margin_limit >= CASTING_MARGIN_MIN && c.margin_ultimate >= CASTING_MARGIN_MIN,
        });
    }
    for c in &i.composites {
        if !(c.average.is_finite() && c.average > 0.0 && c.b_value.is_finite() && c.b_value > 0.0) {
            return Err(format!("composite '{}' needs positive values", c.name));
        }
        let allow = 0.85 * c.average.min(c.b_value);
        checks.push(Check {
            clause: "3.2.1",
            item: c.name.clone(),
            detail: format!(
                "design allowable {allow:.1} (85 % of the lesser of average {} and B value {}), your units",
                c.average, c.b_value
            ),
            pass: true,
        });
    }
    if !i.composites.is_empty() {
        assumptions.push("3.2.1: \"eighty-five percent of the average values or of the B values, whichever is less\" is read as 85 % of the lesser of the two.".into());
    }
    for f in &i.single_failures {
        if !(f.residual_factor.is_finite() && f.residual_factor >= 0.0) {
            return Err(format!(
                "failure '{}' needs a residual_factor of zero or above",
                f.name
            ));
        }
        checks.push(Check {
            clause: "3.1.10",
            item: f.name.clone(),
            detail: format!(
                "strength after this single failure {:.2} x limit (fail-safe floor 1.0)",
                f.residual_factor
            ),
            pass: f.residual_factor >= 1.0,
        });
    }
    if !i.single_failures.is_empty() {
        assumptions.push("3.1.10: ALDER's reading of the fail-safe rule is that no single structural failure may take the factor on limit load for flight design conditions below 1.0.".into());
    }
    Ok(Output {
        weights,
        limit_speed_eas_ms: limit_speed,
        ultimate_factor: ULTIMATE_FACTOR,
        checks,
        assumptions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "
[airplane]
model = \"VF\"
engine = \"jet\"
carrier_based = true
[weights]
empty_kg = 10000
crew_kg = 100
minimum_crew_kg = 100
oil_kg = 50
oil_for_5_percent_fuel_kg = 20
internal_fuel_kg = 4000
internal_load_kg = 500
external_missiles_kg = 300
other_external_stores_kg = 1000
external_fuel_kg = 1000
external_tanks_kg = 200
basic_mission_takeoff_kg = 15000
loiter_20_min_fuel_kg = 600
static_10_min_fuel_kg = 300
droppable_fuel_and_tanks_kg = 1200
";

    fn kg(o: &Output, clause: &str) -> f64 {
        o.weights.iter().find(|w| w.clause == clause).unwrap().kg
    }

    #[test]
    fn design_weights_for_a_carrier_fighter() {
        let o = compute(&parse(BASE).unwrap()).unwrap();
        // Maximum: 10000+100+50+4000+500+300+1000+200+1000 = 17150.
        assert_eq!(kg(&o, "6.3.2.3"), 17150.0);
        assert_eq!(kg(&o, "6.3.2.1"), 10000.0 + 200.0 + 20.0 + 100.0);
        assert_eq!(kg(&o, "6.3.2.2"), 15000.0 - 1600.0);
        // Carrier: minus other stores 1000 and takeoff fuel 5000, plus reserve 600+250+300.
        assert_eq!(kg(&o, "6.3.2.4"), 17150.0 - 1000.0 - 5000.0 + 1150.0);
        assert_eq!(kg(&o, "6.3.2.5"), 17150.0 - 1000.0 - 2400.0);
        assert_eq!(kg(&o, "6.3.2.6"), 17150.0 - 1200.0);
        assert_eq!(kg(&o, "6.3.2.7"), 17150.0 - 100.0 - 2500.0);
    }

    #[test]
    fn trainers_and_cargo_types() {
        let t = BASE.replace("VF", "VT").replace("carrier_based = true", "");
        let o = compute(&parse(&t).unwrap()).unwrap();
        assert_eq!(kg(&o, "6.3.2.2"), 15000.0);
        assert_eq!(kg(&o, "6.3.2.5"), 17150.0 - 2500.0);
    }

    #[test]
    fn limit_speed_takes_the_highest() {
        let t = format!(
            "{BASE}[limit_speed]\nmax_below_200_ft_ms = 100\nbest_climb_sea_level_ms = 90\nvs_basic_ms = 80\n"
        );
        let o = compute(&parse(&t).unwrap()).unwrap();
        assert_eq!(o.limit_speed_eas_ms.unwrap().0, 140.0);
    }

    #[test]
    fn strength_checks() {
        let t = format!(
            "{BASE}[[castings]]\nname=\"fitting\"\nmargin_limit=0.5\nmargin_ultimate=0.2\n[[composites]]\nname=\"skin\"\naverage=500\nb_value=450\n[[single_failures]]\nname=\"bolt\"\nresidual_factor=1.1\n"
        );
        let o = compute(&parse(&t).unwrap()).unwrap();
        assert!(!o.all_pass());
        assert!(!o.checks[0].pass);
        assert!(o.checks[1].detail.contains("382.5"));
        assert!(o.checks[2].pass);
    }

    #[test]
    fn carrier_landing_needs_reserve_fuel() {
        let t = BASE.replace("loiter_20_min_fuel_kg = 600", "");
        assert!(compute(&parse(&t).unwrap()).is_err());
    }
}
