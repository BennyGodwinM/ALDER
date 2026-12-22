# Engine-failure fin loads (`alder oei`)

`alder oei` estimates the sideslip after a sudden engine failure as the yaw-only equilibrium `N / N_beta` times
the overshoot factor `f_os = 1 + exp(-pi z / sqrt(1 - z^2))`, `z` being your dutch-roll damping ratio
(MIL-A-8861B(AS) 3.3.3.5 and 3.3.3.6). The tests are in `crates/alder-core/tests/validation_oei.rs`.

The method is checked two ways: against a fuller simulation built on published derivatives, and, coarsely, against
one flight test. **No measured engine-failure fin loads were found.**

## Reference

Heffley and Jewell, *Aircraft Handling Qualities Data*, NASA CR-2144, 1972
([NTRS 19730003312](https://ntrs.nasa.gov/citations/19730003312)), Boeing 747: mass and flight conditions
(Table IX-3, printed p. 229), lateral-directional derivatives (Table IX-8, p. 234) and the rudder transfer
function factors (Table IX-10, p. 236). Their poles are reproduced from the derivatives in all ten conditions.

The reference motion is computed in the test: a step yawing moment (engine failure) on the published airplane,
either with the wings held level (sideslip and yaw) or with the ailerons fixed (sideslip, roll, yaw, bank).

**Assumed, not from the report:** engine thrust and position (the ratios below do not depend on them), fin area,
arm and lift slope (chosen so that ALDER's rudder moment equals the published one), and a 10 degree
restoring rudder.

## Peak sideslip, as a multiple of the yaw-only equilibrium `N / N_beta`

| Condition | Damping ratio (IX-10) | ALDER `f_os` | Wings level | Ailerons fixed |
| --- | --- | --- | --- | --- |
| 1: SL, M 0.198 | 0.088 | 1.758 | 1.197 | 0.432 |
| 2: SL, M 0.249 | 0.107 | 1.713 | 1.262 | 0.651 |
| 3: SL, M 0.45 | 0.126 | 1.671 | 1.452 | 1.126 |
| 4: SL, M 0.65 | 0.153 | 1.615 | 1.486 | 1.459 |
| 5: 20 000 ft, M 0.50 | 0.069 | 1.804 | 1.545 | 0.899 |
| 6: 20 000 ft, M 0.65 | 0.082 | 1.771 | 1.584 | 1.316 |
| 7: 20 000 ft, M 0.80 | 0.098 | 1.734 | 1.622 | 1.598 |
| 8: 40 000 ft, M 0.70 | 0.057 | 1.836 | 1.676 | 1.073 |
| 9: 40 000 ft, M 0.80 | 0.035 | 1.896 | 1.690 | 1.158 |
| 10: 40 000 ft, M 0.90 | 0.093 | 1.746 | 1.706 | 1.609 |

## What this shows

- **The overshoot factor is exact for the model it comes from.** For wings-level sideslip and yaw with that
  model's own damping ratio, peak over steady sideslip matches `f_os` within 0.1 %.
- **The equilibrium method is slightly high.** `N / N_beta` is 1 to 10 % above the steady sideslip of the
  wings-level model, which also has a steady yaw rate.
- **With the dutch-roll damping ratio, ALDER is conservative** in all ten conditions: by 2 to 47 % against
  wings level, and by 9 % to a factor of 4 against ailerons fixed. At low speed the airplane banks and the peak
  sideslip is much smaller. Do not read ALDER's low-speed value as accurate.
- **The yaw rate at the fin is left out** (ALDER takes the fin angle equal to the sideslip). Including it, ALDER
  still bounds the fin angle, but by only 0.4 % at condition 10. The fin arm used for this was derived as
  `N_dr / Y_dr` of the published derivatives (120 to 280 ft); the high values are implausible as a geometric
  arm, so they overstate the term.
- **3.3.3.6b, rudder start time.** Adding the restoring rudder at the maximum sideslip bounds the fin load for
  every start time from 0 to 6 s (wings level): the worst start gives 76 to 99 % of ALDER's value.

No model error was found, so the calculation is unchanged.

## Flight test: Douglas DC-3

Assadourian and Harper, *Determination of the Flying Qualities of the Douglas DC-3 Airplane*, NACA TN 3088, 1953
([NTRS 19930083829](https://ntrs.nasa.gov/citations/19930083829)). The right engine was cut in the take-off
configuration with the controls held, and the sideslip was recorded.

All three inputs of the method come from flight data, so no derivatives, inertia or thrust estimate enters. All
are **digitised** from small, faint traces:

| Quantity | Source | Value |
| --- | --- | --- |
| Rudder that holds sideslip near zero after the cut | Figure 21(b) | about 10 deg (8 to 12) |
| Sideslip per rudder deflection, steady sideslips | Figures 16 and 19 | 0.6 to 0.8 |
| Damping ratio | p. 11, half amplitude in about one cycle (in cruise) | 0.11 |

| | Peak sideslip |
| --- | --- |
| Measured, first peak without corrective control (figure 21(a)) | 9.5 deg |
| ALDER, central readings | 11.9 deg (25 % higher) |
| ALDER, low to high ends of the readings | 8.2 to 16.4 deg |

ALDER is on the high side at the central readings. The reading ranges are wide enough that it could also be 14 %
low, so this does not measure ALDER's margin. In the recording the rudder also appears to move a few degrees toward
the failed engine before the peak, which would add to the measured sideslip. The test says nothing about
`N = T |y|`, because the measured rudder already includes the windmilling propeller.

## Not validated

- Measured fin loads. A flight test report with fin load time histories after an engine cut would be needed.
- Only two airplanes (the Boeing 747 in simulation, the DC-3 in one flight test). The bound is not proven for all
  layouts.
- The yawing moment `T |y|`: windmilling drag, slipstream and thrust decay are not included. Windmilling drag
  adds to the moment, so leaving it out is **not** conservative.
- 3.3.3.5 (pull-out with one engine out): only the yaw balance `N / l`; no sideslip, bank or wing-body moments.
- `deflection_va_deg` (300 lb rudder at VA) is also used at VC, where the same force gives less rudder
  (conservative).
- The fin lift slope, sidewash and flexibility, which are your inputs or left out.
