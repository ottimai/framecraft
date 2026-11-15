# FrameCraft parity with FP PRO

> **Last reviewed:** 2026-11-15 · **Last updated:** 2026-11-15 · **Change:** major (first assessment, after milestone 1: catalogs, rectangular styles, jobs, calculation, bar optimisation, five printouts, the desktop app, the CLI and the control channel) · **Target:** FP PRO 9.7.1 (behaviour from the published English manuals for 6.0, 7.0, 8.0 and 9.5 and the facade module 8.0)

The authoritative assessment of how close FrameCraft is to the incumbent. [`ROADMAP.md`](../ROADMAP.md)
summarises it, [`gaps.md`](gaps.md) is the ranked work list, and the measured menu checklist is
[`parity-checklist.md`](parity-checklist.md).

## Headline

| Number | Value | Kind |
|---|---|---|
| Menu/command breadth | **27.5%** (36 / 131 catalogued menu items have a live command) | **measured** (`cargo xtask parity`, 2026-11-15) |
| Feature breadth (does each feature exist, weighted) | **~30%** | estimated from the area table below |
| Ready for real work | **~20%** | estimated (dimension table below) |
| Remaining to alpha | **~75–140 h** one agent | estimated |
| Remaining to full parity | **~360–690 h** one agent | estimated |
| Stage | **pre-alpha**: the alpha gate fails on supplier data, the database UI and the unmade comparison with the running incumbent | |

## What was measured, and how

- **Menu breadth** is measured: `cargo xtask parity` counts the incumbent's menu items that have a
  registered command (see [architecture](architecture.md#the-menu-mirror-and-parity)). It says
  nothing about depth. A live item may do much less than the incumbent's.
- **Feature breadth and depth** are graded by hand against the behaviour the English manuals
  describe. Each area below is scored on what a fabricator can do with it in FrameCraft today,
  compared with the incumbent. When unsure, the lower grade is taken.
- **The running incumbent has not been compared yet.** The plan is to install it in the
  development VM and observe it as a black box, with synthetic jobs only. Until then no screen
  of FrameCraft has been put side by side with the incumbent's, and every UI grade is from the
  manuals' descriptions.
- **Numbers are checked by tests.** The calculation and optimiser tests compare with values
  worked out by hand for a 1200 × 1400 mm two-light window (one fixed light, one casement) in the
  Demo 70 series. An end-to-end run drove the desktop app in Windows 11 over the control channel,
  took screenshots and exported the PDF printouts with the CLI.

## By feature area

Weights reflect how much of a fabricator's daily work each area carries. Score is the share of
the incumbent's behaviour in that area FrameCraft has, by its own grading.

| # | Area | Weight | Score | FrameCraft has | Missing |
|---|---|---|---|---|---|
| 1 | Catalogs and the database | 15 | 25% | TOML series with profiles (role, face, depth, bar length, price, weight, section), glass, colours, accessories and kit rules. The `.fpz` import of profile drawings and their data. List, inspect, import, use and export catalogs | Supplier prices, accessories, glass and defaults from `.fpz`; editing in the UI; price lists; the database's tables (fittings, glass, panels, treatments, kits, labour, expenses, thermal data, CE certificates) |
| 2 | Style designer | 20 | 25% | A rectangular frame split by mullions and transoms, nested up to 12 levels. Fixed, side-hung casement, tilt-turn, hopper and awning lights. Glass per light, part sizes, resize, merge, undo | Polygonal and template openings; sliding and folding sashes; the panes macro; separating and bottom rails, thresholds, beads, pivot overlaps; multi-joints; per-piece profiles, corrections, machining, fixings and shapes; horizontal and vertical sections; blocks; the wizard; a style library |
| 3 | Jobs | 10 | 50% | Customer, site, pricing and cutting settings, status. Items with quantities, production times, sort, duplicate and delete. Several open jobs | Lots, the store-in-job wizard, assign, labels, copy to another job, history, attachments, carts, schedule, export |
| 4 | Calculation | 15 | 45% | Members with cut lengths and mitre or butt angles, glass sizes, accessories by kit rule (counts, metres of a measure, steps by size), weights, per item and per job | Optional groups, fitting parameters, compound profiles, per-area quantities, machining and anything the database's other tables drive |
| 5 | Bar optimisation | 8 | 55% | Best-fit decreasing across the job, kerf, head and end trim, minimum reusable offcut, hundredths of a millimetre | Bar search, offcut stock kept between jobs, the optimiser's finer settings |
| 6 | Estimate | 10 | 25% | The cost cascade from material through overheads and margins to the selling price, and its printout | Price lists, the offer to the customer, revisions, alternatives, zero-cost items, labour and expense tables |
| 7 | Printouts | 8 | 25% | Style sheets, materials, cutting list, bar plan and estimate as A4 PDF | About 15 more (item list, sections, assembly, glass, panel and fitting lists, bar summary, machining, offer, thermal); preview; printer setup; the company header; page numbers across a whole print run |
| 8 | Thermal transmittance | 4 | 30% | Uw per item by the area method | The thermal printouts; thermal data tables in the catalog |
| 9 | CE marking and quality (FPC) | 4 | 0% | — | CE setup, declarations and labels; the factory production control manager |
| 10 | Production and machining | 4 | 5% | Production times stored per item | Machining, CNC output, carts, the production schedule |
| 11 | Facade module | 2 | 0% | — | Facade parameters, the facade wizard, static calculation, joints and floors |

Weighted: 3.75 + 5 + 5 + 6.75 + 4.4 + 2.5 + 2 + 1.2 + 0 + 0.2 + 0 = **30.8 of 100, ~30%**.

## By dimension (ready for real work)

| Dimension | Weight | Score | Why |
|---|---|---|---|
| Features (depth) | 35% | 25% | The area table, discounted because a live command often does less than the incumbent's |
| Supplier data | 20% | 10% | Real work needs a supplier's series with prices, accessories, glass and rules. Only the profiles' drawings and data import today |
| UI/UX fidelity | 15% | 20% | The layout follows the incumbent's (ribbon, tree, drawing, properties, tables, status bar), but on the canvas you only select and use the right-click menu, nothing is dragged, and nothing has been compared with the running app |
| File exchange | 10% | 15% | FrameCraft's own job files and `.fpz` profile drawings. The incumbent's style, block and job files are not read |
| Stability | 10% | 50% | Never-crash lints, a junk-parameter sweep over every command, caps on every input, panics caught and rolled back. Only one short manual run on Windows |
| Platforms | 5% | 35% | Run only on Windows 11. Linux and macOS untested, the wasm build checked only for compiling |
| Localization | 5% | 10% | English only. The `tr()` layer is in place |

Weighted: 8.75 + 2 + 3 + 1.5 + 5 + 1.75 + 0.5 = **22.5, ~20%** after rounding down.

## Alpha gate

Alpha means a fabricator could price and cut a real job: import a supplier's series with its
prices, accessories and glass, design rectangular windows and doors (casement, tilt-turn,
fixed, with a threshold for doors), calculate, optimise, and print a cutting list and an
estimate that agree with the incumbent on the same synthetic job.

| Needed | State |
|---|---|
| Supplier series with prices, accessories, glass and defaults | **fails**: profiles only (gap 1) |
| Editing a series in the UI | **fails** (gap 2) |
| Rectangular windows | passes on the Demo 70 series |
| Doors with a threshold and bottom rail | **fails** (gap 5) |
| Calculation, optimisation and printouts | pass on the Demo 70 series |
| Agreement with the incumbent on the same job | **not checked** (gap 3) |

## How the hours are calibrated

Hours are one agent working sequentially, tests included. The rate is FigCraft's (about
one agent-hour per 1,000 added lines, 1–2.5 h for a typical feature), and FrameCraft's first
milestone fits it: M1.0 to M1.6 added about 20,000 lines of Rust and 268 tests. Areas that depend
on learning a file format from public catalog downloads (gap 1) or on observing the incumbent
(gap 3) carry wider ranges, because how long it takes depends on what the files and the program
show.

## Verified behaviour

What has run, and where:

- `cargo xtask ci` (fmt, clippy `-D warnings`, nextest, doc tests, layers, assets, docs, parity,
  wasm check) passes in the Windows 11 development VM.
- The desktop app ran in the VM, driven over the control channel: a job for a synthetic customer,
  a 1200 × 1400 mm item split into two lights, one a left-hinged casement, calculated and saved.
  Screenshots of the window at 735 × 624 showed the ribbon, the tree, the drawing, the properties
  and the tables without overlap.
- `framecraft-cli export` printed that job to a five-page PDF (style sheets, materials, cutting
  list, bar plan, estimate) and drew an 800 × 800 PNG of the item.

## Revision history

- 2026-11-15: first assessment, after milestone 1.
