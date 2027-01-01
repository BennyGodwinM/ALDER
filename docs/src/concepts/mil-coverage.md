# MIL specification coverage

What ALDER does for each requirement clause of section 3 of the Navy specifications it works from, and what it
does not. It is not a means of compliance. "Partial" means part of the clause is not computed.

Kind of result:

- **printed**: a formula, table value or number printed in the specification;
- **digitised**: read off a figure;
- **estimate**: ALDER's own model or reading, where the specification gives no method;
- **input**: your data, checked or passed through.

Specifications read: MIL-A-8860B(AS) 1987, MIL-A-8861B(AS) 1986 and Amendment 1 1994 (it only replaces the reference to
MIL-D-8706 with SD-8706), MIL-A-8863C(AS) 1993, MIL-A-8865B(AS) 1987, MIL-A-8866C(AS) 1987, MIL-A-8867C(AS) 1987 and
Amendment 1 1993, MIL-A-8870C(AS) 1993. MIL-A-8862 and 8864 are cancelled.
Not held, so anything they define is your input: MIL-A-8868, MIL-STD-2066 (catapult and arresting forces), MIL-A-18717,
MIL-T-81259, MIL-D-8708, SEG TDR 67-28, SEG-TR-65-04, AFFDL TR-67-140. JSSG-2006 is a blank template; see `alder jssg`
in [Load cases](load-cases.md).

The MIL V-n preset (`vn` and `loads` with `--mil-class`, `mil-flight` 3.1.13) needs `cert_basis = "none"` in the contract.

## MIL-A-8860B(AS): general requirements

| Clause | ALDER | Kind |
| --- | --- | --- |
| 3.1.2 limit, 3.1.3 ultimate loads | `mil-general` states the 1.5 factor; each command labels its loads | printed |
| 3.1.4 deformations, 3.1.5 load redistribution, 3.1.7 transient response, 3.1.8 thermal | No: need the airframe's flexible, thermal and test data | |
| 3.1.6 superimposed loads | No: residual and rigging loads are yours to add | |
| 3.1.10 fail-safe | Partial: `mil-general` checks your residual strength after each single failure | estimate (ALDER's 1.0 reading) |
| 3.1.11 store stations | No: apply the flight and ground cases to each store combination | |
| 3.2 design strength, 3.2.1 allowables | Partial: `mil-general` composite allowable and casting margin; material data are yours | printed/input |
| 3.2.2 material properties, 3.3 criteria | Not a load | |
| 3.4-3.14 loads and test references | Point to the other specifications of the series | |
| 6.3.2 design weights | `mil-general` | printed, your weight items |
| 6.3.3.8 landing and takeoff limit speed | `mil-general` | printed |

## MIL-A-8865B(AS): miscellaneous loads

| Clause | ALDER | Kind |
| --- | --- | --- |
| 3.1 limit and ultimate | Each row of `mil-misc` is labelled | printed |
| 3.2, 3.2.1 Table I, 3.2.2 crash and litter loads | `mil-misc` | printed |
| 3.3 assisted takeoff | `mil-misc` | printed |
| 3.4, 3.4.1 Table II ditching | `mil-misc` | printed |
| 3.5 floor strength | `mil-misc`; the cargo wheel test is stated only | printed |
| 3.6 Table III, 3.6.1-3.6.4 control system loads | `mil-misc` | printed |
| 3.7 Table IV tail-to-wind | `mil-misc` | printed; chordwise shape printed, constant chord unless you give stations |
| 3.8.1.1, 3.8.1.2 probe impact and gust | Partial: `mil-misc`, no mast dynamics | estimate |
| 3.8.1.3, 3.8.1.4, 3.8.2 probe, tanker, boom loads | `mil-misc`; slipway air loads are yours | printed |
| 3.9 external stores | `mil-misc` | printed |
| 3.10 parachute brakes | `mil-misc`, drag from your Cd S | estimate; the 2 ft/s gust is as printed |

## MIL-A-8867C(AS) with Amendment 1: ground tests

| Clause | ALDER | Kind |
| --- | --- | --- |
| 3.1, 3.2 specimens and development tests | No: procedure | |
| 3.3, 3.3.1 full-scale tests and order | `mil-test` articles, order, completion dates | printed; flight split is ALDER's |
| 3.3.4.4 load steps, 3.3.4.5.1 composites, 3.3.6 results | `mil-test` steps and checks of your results | printed/input |
| 3.3.4.5 environment, 3.3.4.6, 3.3.4.9, 3.3.4.10 | No: your profiles and test observations | |
| 3.4.1 Tables I to IX | `mil-test` static test matrix | printed |
| 3.4.3, 3.6.2, 3.7.1.12 proof and pressure | `mil-test` | printed factors, your loads |
| 3.4.2, 3.6.1, 3.6.3 gust response, sealing, wind tunnel | No: no values printed | |
| 3.5 Table X drop tests | `mil-test`; the multivariate envelope is not printed | printed |
| 3.7.1 fatigue, 3.7.1.14 Table XI repeated landings, 3.7.1.6.1 empennage | `mil-test`; test loads come from your spectra | printed/input |
| 3.8, 3.9 | Deleted by Amendment 1 (see 8870C 4.3) | |

## MIL-A-8861B(AS): flight loads

| Clause | ALDER | Kind |
| --- | --- | --- |
| 3.1.1 gross weight, Table I | `vn --mil-class`, `--mil-basic-kg` | printed |
| 3.1.1.1 weight distributions | Partial: the contract's loading conditions; you supply the arrangements | input |
| 3.1.2, 3.1.2.1 CG positions, ballast | `mil-cg` | printed |
| 3.1.3 aerodynamic configurations | No: needs aerodynamic data for each configuration | |
| 3.1.3.1 stores | Partial: `mil-stores` lists carriage states (for flutter), `mil-cg` asymmetry; release and ejection need a dynamic analysis | |
| 3.1.4 airspeeds, 3.1.6 power | Contract speeds and thrust | input |
| 3.1.5 altitudes | Partial: V-n is at sea level; `mil-gust` takes altitudes | |
| 3.1.7 pressurization | `mil-flight` | printed |
| 3.1.8 airload distributions | No: needs approved aerodynamic data (the wing loads of `loads` are ALDER's own method) | |
| 3.1.9, 3.1.10 surface, door and gear positions | No: needs aerodynamic data by position | |
| 3.1.11 control surface torque | No: needs hinge moment distributions | |
| 3.1.12 tab loads | `mil-flight`, load at VL from your CN-delta | estimate |
| 3.1.13 unsymmetrical horizontal tail | `mil-flight`: (1 +- x) split of balancing loads, sideslip rolling moment. Apply x to `pitch` tail loads yourself | printed; balancing load is an estimate |
| 3.1.14 fail-safe, 3.1.16 access closures | No: structural design and test | |
| 3.1.15 automated flight control | No: needs the control laws and failure modes | |
| 3.2.1 balanced manoeuvre, Figure 2 | `vn --mil-class` (K on the positive stall line), `loads`; sea level, clean only | printed |
| 3.2.2 a-d accelerated pitch | `pitch`; e (augmented systems) no | estimate |
| 3.2.2.1 low speed pitch | `pitch` | estimate |
| 3.2.2.2 vertical translation | `mil-translate` | estimate |
| 3.2.3 take-off and approach pull-outs | Partial: the VLF point is listed; no flap airloads | printed |
| 3.2.4 wing sweep | No: no variable sweep in the contract | |
| 3.3.1, 3.3.2 rolls: initiation, steady roll and check | `roll --mil-class` (rigid wing, step control input, no yaw or pitch coupling) | estimate |
| 3.3.1.3, 3.3.1.4 augmented and demonstration manoeuvres | No: needs control laws, MIL-D-8708 | |
| 3.3.3.1-3.3.3.4 sideslip, rudder kicks | `yaw` | estimate |
| 3.3.3.5, 3.3.3.6 engine out, engine failure | `oei` | estimate |
| 3.3.3.7 unsymmetrical thrust recovery | No: needs the thrust vectoring schedule and recovery law | |
| 3.3.3.8 direct side force | `mil-flight` | estimate |
| 3.3.3.9 evasive manoeuvres | No: no condition is defined | |
| 3.4 spins, Table II | Partial: `spin`, inertia loads only; airloads are yours | printed |
| 3.5.1, 3.5.1.1 discrete gust, Figure 4 | `mil-gust` (wing load factor, tail loads), V-n gust points | printed formulas; slopes and downwash estimates unless given |
| 3.5.1.2 low altitude, 3.5.1.3 aerial delivery | `mil-gust --low-altitude`, `--vad-ms` | printed |
| 3.5.2 A and N0 | Partial: `turbulence` (Part 25 contract, L = 2500 ft) | estimate |
| 3.5.2.1 rational probability, 3.5.2.4 contour flying | No: needs SEG TDR 67-28, SEG-TR-65-04, mission profiles | |
| 3.5.2.2, 3.5.2.3 design envelope, spectrum | Partial: `mil-gust` gives Yd/A and L; A comes from a dynamic analysis | printed |
| 3.6 workmanship | Not a load | |

## MIL-A-8863C(AS): ground loads

| Clause | ALDER | Kind |
| --- | --- | --- |
| 3.1 weights | your masses; design weights from `alder mil-general` | input |
| 3.2 weight distribution and CG | `mil-cg`; 3.2c prints 15 % MAC against 1.5 % in 8861B, both reported | printed |
| 3.3 limit and ultimate, 3.5 thrust, 3.6 types | Followed by the commands (barricade ultimate, the rest limit) | |
| 3.4 balance of forces | Partial: static balance only; flexible dynamic analyses are yours | |
| 3.7 arresting and catapult forces | MIL-STD-2066 (not held) | input |
| 3.8 servicing | `mil-supplement` | printed |
| 3.9 field roughness, Figure 1; 3.10.2 field take-off | `mil-field` | digitised/printed contours; loads estimate |
| 3.10.1.1, 3.11.3.6 deck reactions | `mil-deck` | digitised |
| 3.10.1.2 holdback | `mil-gear` (buffing, tensioning, release) | printed |
| 3.10.1.3, 3.10.1.4 tow force, load factor | `mil-gear` | printed, input forces |
| 3.10.1.5, 3.10.1.6 catapult run, before launch | No: needs deck geometry, jet exhaust, fold geometry and a flexible dynamic analysis | |
| 3.11.1 friction, 3.11.2 landing types | Inputs to your dynamic analysis; types select Table I columns | input |
| 3.11.3.1 multivariate impact conditions, Table I | `mil-multivariate` (a sample of the constant-PT surface), `mil-landing`; the dynamic analysis of each case is yours | printed; sampling is ALDER's |
| 3.11.3.2 drop test conditions | `mil-drop` | printed, energy estimate |
| 3.11.3.3 free-flight, 3.11.3.4 taxi-in | Partial: `mil-supplement` conditions, `mil-gear` static balance | printed/estimate |
| 3.11.3.5 drift landing | `mil-gear --n-ground` | printed |
| 3.11.3.7 obstructions, 3.11.3.8 rough roll-out | Partial: `mil-field` quarter-car per leg | estimate |
| 3.11.3.9 arresting, .9.1, .9.2 | `mil-gear` | printed, input hook force |
| 3.11.3.10 barricade, Figure 9 | `mil-supplement`, `mil-barricade` | printed/digitised |
| 3.12.1-3.12.4 braking, turning, pivoting, taxiing | `mil-ground` | printed |
| 3.12.5 frozen ski, 3.12.6 steering | `mil-gear` | printed, input thrust and torque |
| 3.13.1 towing, 3.13.2 jacking, 3.13.3.1 hoisting | `mil-ground` (`--jack-point` for jack points off the gear) | printed; Figure 10 digitised |
| 3.13.3.2 emergency hoisting | `mil-hoist` (no load at azimuths where the airplane cannot rest on all wheels) | printed geometry; friction split estimate |
| 3.13.4 securing | No: needs MIL-T-81259 | |
| 3.14.1.1 sudden extension | Partial: (e) 20 g on the unsprung mass in `mil-gear`; a-d need a strut analysis | printed |
| 3.14.1.2, 3.14.1.3 retraction, braking in air | `mil-retract` | printed, input data |
| 3.14.2.1 hook impact and bounce, 3.14.2.3 shock absorber | No: needs a hook dynamic analysis, MIL-A-18717 | |
| 3.14.2 hook sudden extension | `mil-hook` | estimate |
| 3.14.3 dual wheels | `mil-gear`; flat tire towing: apply the tow loads to one wheel | printed |
| 3.14.4 skis, Figures 11 and 12 | `mil-ski` | digitised |
| 3.14.5 tail bumpers | `mil-supplement`, `mil-bumper`, `mil-gear` | printed/estimate |
| 3.14.6 occupant load factor | `mil-supplement`: compares your value | input |

## MIL-A-8866C(AS): fatigue and damage tolerance

| Clause | ALDER | Kind |
| --- | --- | --- |
| 3.1 general, 3.2 service life | Set by the contract; you give the life | input |
| 3.3.1 spectra | `mil-spectrum`: ground counts, flight-by-flight sequence from your exceedances | printed counts; dealing is ALDER's |
| 3.3.2 compliance | `mil-check` compares your lives with 4 (analysis) and 2 (test); no fatigue life is computed | input |
| 3.3.3 low frequency vibration | No: needs vibratory stress data and a fatigue analysis | |
| 3.4, 3.4.1, 3.4.2.1 damage tolerance, metals | `mil-crack` | estimate |
| 3.4.2.2 composites | No: test based | |
| 3.5 manoeuvre loads | Partial: your exceedance table; asymmetric percentages and level rolls not modelled | input |
| 3.6 gust loads | Partial: only the 4 % of life at VH check; the gust spectrum is yours | input |
| 3.7.1, 3.7.2.2, 3.7.3, 3.7.4 catapult, arresting, ground, miscellaneous | `mil-spectrum` | printed |
| 3.7.2.1 landing impacts, Table I | `mil-spectrum` (includes one tenth free-flight for the nose gear) | printed |
| 3.8 pressurization | `mil-spectrum` (twice `--landings`, or 20,000 with `--transport`) | printed |
| 3.9 aeroacoustics and vibration | See 8870C | |
| 3.10 repeated operation of devices, 3.11 fuel tanks | No: design and test | |
| 3.12 balance weight attachments | `mil-balance` | printed |

## MIL-A-8870C(AS): aeroelasticity and vibroacoustics

ALDER computes no flutter speed.

| Clause | ALDER | Kind |
| --- | --- | --- |
| 3.1.1 aeroelastic stability, 3.2.1 | `mil-flutter`, `mil-check`: required boundary, checks your results | input |
| 3.1.1.1 aeroservoelastic margins | `mil-check --gain-db --phase-deg` | input |
| Divergence | `mil-divergence` (strip theory) | estimate |
| 3.1.2, 3.1.2.1, 3.1.2.2 vibroacoustic exposure and factors | `mil-exposure`, `mil-sonic` (one panel mode) | printed times; fatigue estimate |
| 3.2.1.1.1 to .1.1.3 mass balance, balance weights | Partial: `mil-balance` attachment loads and frequency | printed |
| 3.2.1.1.2, .1.3, .1.5-.1.7 surface design rules | No: design rules and analysis | |
| 3.2.1.1.4 freeplay | `mil-check --freeplay-deg` | input |
| 3.2.1.2 store carriage | `mil-stores`: configurations, checks your flutter results | input |
| 3.2.1.2.1 external tanks, 3.2.1.3 fail-safe stability | No: flutter analysis of each case | |
| 3.2.1.4 panel flutter | No: needs AFFDL TR-67-140 | |
| 3.2.1.5-.7 transonic, variable geometry, whirl flutter | No: analysis and test | |
| 3.2.2, 3.2.2.1 vibroacoustic loads and sources | Partial: `mil-sonic` for your pressure level | estimate |
| 3.2.2.2-.4 environment, fail-safe, shelves | No: design practice | |
