# Data contract

*Status: in design (M0, issues #1 to #5).*

Which structural components exist depends on the aircraft configuration, so ALDER does not guess.
Input is a versioned **contract file** in TOML or JSON, validated before anything runs. Validation
errors name the field and say how to fix it.

## Entering inputs directly (main path)

You write or edit the contract file yourself (the app will offer forms for it). It holds the
configuration, mass and centre of gravity, geometry, and aerodynamic loading. Nothing else is needed.
A sample, `light_twin_far23`, ships with ALDER as a worked example.

## Importing from other tools (optional)

See [Importing from AVIDES and StokesFOAM](../importers.md). Imports only produce a contract file;
after that, ALDER treats it exactly like one you wrote by hand.

Basic weight and balance stays in AVIDES; detailed mass breakdown lives in ALDER.
