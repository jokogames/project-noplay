# The organism's shape

- `src/shape.rs` turns the counts of assimilated creatures into one weight per kind: its share of
  the diet, times a maturity factor `1 - exp(-total / 6)` so the first meals only hint at a form.
- The membrane radius is `outline + ripple * suppleness + swim stretch`; `outline` is 1 for a
  newborn. Diatoms lower `suppleness` (rigid shell).
- Angles: `relative` is measured from the heading (teardrop, lens), `body` in the organism's slowly
  turning frame (teeth, facets, lobes).
- The body fills are discs, stretched each frame into the ellipse covering the outline; the
  nucleus stays round.
- Unit tests bound the outline to [0.75, 1.45] for any single-kind diet.
