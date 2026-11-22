# How the on-screen oracle captures pixels

The on-screen oracle (`jewel-oracle/src/main/kotlin/ring/OnScreenOracle.kt`) saves each golden with
exactly the pixel values that Skia drew in the Jewel window. The capture does no colour conversion.
`capture_goldens.sh` captures every frame twice and still requires the two captures to be identical.

## Why

Until issue #64, the oracle captured the screen with `java.awt.Robot`. The values then went through
two colour conversions:

```mermaid
flowchart LR
  S["Skia draws sRGB values<br/>(#3574F0)"] --> W["window server converts<br/>sRGB → display profile"]
  W --> R["Robot converts<br/>display profile → sRGB"]
  R --> G["golden<br/>(52,116,240) or (53,115,240)"]
```

On the 2x Mac (M1 Max, built-in XDR display), the first conversion did not always give the same
result. We measured this on 2026-11-07. Between two runs, the display-space bytes of one window
differed by 1 level over whole colour areas. The second conversion turned that into up to 2 levels.

The frames that differed changed from run to run, so `capture_goldens.sh` often stopped with
"UNSTABLE goldens". We did not find out why the window server's conversion changes. The display
profile stayed the same in every capture: we compared its ICC data.

## What the oracle does now

```mermaid
flowchart LR
  S["Skia draws sRGB values<br/>(#3574F0)"] --> T["Metal layer tagged with the<br/>screen's colour space:<br/>window server copies the bytes"]
  T --> C["CGWindowListCreateImage,<br/>this window only, bytes as they are"]
  C --> G["golden<br/>(53,116,240)"]
```

1. After a window opens, the oracle sets the colour space of Skiko's Metal layer to the colour
   space of the window's screen. The window server then has nothing to convert. The oracle asks
   Skia for a new frame, because the window server applies the colour space only to new frames.
2. It captures the window with `CGWindowListCreateImage` and copies the bytes into the PNG
   unchanged. It refuses an image in another colour space or in an unexpected pixel format.
3. It captures only its own window, so a notification or another app's window on top of it does not
   end up in a golden.

macOS has no Java API for this, so `ring/ScreenCapture.kt` calls CoreGraphics and the Objective-C
runtime through Java's FFM API (Foreign Function and Memory API).

While the oracle runs, the colours on the display are not exactly Jewel's colours, because the
window server does not convert them. The goldens are not affected: the harness compares the captured
values with Ruwel's sRGB pixels.

## The capture check

Before the first golden, the oracle opens a small window with 12 colour squares. They are Int UI
colours that changed in the runs of issue #64, and a grey ramp. The oracle captures that window in
the same way and exits with `bad capture` unless every square reads back exactly.

So on a machine where the colour space setting does not work, the oracle fails. It does not write
converted goldens.

`ScreenCaptureTest` checks the parts that run without a display: the byte decoding and the colour
comparison. The rest runs only on macOS with a display, in `capture_goldens.sh`.

## Native popups

Jewel draws each popup in a window of its own (#388, [NATIVE_POPUPS.md](NATIVE_POPUPS.md)). The
oracle captures each open popup window as a frame of its own, in the same way as the main window:

1. When a popup window opens, the oracle tags its Metal layer with the colour space of its screen,
   as it does for the main window. The popup must be on the main window's screen.
2. At a snap, after the main window's frame (`<snap>.png`), it captures each popup window alone
   with `CGWindowListCreateImage`, once the popup has stopped changing, as
   `<snap>.popup.<key>.png`.
3. It writes `<snap>.popups.json`: for each open popup, its key, its rectangle in pt relative to the
   main window's content, and its frame file.

The oracle names each popup window by the popup of the headless run at the same place, within one
point. A popup that is somewhere else, or a popup of the headless run that is not on screen, is a
bad golden.

A popup's corners are transparent, so its frame keeps the alpha channel. An opaque pixel keeps its
exact value. A pixel that is not opaque comes premultiplied from the window server, and the oracle
divides it by its alpha, so its colour can be off by one step. macOS draws the popup's shadow
outside the popup window, so no frame holds the shadow.

The main window's frame no longer shows the popups. A clocked or timed fixture (below) is the
exception: its frames are a Compose test's scene, which draws its popups inside the frame, and its
`<snap>.popups.json` says `"window": "in_frame"`.

## Clocked fixtures

A clocked fixture (#168) must be drawn at fixed times, and the window's clock can't be paused. So
for a clocked fixture the oracle draws a paused Compose test's scene on the window's GPU canvas
and captures that (#247). See [Clocked fixtures](ADDING_A_COMPONENT.md#clocked-fixtures).

## Effect on parity

The new goldens are closer to Ruwel. Most icon and button differences went down (for example, the
OK button's text difference from 7.90 to 7.17). Two recorded differences went up slightly, and their
allowed limits in the allowed differences (now `parity/allowed/`) changed with them:

| Entry | Before | After |
| --- | --- | --- |
| `icons-light-add20-*` | 4.3309 | 4.3484 |
| `icons-dark-add20-*` | 11.1509 | 11.1680 |
