# Finding for co-review: the focus-ring "extra ink" is not a Jewel bug; goldens move on screen

## Claims

1. The test runner's Jewel render (`runSkikoComposeUiTest`, Skia software) shows extra ink on the
   inner edge of the DefaultButton focus-ring corners: 24 of 880 scored corner pixels are more than
   16/255 from the ring's exact geometry (worst 33).
2. A plain Compose canvas with no Jewel code reproduces this pixel for pixel (880/880 identical),
   both with `drawOutline(Rounded, Stroke)` and with an even-odd fill of two round rects
   (`jewel-oracle/src/main/kotlin/ring/RingProbe.kt`). So it is not Jewel's code.
3. A real Jewel 0.42 window on screen, rendered by Metal and captured with `java.awt.Robot` at
   Retina resolution, has 0 of 880 pixels over 16 (worst 10). The same window with
   `-Dskiko.renderApi=SOFTWARE` reproduces the 24/880 error
   (`ring/RingOnScreen.kt`, scores from `out/ring/ideal.py`).
   Conclusion: the extra ink comes from Skia's software rasteriser, not Jewel; users on the default
   GPU renderer do not see it.
4. Every visual golden now comes from real on-screen Jewel windows driven by synthetic AWT input
   (`ring/OnScreenOracle.kt`, modelled on Spectre's SyntheticRobotAdapter), captured twice and
   accepted only if both captures are pixel-identical (`capture_goldens.sh`). The window opens away
   from the real cursor, after one capture showed real mouse events interfering.
5. Against these goldens, all 58 checks pass (`out/report_v5.json`); worst chrome difference is
   0.45% of a control's pixels.

## Questions for the reviewer

- Is the "not a Jewel bug" conclusion supported, or is there another explanation (scorer geometry,
  colour management in the Robot capture, display scaling, the region the scorer excludes)?
- Can the on-screen golden method give false passes or flakes (synthetic input fidelity versus
  real input, capture timing, focus, cursor interference, colour profile, Retina-only)?
- Is anything in `parity.rs`, `capture_goldens.sh` or `run_parity.sh` wrong after these changes?
