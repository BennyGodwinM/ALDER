# Importing from AVIDES and StokesFOAM

*Status: planned (M0, issue #4 for AVIDES).*

Both importers are optional. ALDER runs fully without them.

- **AVIDES**: reads an AVIDES project TOML and writes a contract file plus a supplement file for
  anything AVIDES does not hold.
- **StokesFOAM**: imports aerodynamic loading. (Planned after M1.)

Always review an imported contract file; the manifest records where each value came from.
