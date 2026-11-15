# FrameCraft Roadmap

**Stage: pre-alpha** · next: alpha, ~70–135 h away (one agent)

> **Last reviewed:** 2026-11-15 · **Last updated:** 2026-11-15 · **Change:** minor (M1.8: the main window compared with the manuals' screenshots and fixed; the incumbent, installed in the dev VM, stops at its hardware-key check without a licence) · **Target:** FP PRO 9.7.1

FrameCraft is a clean-room, open-source, pure-Rust reimplementation of the window and door
fabrication workflow of FP PRO 9.x, drivable by agents through the CLI and a JSON control
channel. This page is the one-page summary; agents choosing work start with
[`docs/gaps.md`](docs/gaps.md). The full assessment is
[`docs/target-app-parity.md`](docs/target-app-parity.md).

## Headline numbers

| | Value | Kind |
|---|---|---|
| Menu/command breadth | **27.5%** (36 / 131) | measured, [`docs/parity-checklist.md`](docs/parity-checklist.md) (`cargo xtask parity`) |
| Feature breadth | **~30%** | estimated, [`docs/target-app-parity.md`](docs/target-app-parity.md#by-feature-area) |
| Ready for real work | **~20%** | estimated, same doc (dimension weights and scores) |
| Remaining to alpha | **~70–135 h** one agent | estimated |
| Remaining to full parity | **~360–700 h** one agent | estimated |

Hours are one agent working sequentially, at about one agent-hour per 1,000 added lines
([how the hours are calibrated](docs/target-app-parity.md#how-the-hours-are-calibrated)). Grades
come from the published manuals. The incumbent is installed in the dev VM but stops at its
hardware-key check without a licence, so nothing of it can be observed.

## Stage

**Pre-alpha.** One vertical slice works end to end on FrameCraft's own data: import or load a
series, design rectangular windows from fixed lights and hinged sashes, keep them in a job,
calculate the cuts, glass, accessories, weights and costs, optimise the bars, and print style
sheets, materials, a cutting list, a bar plan and an estimate. It works on the invented Demo 70
series. A real supplier's series does not import with its prices and accessories, a series can't
be edited in the app, and doors are missing. The main window has been compared side by side with
the manuals' screenshots; the other screens have not.

**Alpha gate:** a fabricator can price, cut and print a real supplier's casement window and door
job end to end, and the cutting list and estimate agree with values worked out by hand from the
series' rules ([alpha gate](docs/target-app-parity.md#alpha-gate)). Work: supplier catalogs (gap
1, 30–60 h), database editing (gap 2, 25–45 h), the comparison with the manuals (gap 3, 4–8 h) and
doors (part of gap 5, 12–20 h).

## By dimension

| Dimension | Ready | Hours | Doc |
|---|---|---|---|
| Features (depth) | 25% | 281–535 | [target-app-parity](docs/target-app-parity.md#by-feature-area) |
| Supplier data | 10% | 30–60 | [gaps](docs/gaps.md#1-supplier-catalogs) |
| UI/UX fidelity | 20% | 32–63 | [gaps](docs/gaps.md#18-interaction-fidelity) |
| File exchange | 15% | in supplier data | [architecture](docs/architecture.md#files-and-data) |
| Stability | 50% | 6–12, with platforms | [gaps](docs/gaps.md#14-platforms-and-stability) |
| Platforms | 35% | with stability | [gaps](docs/gaps.md#14-platforms-and-stability) |
| Localization | 10% | 14–28 | [gaps](docs/gaps.md#15-localization) |

## Features

| Area | Ready | Hours | Gaps |
|---|---|---|---|
| Catalogs and the database | 25% | 55–105 | 1, 2 |
| Style designer | 25% | 75–140 | 4, 5, 6 |
| Jobs | 50% | 10–20 | 7 |
| Calculation | 45% | 15–30 | 10 |
| Bar optimisation | 55% | part of 13 | 13 |
| Estimate | 25% | 20–35 | 8 |
| Printouts | 25% | 15–25 | 9 |
| Thermal transmittance | 30% | 6–10 | 11 |
| CE marking and quality | 0% | 15–30 | 12 |
| Production and machining | 5% | 40–80 | 13 |
| Facade module | 0% | 60–120 | 17 |

The rest of the hours are the comparison with the manuals (gap 3), platforms (14),
localization and units (15, 16) and interaction fidelity (18).

## Upcoming

Ranked; detail in [`docs/gaps.md`](docs/gaps.md).

1. Supplier catalogs: the rest of the `.fpz` data (prices, accessories, glass, defaults): 30–60 h.
2. Database editing in the UI: 25–45 h.
3. Doors: threshold, bottom rail, door leaf: 12–20 h.
4. The rest of the side-by-side with the manuals' screenshots (style designer sections, job and
   estimate dialogs, database tables, printouts): 4–8 h.

## Progress log

- **2026-11-15** · M1.8: at the owner's decision the incumbent was then installed in the VM.
  Without a licence it stops at its first screen, a message that the hardware key is missing, and
  exits; its offer tool exits at once too. Nothing past that can be observed, so the grades still
  come from the manuals.
- **2026-11-15** · M1.8: the incumbent's installer was started in the VM. Its licence agreement
  forbids using the program to develop or test similar software, so it was declined at first and
  nothing was installed. Instead the main window was compared with the 8.0 manual's
  screenshots. Fixed from that: the window opens maximised, the dropdown arrow and the Block and
  quality icons are drawn, long labels wrap at a wider width instead of losing a line, and ribbon
  text no longer wraps at the right edge. The remaining differences are in gap 18.
- **2026-11-15** · M1.7: README, NOTICE and the docs: architecture, control protocol, CLI,
  feature names, this roadmap, the parity assessment and the ranked gaps. The Database tab's first
  item is called Profile database, so the interface never shows the incumbent's product name; a
  test checks every label.
- **2026-11-15** · M1.6: the desktop app with a ribbon, the jobs tree, the style designer canvas,
  properties, the tables, forms, a light and a dark theme, the localhost control channel and
  `framecraft-cli` (`info`, `export`, `run`, `commands`). Driven end to end in Windows 11.
- **2026-11-15** · M1.5: the engine's commands, sessions, undo, file-access roots and the menu
  mirror with `cargo xtask parity`.
- **2026-11-14** · M1.4: elevation drawings on tiny-skia and the five A4 printouts.
- **2026-11-14** · M1.3: `.framecraft` job files with a catalog snapshot, and the `.fpz` profile
  archive import.
- **2026-11-14** · M1.2: the bill of materials, costs, Uw and bar optimisation, tested against
  hand-worked values.
- **2026-11-14** · M1.1: geometry, the job model and the catalog, with the invented Demo 70
  series.
- **2026-11-14** · M1.0: the workspace scaffold, house rules and xtask.

## Revision history

- 2026-11-15: M1.8, the side-by-side with the manuals' screenshots; alpha 70–135 h.
- 2026-11-15: first roadmap, after milestone 1.
