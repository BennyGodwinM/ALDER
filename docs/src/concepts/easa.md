# EASA CS-23 and CS-25

Set `cert_basis = "cs25"` or `"cs23"` and name the amendment. Every command that computes loads for
`far25` or `far23` then computes them for the CS basis (water loads on `cs25` excepted, see
[what is not computed](#what-cs-asks-for-that-alder-does-not-compute)), and the clauses in the
output, the reports, their JSON files and the app are CS paragraph numbers. Records of which printed
pages ALDER read keep naming the US rule where that is the text that was read. A few numbers that
ALDER has not matched to a CS text (the fitting factor, 23.625 and 25.625) are printed without a
prefix. CS and 14 CFR share their paragraph numbers, so the method
is the same unless the table below says otherwise.

```toml
[aircraft]
cert_basis = "cs23"
cert_amendment = "CS-23 Amdt 4"
```

## Which text is used

| Basis and amendment | How ALDER computes it |
| --- | --- |
| `cs25` | CS-25 Amendment 28. Other amendments are computed the same way, with a warning. |
| `cs23`, Amdt 4 or earlier | The prescriptive CS-23 paragraphs, compared with Amendment 4. Earlier amendments get a warning. |
| `cs23`, Amdt 5 or 6 | Performance based (CS 23.2000 onwards). Loads follow the **AMC2** route of AMC & GM Issue 5, which accepts the CS-23 Amendment 4 paragraphs as means of compliance. It applies up to 19 passenger seats and 8,618 kg. |

AMC1 of the performance-based CS-23 is ASTM F3116 and related standards. ALDER does not have their
text, so it does not compute that route. A company that owns the standards can add their
requirements with a [plugin](../plugins/design.md).

An amendment that is not a CS-23 one (for example `"Amdt 23-64"`, which is 14 CFR) is an error.

## Differences applied

| Item | 14 CFR | CS |
| --- | --- | --- |
| Gust load factor, Part 23 (23.341, 23.425, 23.443) | US-unit formula with 498 | SI formula, equal to a divisor of 498.54 (increments 0.11 % smaller) |
| Pilot forces, 23.397(b) | pounds, scaled above 5,000 lb | printed newtons, scaled above 2,268 kg to 5,670 kg (8,618 kg commuter) |
| Secondary control forces, 25.405 | 133 in-lb and ((1 + R)/3) x 50 lb | printed 15 Nm and ((25.4 + R)/76.2) x 222 N, 222 to 667 N |
| Tie-down wind, 23.415(c) | 65 knots | 120 km/h |
| Appendix A weight limit | 6,000 lb | 2,722 kg |
| Appendix A, Figures A1 and A2 (gust load factors) | the FAA drawing | the CS-23 Amendment 4 drawing, which differs by up to 0.06 in n/n1; `alder appendix-a` uses it and warns where the US reading is higher |
| Appendix A, fin aspect ratio of A23.1 | h²/S | h²/2S (AMC A23.1), also where `alder controls` judges applicability |
| Appendix A, engine mount torque, A23.9(d)(2) | one condition | take-off torque with 75 % of the n1 loads, and maximum continuous torque with the n1 loads |
| Gust factor of canard and tandem wings, AMC 23.341(b) (`alder special`) | Kg of 23.341(c) | Kg = 1.2 for both surfaces; `alder vn` applies 23.341(c) unchanged and warns |
| Pressure factor, 25.365(d) | 1.33, or 1.67 above 45,000 ft | 1.33 |
| Rudder control reversal, 25.353 (`alder yaw`) | powered rudder surfaces only (Amdt 25-147) | every rudder; the loads are **ultimate** |
| Side-stick pilot forces, 25.397(d) | not in the rule | added to `alder controls` |
| Landing gear over rough ground, AMC 25.491 | not in the rule | the discrete 1.7 times static load and the 0.9, drag and side cases built on it |
| Gyroscopic couples, AMC 23.371 | as computed | doubled for a two-blade propeller (`propeller_blades`) |
| Hinge loads on dihedral tails, AMC 23.393(b) | K of 23.393 | K = 12 sqrt(4 - 3/(1 + tan² v)) on non-vertical surfaces with more than 10° dihedral |
| Water loads, 23.521 to 23.537 | as printed | same numbers; the auxiliary float side coefficient 0.25 is used and the printed 3.25 reported beside it |
| Residual strength, 23.571 to 23.573, 25.571 | as printed | same factors; 25.571(e) names bird impact only |
| System failures, 25.302 | 25.302 figures | CS-25 Appendix K25.2, same figures |
| Applicability, 23.1 | not checked | warns above 5,670 kg (normal, utility, aerobatic) or 8,618 kg (commuter), and when a commuter is not a propeller twin |

## What CS asks for that ALDER does not compute

Water loads: CS-25 has no water load requirements, so `alder water` computes nothing on `cs25`.

`alder special` and `alder appendix-a` accept `far23` and `cs23` only: Part 25 and CS-25 have no
canard, flick manoeuvre or Appendix A paragraphs.

These are stated as warnings in the results they affect:

- CS 25.302 and Appendix K factors on the flight, ground and fuselage load sets (`alder residual` applies them to the failure loads you give).
- CS 25.335(b)(1)(ii), dive speed with a high speed protection function.
- CS 25.349(a), the extra rolling conditions for electronic flight controls.
- AMC 23.405, the secondary control loads.
- AMC 25.491, the dynamic bump and runway profile analysis (only the discrete load cases are computed).
- AMC 25.341, gust gradients longer than 350 ft for large chords.
- AMC 25.509, towbarless towing.
- AMC 23.347(b), the default snap-roll conditions (`alder special` sums the flick manoeuvre data you give).
- CS 25.353 rudder control reversal with the en-route flaps extended (`alder yaw` computes the clean airplane).
- AMC 25.345(c): `alder highlift` takes one design speed per en-route flap position, not VFC and VFD separately; give VFD.
- A23.11(c)(1)(vi) of CS-23, the aileron, flap and tab chordwise distributions sketched in Appendix A Table 2.
- The T-tail rolling moment from asymmetric and lateral gust flow.

The CS pages behind each equation were read as rendered images; reports name the document and
page. This checks the transcription, not the results, which have no independent validation.
