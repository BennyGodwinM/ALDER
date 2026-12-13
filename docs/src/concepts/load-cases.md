# Load cases and clause citations

Every case and every result carries the clause it comes from. Loads are reported per component,
not only as a total.

## V-n diagram (14 CFR Part 23)

    alder vn examples/light_twin_far23.toml --svg out/ --json out/vn.json

For each loading condition ALDER builds the manoeuvre and gust envelope and lists every corner
point with its speed, load factor and clause. Points on the boundary of the combined envelope are
marked as governing; these are the critical cases that the wing-root loads are computed for.

| Item | Clause |
|---|---|
| Positive limit manoeuvring load factor, `2.1 + 24000/(W+10000)` capped at 3.8 (normal, commuter), 4.4 utility, 6.0 aerobatic | 23.337(a) |
| Negative limit load factor, 0.4 n (0.5 n aerobatic) | 23.337(b) |
| Envelope shape: A, D, G, F, E | 23.333(b) |
| Gust 50 ft/s at VC, 25 ft/s at VD, 66 ft/s at VB (commuter); reduced above 20,000 ft | 23.333(c) |
| Gust load factor `n = 1 + Kg Ude V a / (498 W/S)`, `Kg = 0.88 mu/(5.3 + mu)` | 23.341(c) |
| Minimum VC, VD, VA, VB checks | 23.335 |

The equations were checked against the printed pages of 14 CFR Part 23 as in force through
Amdt 23-48 (the 1 January 2017 edition), not against extracted text.

### Conditions

ALDER builds loading conditions from `[[mass.items]]`: the full load, then every combination of
the variable groups (fuel, payload, ...) removed. The envelope is computed for each, because the
gust load factor rises as weight falls and the stall boundary moves with weight
(23.321(b)(2)-(3), 23.343(a)).

### What is not covered yet

- Amdt 23-64 replaced the detailed text with a means-of-compliance approach (ASTM F3116). The
  envelope is the same shape, but ALDER warns when the contract names a later amendment: confirm
  your accepted means of compliance.
- CS-23, Part 25 and CS-25 bases are refused with a message; flaps (23.345) are not included.
- CN max is taken equal to CL max; the gust slope `a` is the whole-aircraft lift-curve slope.
