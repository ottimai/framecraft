# FrameCraft parity with FP PRO

> **Last reviewed:** 2026-11-15 · **Last updated:** 2026-12-10 · **Change:** patch (M1.bm: Profile database opens the Database window) · **Target:** FP PRO 9.7.1 (behaviour from the published English manuals for 6.0, 7.0, 8.0 and 9.5 and the facade module 8.0)

The authoritative assessment of how close FrameCraft is to the incumbent. [`ROADMAP.md`](../ROADMAP.md)
summarises it, [`gaps.md`](gaps.md) is the ranked work list, and the measured menu checklist is
[`parity-checklist.md`](parity-checklist.md).

## Headline

| Number | Value | Kind |
|---|---|---|
| Menu/command breadth | **43.1%** (56 / 130 catalogued menu items have a live command) | **measured** (`cargo xtask parity`, 2026-12-10) |
| Feature breadth (does each feature exist, weighted) | **~38%** | estimated from the area table below |
| Ready for real work | **~35%** | estimated (dimension table below) |
| Remaining to alpha | **~5–11 h** one agent | estimated |
| Remaining to full parity | **~271–546 h** one agent | estimated |
| Stage | **pre-alpha**: the alpha gate fails on supplier data | |

## What was measured, and how

- **Menu breadth** is measured: `cargo xtask parity` counts the incumbent's menu items that have a
  registered command (see [architecture](architecture.md#the-menu-mirror-and-parity)). It says
  nothing about depth. A live item may do much less than the incumbent's.
- **Feature breadth and depth** are graded by hand against the behaviour the English manuals
  describe. Each area below is scored on what a fabricator can do with it in FrameCraft today,
  compared with the incumbent. When unsure, the lower grade is taken.
- **The incumbent runs in the dev VM.** Its installer's licence agreement restricts using the
  program to develop or test software with the same function; at the owner's decision it is
  installed in the dev VM and used. FP PRO 9.7.1 opens to its main window there, so its commands
  and dialogs can be checked directly ([gap 2](gaps.md#2-comparison-with-the-incumbent-and-its-manuals)).
  No supplier series is installed in it, so numbers come from the results saved in the supplier
  archives' styles and from the manuals.
- **The main window was compared side by side with the manuals' screenshots** (the 8.0 user
  manual's main window, Home ribbon and Design tab) at 1440 × 900. The Home tab has the same
  groups and items in the same order, and the window has the same four regions. The differences
  are listed in [gap 17](gaps.md#17-interaction-fidelity). The other screens are graded from the
  manuals' descriptions.
- **Numbers are checked by tests.** The calculation and optimiser tests compare with values
  worked out by hand for a 1200 × 1400 mm two-light window (one fixed light, one casement) in the
  Demo 70 series. An end-to-end run drove the desktop app in Windows 11 over the control channel,
  took screenshots and exported the PDF printouts with the CLI. Bar plans are checked by a test
  independent of the optimiser, and small jobs against an exhaustive count of the fewest bars.
  The estimate's line formulas agree with FP PRO's own estimate of its demo job, read from its
  database in the VM ([gap 2](gaps.md#2-comparison-with-the-incumbent-and-its-manuals)).

## By feature area

Weights reflect how much of a fabricator's daily work each area carries. Score is the share of
the incumbent's behaviour in that area FrameCraft has, by its own grading.

| # | Area | Weight | Score | FrameCraft has | Missing |
|---|---|---|---|---|---|
| 1 | Catalogs and the database | 15 | 45% | TOML series with profiles (role, face, depth, bar length, price, weight, section), glass, panels, colours, surface treatments, accessories, kits and kit rules, estimate presets, labour, expenses, thermal data and CE certificates. The Database window edits every table with undo, sorts by any column and draws a profile's section; the demo is duplicated before editing. The `.fpz` import of profile drawings and their data, kept in a per-user catalog library with a bulk CLI import (89 public supplier archives import with their profile prices, accessories, glass and colours, profile roles, and picked default profiles and glazing beads for 2,280 of 2,787 series, which calculate as imported, and kits by name (codes cut to eight characters included), description and the archive's kit–series links, with their gaskets by the metre, for 848; door leaves for 586, bottom rails for 1,420, thresholds for 1,200 and door kits for 585, and optional kits in 892 groups for 390, and 395 hardware sets from the hardware makers' selection tables of 24 archives; faces from the section drawings' calculation lines, and sash overlaps (negative for a flush leaf), glass bites and the mullions' reach into the frame from the node files, corner joints from the styles' preview drawings). A folder of profile section drawings (`.dxf`) imports as a series of a catalog, new or existing, and a supplier's catalogue sheet as one profile per section, named by its labels (`catalog.importDxf`). List, inspect, import, use and export catalogs | Sized kit rows from `.fpz`; the picked defaults and kits checked against the supplier's |
| 2 | Style designer | 20 | 30% | A rectangular frame split by mullions and transoms, nested up to 12 levels. Fixed, side-hung casement, tilt-turn, hopper and awning lights, and one-leaf doors (inward or outward) with a bottom rail and a threshold. Two leaves meeting with no mullion, rebated or closed by a cover on the secondary leaf, with a main leaf. A profile per piece (each side of a frame or sash, each mullion or transom). Glass per light, part sizes, resize, merge, undo. A 3D view of the item from its profiles' section drawings, with beads, glass and a handle, turned and zoomed with the pointer and exported as STL | Polygonal and template openings; sliding and folding sashes; side panels; the panes macro; separating rails, beads, pivot overlaps; multi-joints; picking pieces on the drawing; corrections, machining, fixings and shapes; horizontal and vertical sections; blocks; the wizard; a style library |
| 3 | Jobs | 10 | 50% | Customer, site, pricing and cutting settings, status. Items with quantities, production times, sort, duplicate and delete. Several open jobs | Lots, the store-in-job wizard, assign, labels, copy to another job, history, attachments, carts, schedule, export |
| 4 | Calculation | 15 | 45% | Members with cut lengths and mitre or butt angles, glass sizes, accessories by kit rule (counts, metres of a measure, steps by size; kit items by size, by distance and by default choice; the optional kits an item ticks; the hardware set it takes, by each sash's size, hand and handle height), weights, per item and per job | The store-in-job wizard's optional kits and fittings pages (an item picks them in Properties instead), fitting parameters, compound profiles, per-area quantities, machining and anything the database's other tables drive |
| 5 | Bar optimisation | 8 | 60% | Best-fit decreasing across the job, then a bounded search for a plan with fewer bars (up to 200 pieces of a profile and colour), kerf, head and end trim, minimum reusable offcut, hundredths of a millimetre; every plan checked by an independent test | Offcut stock kept between jobs, the optimiser's finer settings, a search over larger jobs |
| 6 | Estimate | 10 | 40% | The cost cascade from material through overheads and margins to the selling price, checked against FP PRO's worked estimates (commission on the industrial cost, expenses after the total cost), with labour and expenses from the catalog's tables, estimate presets, and its printout. Price lists: a window priced across a grid of sizes, kept in the catalog, for every customer or one with a discount. The offer to the customer: the positions and totals in one of the six theme colours or any colour, with the logo, a cover with a title and photo, a covering letter, a page about the company, a closing text, the terms of sale and a back cover, each optional, set up once per user | Pricing a job from a price list, the offer's texts per job and its other layouts, revisions, alternatives, zero-cost items, overheads and profit per kind of cost, price variations per kind |
| 7 | Printouts | 8 | 30% | Style sheets, materials, cutting list, bar plan, estimate and the offer to the customer as A4 PDF, the offer with the company's logo and details on each page | About 14 more (item list, sections, assembly, glass, panel and fitting lists, bar summary, machining, thermal); preview; printer setup; the company header on the other printouts; page numbers across a whole print run |
| 8 | Thermal transmittance | 4 | 35% | Uw per item by the area method, with per-profile Uf and per-glass Ug and Ψ from the catalog | The thermal printouts |
| 9 | CE marking and quality (FPC) | 4 | 10% | The company's CE setup and a CE certificates table per series | Declarations of performance and labels; the factory production control manager |
| 10 | Production and machining | 4 | 5% | Production times stored per item | Machining, CNC output, carts, the production schedule |
| 11 | Facade module | 2 | 0% | — | Facade parameters, the facade wizard, static calculation, joints and floors |

Weighted: 6.75 + 6 + 5 + 6.75 + 4.8 + 4 + 2.4 + 1.4 + 0.4 + 0.2 + 0 = **37.7 of 100, ~38%**.

## By dimension (ready for real work)

| Dimension | Weight | Score | Why |
|---|---|---|---|
| Features (depth) | 35% | 29% | The area table, discounted because a live command often does less than the incumbent's |
| Supplier data | 20% | 55% | Real work needs a supplier's series with prices, accessories, glass and rules. Profile drawings, prices, accessories, glass, colours, roles, picked defaults (door leaf, bottom rail and threshold included), glazing beads with what their glazing takes (glass gaskets round the glass, corner pieces), kits with their gaskets by the metre, the profiles they cut to length (drive rods, tracks, copied in from a range's common series), their rows by size and by distance and their choice groups (the alternatives picked by default, or the ones an item picks), the kit groups that offer a series' window other kits (an item swaps one in) and its optional add-on kits (an item ticks them), door kits, colour prices per kg and the hardware makers' one-sash selection tables (`.roto`, `.gu`, as hardware sets an item takes by hand) import, and an imported series calculates as it is (picks go in Properties, not in a wizard as the incumbent asks); kit pieces on the handle's height are cut on the item's handle height (the archives store none; the incumbent asks for it, FrameCraft takes it in Properties and warns without one), rows on the outer box (`LBOX`, `HBOX`) on the window's outer size, and rows on the sash's size (`H+AE+AE`, `O1+AE+AE`) on the outer size of the sash the kit is fitted to; each profile's face comes from its drawing's calculation lines, and each sash's overlap, each profile's glass bite and each mullion's reach into the frame from the node files, and each frame's, sash's and bead's corner joint from the styles' preview drawings, and how two leaves meet with no mullion (the gap and the rebated stile or cover) from the sash–sash nodes; the makers' two-sash tables, gaskets measured on the sash, rows on other conditions and formulas of other variables (`AE` once, `O2`…, `SX`) do not import |
| UI/UX fidelity | 15% | 20% | Side by side with the manuals' screenshots, the Home ribbon matches and the window has the same regions. But the Design ribbon overflows, the drawing is flat, the properties have no component tree, the status bar has no coordinates or zoom, and on the canvas you only select and use the right-click menu |
| File exchange | 10% | 20% | FrameCraft's own job files, `.fpz` profile archives, and profile section drawings as `.dxf` files (a system's drawing folder, a supplier's DXF set, a USB stick; the incumbent's or any CAD program's, blocks, splines, ellipses and units included, a catalogue sheet of several sections as one profile each), read into a series with their roles, faces, weights and sections. The incumbent's style, block and job files are not read, nor `.dwg` drawings |
| Stability | 10% | 50% | Never-crash lints, a junk-parameter sweep over every command, caps on every input, panics caught and rolled back. Only one short manual run on Windows |
| Platforms | 5% | 35% | Run only on Windows 11. Linux and macOS untested, the wasm build checked only for compiling |
| Localization | 5% | 50% | English and Italian throughout the window and the printouts, with Italian number, money and date formats. No other language; millimetres only |

Weighted: 10.15 + 11 + 3 + 2 + 5 + 1.75 + 2.5 = **35.4, ~35%** after rounding down.

## Alpha gate

Alpha means a fabricator could price and cut a real job: import a supplier's series with its
prices, accessories and glass, design rectangular windows and doors (casement, tilt-turn,
fixed, with a threshold for doors), calculate, optimise, and print a cutting list and an
estimate that agree with values worked out by hand from the series' rules (the incumbent is not
run, and the manuals give no worked cutting list for a casement window).

| Needed | State |
|---|---|
| Supplier series with prices, accessories, glass and defaults | **fails**: prices, glass, picked defaults and kits with their gaskets, sized rows and default choices import, and an item picks a kit's optional fittings, a series' optional kits and a hardware maker's set; no imported series checked by hand end to end yet (gap 1) |
| Editing a series in the UI | passes: the Database window, on a duplicated or imported catalog |
| Rectangular windows | passes on the Demo 70 series |
| Doors with a threshold and bottom rail | passes for one-leaf hinged doors: checked by hand on Demo 70; a supplier series' door calculates, not yet checked by hand (gap 2) |
| Calculation, optimisation and printouts | pass on the Demo 70 series |
| Cutting list and estimate agree with hand-worked values | passes on Demo 70; an imported supplier series calculates, not yet checked by hand (gaps 1, 2) |

## How the hours are calibrated

Hours are one agent working sequentially, tests included. The rate is FigCraft's (about
one agent-hour per 1,000 added lines, 1–2.5 h for a typical feature), and FrameCraft's first
milestone fits it: M1.0 to M1.6 added about 20,000 lines of Rust and 268 tests. Areas that depend
on learning a file format from public catalog downloads (gap 1) or on what the manuals show
(gap 2) carry wider ranges, because how long it takes depends on what the files and the manuals
hold.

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
- The app opened maximised at 1440 × 900 in the VM, and its Home and Design tabs were compared
  with the manual's screenshots. Fixed from that: the window opening partly off screen, a missing
  glyph in the dropdowns, wrong and dot icons, labels cut at a third line, and a dropdown at the
  ribbon's right edge wrapping one letter per line. Tests check that the fonts have every ribbon
  character, that every label fits in two lines and that no ribbon word wraps.

## Revision history

- 2026-12-10: M1.bm, Profile database (Home ▸ Tools) opens the Database window on its profiles,
  as the incumbent's item starts its archive program; it ran `catalog.list`, which opens nothing.
  `catalog.list` becomes FrameCraft's own item under Database ▸ Catalogs. Menu breadth 43.5 →
  43.1% (measured): the item now shares `database.profiles`, counted once. Other scores unchanged.
- 2026-12-05: M1.bl, roles from a drawing folder's use table: `catalog.importDxf` reads the
  `SHAPES.DAT` the incumbent keeps beside a series' drawings (each profile's use codes and its
  shape) and gives a profile the role its uses name, as the archive import does from the use
  tables; the description decides only where the table says nothing FrameCraft has a role for.
  The series' empty defaults prefer a profile listed for the role. The layout was found by
  reading the files; all 2,655 tables of 89 supplier archives read to the last byte and 197,217
  of 198,028 profiles get the role the archive's own tables give. The code and shape names are
  the incumbent's database's (`tipi_utilizzi`, `tipi_forma`). On the stick's folder 41 of 74
  profiles take their role from the table and four roles change. File exchange stays 20%.
- 2026-12-03: M1.bh, a profile in a finish priced at its supplier's own price: the archives'
  per-profile prices in other finishes and per colour group are kept and come before the
  finish's rate per kg (100,162 prices from 46 archives; the rate was 30% off them
  at the 90th percentile and priced a finish on a profile without a weight at nothing). Scores unchanged: the estimate already took
  colour prices; this makes them right for more profiles.
- 2026-12-03: M1.bg, cuts and estimates checked. Bar plans are checked by a test independent of
  the optimiser over 3,000 random jobs. Best-fit decreasing took a bar too many in 26 of 1,500
  small jobs, so a bounded search now looks for fewer bars, and none of those jobs takes more than
  the fewest possible. Whole-bar pricing now charges all the scrap to the pieces. The estimate's
  line formulas agree with FP PRO's own estimate of its demo job, read from its database:
  profiles, glass and accessories. The finish rate per kg was measured against the archives'
  per-profile finish prices: 4.8% off at the median (next work, gap 1). Bar optimisation
  55 → 60%, feature breadth ~37 → ~38%; hours unchanged.
- 2026-12-03: M1.bf, the 3D view: the selected item drawn in 3D in the canvas from its profiles'
  section drawings, with beads, glass and a handle; turned, moved and zoomed with the pointer;
  `export.png` draws it and `export.stl` writes it. Checked on Windows 11 with a real series.
  Scores unchanged: the incumbent's preview, a program of its own, also draws gaskets and
  hardware and exports STEP, and could not be compared in the VM. New gap 19 (2–5 h): total
  271–546 h.

- 2026-12-03: M1.be, catalogue sheets from DXF: a drawing of several sections imports as one
  profile each, named by the labels beside them, dimension lines and the sheet's border left
  out. Checked on a sheet of 12 real sections (all as their own drawings) and on 17,000
  archive drawings (unchanged). Scores unchanged: the incumbent reads one profile a drawing.

- 2026-12-03: M1.bd, glazing accessories: the `.PNF` table (FP Pro's `AccessoriRiempimenti`,
  the same columns in its database) imports with each bead rule, and a light takes its glass
  gaskets round its glass and its pieces per light, by its bead family. All of FP Pro's saved
  glazing fittings are in the estimate for 101 of 138 styles (none before), glass unchanged.
  Scores unchanged: optional, ranged and offset rows are still left out.
- 2026-12-03: M1.bc, the incumbent runs in the dev VM: FP PRO 9.7.1 opens to its main window
  there and is used at the owner's decision, so its commands and dialogs are compared with
  FrameCraft's directly (gap 2 reworded, its next steps now in the running incumbent, a supplier
  series to install in it for number-for-number cutting lists and estimates). Scores unchanged.
- 2026-12-03: M1.bb, glazing bead families and a bead per side of a light: the glazing table's
  families are imported with their bottom beads, a light picks its family (`style.glazingBead`,
  the incumbent's Glazing bead) and Define profiles sets each side's bead; a bead's seat for a
  glass is the first record in the node files taken in path order. Against FP Pro's glass sizes
  in 169 public styles with each piece defined as drawn, 112 match (98 before), 53 off (64); 13
  closer, none further. Menu breadth 42.7 → 43.5% (measured); other scores unchanged.
- 2026-12-03: M1.ba, a job draws at once with the profiles it imports from DXF: the import went
  into the job's catalog but the job kept its old copy, so a new item could not take the new
  series until Use in the active job. Found on Windows, importing the USB stick's folder through
  the native folder dialog. Scores unchanged.
- 2026-12-03: M1.az, a slide-in sash's glass glass by glass: a profile holding its glass with no
  bead keeps where its own nodes hold each glass, and the light's glass takes that place when no
  bead the profile places gives one. Against FP Pro's glass sizes in 169 public styles with each
  piece defined as drawn, 98 match (92 before), 64 off (70); 7 closer, none further (with the
  archive's glass codes). Scores unchanged.
- 2026-12-03: M1.ay, the glass's seat in its bead, glass by glass: each bead keeps where its
  nodes seat every glass, each profile holding glass where its beads start on it, and a light's
  glass is placed by its bead's seat for that glass (its code first, else its thickness, a
  pane-coded glass first), the profile's one glass bite serving without them. Against FP Pro's
  glass sizes in 169 public styles with each piece defined as drawn, 92 match (76 before), 5
  within 1 mm (8), 70 off (83); 19 closer, 17 further (seven of them by 0.1 mm, six already far
  off). Scores unchanged.
- 2026-12-03: M1.ax, DXF drawings from other CAD programs: the reader draws blocks where they are
  inserted (scaled, turned, mirrored, repeated in columns and rows, nested up to 8 deep, capped at
  2 million entities drawn), splines (B-splines, rational ones included, span by span; else
  through their fit or control points) and ellipses, and keeps the header's `$INSUNITS`. A
  profile drawing in centimetres, metres or inches is read in millimetres when that makes a
  section of 1 mm to 1 m (seven archive drawings drawn in mm say inches). Of 228,836 archive
  drawings over 87 archives, 39 insert blocks and none has a spline or an ellipse; the archive
  importer's version is raised so libraries read them again. File exchange 18 → 20%, ready
  stays ~35%; gap 18 2–4 → 0.5–1 h, total 269–541 h.
- 2026-12-03: M1.aw, profiles from DXF drawings (`catalog.importDxf`, Database ▸ Catalogs ▸
  Import profiles from DXF…): a folder of profile section drawings, its subfolders' included, or
  single drawings, imported into a series (named after the folder unless given), in the job's
  catalog or a new one that takes the job's catalog's glass and colours (the incumbent keeps them
  in archives every system shares). Each drawing's role comes from its description, its face and
  a frame's wing from its calculation lines, its weight and bar length from its attributes, else
  the extent; drawings with an `.ADD` record (the incumbent's additional drawings of a profile
  with a fitting) are left out; the series' empty defaults are filled so a window calculates at
  once. Checked on a real 79-drawing folder from a USB stick (TR_590TH): 74 profiles, 5
  additional drawings left out, a two-light window calculated. File exchange 15 → 18%, ready
  ~34 → ~35%; new gap 18 (CAD drawings with blocks, splines, ellipses; units) 2–4 h, total
  270–544 h.
- 2026-11-27: M1.av, the customer offer (`print.offer`, set up with `offer.setup`): the positions
  and totals dressed for the customer after the incumbent's offer program, in its six theme
  colours or any colour, with the logo, cover, covering letter, page about the company, closing
  text, terms of sale and back cover, each optional. Laid out from the manual's screenshots of the
  offer program, which itself exits at once without a licence. Estimate 35 → 40%, printouts
  25 → 30%, feature breadth ~36 → ~37%; gap 7 13–25 → 9–18 h, gap 8 15–25 → 13–22 h, total
  268–540 h; menu breadth 42.0 → 42.7% (measured). Ready for real work unchanged.
- 2026-11-27: M1.au, the bead for the glazing rebate: every imported profile keeps its glazing
  rebate and the bead rules come from every rebate, so a light takes the bead for its holder's
  rebate. In 169 public styles 72 take the bead FP Pro saved (47 before), and none that took it before has lost it.
  Scores unchanged.
- 2026-11-27: M1.at, slide-in glass: a profile holding its glass with no bead takes its glass
  bite from its own glass nodes, positive where its start line is its sightline. Against FP
  Pro's glass sizes in 169 public styles, 76 match with each piece defined as drawn (58 before);
  19 closer, none further off. Scores unchanged.
- 2026-11-27: M1.as, frame wings: a frame or threshold whose drawing's end line lies off its outer
  edge takes that much wing, and the window is measured there, as FP Pro measures it; the frame is
  cut round the window grown by its wings. Against FP Pro's glass sizes in 169 public styles, 58
  match with each piece defined as drawn (11 before) and 44 with the defaults (37); 9 styles
  further off, each wrong before.
- 2026-11-27: M1.ar, per-piece profiles: `style.defineProfiles` (the incumbent's Define profiles)
  picks each side's profile for the frame and each sash, and each divider's for a split, from the
  series' profiles. Against FP Pro's glass sizes in 169 public styles with each piece defined as
  drawn, the ECO68 styles with a non-default sash now match (none did with the defaults); fewer
  match overall (11 exact against 37), as the pieces then take profiles with wrong numbers (the Twin
  Z frames' start, two Alumil beads, one ECO68LL glass bite). Profiles from other series are not
  offered yet.
- 2026-11-27: M1.aq, two-sash windows: two leaves meet with no mullion, rebated or with a cover
  on the secondary leaf (`style.setMeeting`), by the series' meeting rules read from the
  archives' sash–sash nodes (1,188 rules in 170 series over 20 archives). Of 66 two-sash
  windows with FP Pro's saved glass sizes, 31 are right at the meeting side and 16 off only by
  their series' one-sash error; ECO68 at 1400 × 1500 mm cuts 567.5 × 1348 mm with a cover and
  579 × 1348 rebated, as FP Pro does. Two door leaves meet the same way (the cover cut short at
  the top only), unchecked against a saved style. Style designer stays 30%: two leaves still
  take each leaf's one-sash kit and hardware.
- 2026-11-27: M1.ap, outward-opening sashes take their overlap from the node files' records with
  the frame moved through the depth, for a sash without one as drawn: 1,785 sashes and bottom
  rails take an overlap over 20 archives, 1,309 before. Of 56 one-light styles with FP Pro's
  saved glass sizes, 6 match exactly and 8 within 1 mm (4 and 6 before); ECO68's outward
  casement at 1200 × 1500 mm cuts its glass 1010 × 1310 mm, as FP Pro does. Numbers unchanged.
- 2026-11-27: M1.ao, the section drawings' local frame (`FP_LCS_ORIG`, `FP_LCS_INTERN`,
  `FP_LCS_HOT`): a face and section are measured from the side the profile's outer edge is on,
  the extent's maximum in 2,047 of 29,098 drawings over 20 archives. 36 series' defaults change
  face; PL80's frame takes 78 mm, not 36, and its fixed window's frame is cut 1200 and 1244 mm,
  hand-checked. Numbers unchanged.
- 2026-11-27: M1.an, a series without a default sash, mullion or transom calculates its windows;
  only a window that opens or is split needs them (191 of 342 series over 20 archives calculated
  nothing before). PL80's long frame and R3600's short frame hand-checked. Numbers unchanged.
- 2026-11-27: M1.am, corner joints: each imported frame's, sash's and bead's joint is read from
  the preview drawings of its series' styles (`str/*.STR`, each bar by its four corners: slanted
  ends mitred, square ends long or short as the horizontals or the verticals run through), the
  most common over its series, else over every series with a profile of that code. Over 20
  archives 9,132 of 9,223 styles match their pieces; 2,357 profiles mitred, 673 long (mostly
  beads), 364 short (mostly frames). Aluk 45N's bead cut square to 1144 and 1291.2 mm,
  hand-checked. Supplier data 54 → 55%, ready ~34%; gap 1 1–3 h, alpha 5–11 h, total
  274–549 h.
- 2026-11-27: M1.al, glass bites and engagements: each imported profile's glass bite is read from
  the node files of its glazing beads and their glass (where the glass's edge is from the line the
  face ends at, 5 to 9.5 mm short of it on most series, kept as a negative bite), and each
  mullion's and transom's reach into the frame from the frame–mullion nodes (mostly 4.5 or 5 mm).
  2,831 glass bites from 70,623 nodes and 343 engagements from 2,755 over 20 archives; Aluk 45N's
  casement glass cut 1040 × 1240 mm and a two-light window's mullion 1353 mm, hand-checked. A
  light too small for its glass is an error. Supplier data 53 → 54%, ready ~34%; gap 1 1–4 h,
  alpha 5–12 h, total 275–550 h.
- 2026-11-27: M1.ak, faces and overlaps: an imported frame's, sash's, threshold's and bottom
  rail's face is read up to its calculation line (`VC_START`, `HC_START` turned), a mullion's
  and transom's between its two lines, and each sash's and rail's overlap from the node files'
  frame–sash records (the most common on the default frame, −20 to 30 mm, negative for a flush
  leaf). 14,881 of 30,560 profiles and 1,304 overlaps over 20 archives; Aluk 45N's sash cut
  1156 × 1356 mm on a 1200 × 1400 mm casement, hand-checked. Supplier data stays 53%, ready ~34%;
  gap 1 2–5 h, alpha 6–13 h, total 276–551 h.
- 2026-11-27: M1.ai, kit rows on the sash's size: kit formulas with `AE` twice for each side
  (`H+AE+AE`, `O1+AE+AE`, halved, with an offset or the handle's height) are read on the outer
  size of the sash the kit is fitted to; 5,135 more profile pieces and 24,307 pieces over the 90
  archives, 3 more profiles copied, 365 more kits and 2 more optional kits, no item lost. A kit of
  a sash's rods alone is no window's kit. Supplier data stays 53%, ready ~34%; gap 1 2–5 h, alpha
  6–13 h, total 276–551 h.
- 2026-11-27: M1.ah, kit rows on the outer box: kit formulas with `LBOX` or `HBOX` are read on
  the window's outer size, as `L` and `H` are; 8,496 more profile pieces, 1,103 gaskets and
  1,465 pieces over the 90 archives, 41 more profiles copied, 710 more kits and 44 more
  optional kits, no rule lost. Supplier data stays 53%, ready ~34%; gap 1 2–5 h, alpha 6–13 h,
  total 276–551 h.
- 2026-11-27: M1.ag, kit pieces on the handle's height: kit formulas with `HMAN` or `HND` are
  read, and the pieces are cut on the item's handle height or the kit's own, else left out
  with a warning; 1,718 more kit items over the 90 archives, 37 more profiles copied, no rule or
  item lost. Supplier data stays 53%, ready ~34%; gap 1 2–5 h, alpha 6–13 h, total 276–551 h.
- 2026-11-27: M1.af, kit profiles cut to length: a kit's kind-10 rows (drive rods, tracks) cut
  pieces to the window's height, width or a formula of them plus the row's offset, on the
  cutting list and bar plan, weighed and priced; 41,830 such items and 2,942 gaskets with an
  offset over the 90 archives, 450 profiles copied in from a range's common series. A count of
  tracks in a kit's name marks a sliding window's. Supplier data 52 → 53%, ready ~34%; gap 1
  2–6 h, alpha 6–14 h, total 277–552 h.
- 2026-11-27: M1.ae, the hardware makers' selection tables: `.roto` and `.gu` import as hardware
  sets (395 sets, 709 kits from 24 archives), one per one-sash casement, tilt-turn and hopper
  type with a kit for each hand, sized on the sash and the handle height; an item takes one by
  hand (`position.setHardware`). Supplier data 51 → 52%, ready ~34%; gap 1 2–7 h, alpha 6–15 h,
  total 278–553 h.
- 2026-11-27: M1.ad, kits of series codes cut to eight characters: the older `.fpz` archives
  cut a series' code short (`PNT75TTH`, `AL_CONCE`) while its kits keep the whole name
  (`PNT75TTHI 1AR`, `AL-CONCEPT 1AR`); such a series now takes them. 848 series get kit rules
  (818 before), 585 a door's (564). The hardware makers' kits in gap 1 turn out to be their
  selection tables (`.roto`, `.gu`, 24 archives), not read yet. Grades unchanged.
- 2026-11-27: M1.ac, optional kits from the `.fpz` `.KNF` table: a group that takes one or none,
  or any, gives the series its kits are named after or linked to by `.KPS` a set of add-ons
  (locks, burglar-resistance kits, handles, three- or four-sided gaskets), less its kit rules'
  kits and their alternatives, and an item ticks them (`position.pickOptionalKit`, Properties ▸
  Optional fittings); their items join the bill of materials. 390 series get 892 groups with
  4896 kits over the 90 public archives. Supplier data 50 → 51%, ready ~33 → ~34%; gap 1 3–9 h,
  alpha 7–17 h, total 279–555 h.
- 2026-11-27: M1.ab, kit groups from the `.fpz` `.KNF` table: a series' window kit in a group of
  exactly one takes the group's other kits for the same window as alternatives, and an item swaps
  one in (`position.swapKit`, Properties ▸ Optional fittings). 366 kit rules of 200 series get 812
  alternatives over the 90 public archives; groups of optional add-on kits are not read.
  Supplier data 49 → 50%, ready ~33%; gap 1 4–10 h, alpha 8–18 h, total 280–556 h.
- 2026-11-26: M1.aa, Check for updates (FrameCraft's own, `app.checkForUpdates`): the latest
  GitHub release of FrameCraft's repository (or another source), downloaded with the system's
  curl, checked against its SHA-256 and size and swapped in for the running executable; Restart
  now runs it. No grade changes.
- 2026-11-26: M1.z, kits linked to series by the archive's `.KPS` table: a series no kit is named
  after takes the one-sash window and door kits the table links to it (818 series with kit rules,
  596 before, 240 of them by link; door kits for 564). Lock and French-window kits are left out.
  No grade changes.
- 2026-11-26: M1.y, kit rules checked against the kits' descriptions: sliding, sizing-error,
  handle and other series' kits are no longer taken, and a door's kit named like a casement's goes
  to the door (596 series with kit rules, 707 before; 111 wrong rule sets gone). No grade changes.
- 2026-11-26: M1.x, optional fittings per item: `position.pickKit` and `position.kitChoices`, and
  an Optional fittings section in Properties; the Demo 70 tilt-turn kit has a handle group and
  extras. Supplier data 48 → 49%, ready ~33%; gap 1 4–11 h, alpha 8–19 h, total 281–557 h.
- 2026-11-26: M1.w, kit choice groups from the `.fpz` kit and `.kgo` tables: a window takes the
  alternatives picked by default instead of all of them. Supplier data 47 → 48%, ready ~33%; gap 1
  5–13 h, alpha 9–21 h, total 282–559 h.
- 2026-11-26: M1.v, kit rows by the window's size (up to eight range conditions) and by distance
  from the `.fpz` kit table. Supplier data 45 → 47%, ready ~33%; gap 1 7–16 h, alpha 11–24 h,
  total 284–562 h.
- 2026-11-16: M1.u, one-leaf doors with a bottom rail and threshold, and each `.fpz` series' door
  leaf, rail, threshold and door kit. Style designer 25 → 30%, supplier data 43 → 45%, features
  depth 28 → 29%, ready ~32%; gap 4 20–42 h, alpha 13–28 h, total 286–566 h.
- 2026-11-16: M1.t, kit gaskets by the metre from the `.fpz` kit table (measure codes and
  width-and-height formulas). Supplier data 41 → 43%, ready ~31%; gap 1 9–20 h, alpha 25–48 h.
- 2026-11-16: M1.p, finish and colour-group prices per kg from the `.fpz` tables. Supplier data 38 → 41%,
  ready ~31%; gap 1 11–24 h, alpha 27–52 h, total 296–589 h.
- 2026-11-16: M1.o, accessory kits from the `.fpz` kit table, attached by name. Supplier data 35 → 38%,
  ready ~31%; gap 1 13–27 h, alpha 29–55 h, total 298–592 h.
- 2026-11-16: M1.n, profile roles, series defaults and glazing beads from the `.fpz` use and
  glazing tables. Supplier data 25 → 35%, ready ~30%; gap 1 15–30 h, alpha 31–58 h, total 300–595 h.
- 2026-11-16: M1.m, profile prices per kg from `.pro` tables; an imported series priced a window
  in the VM once its defaults were set. Grades and hours unchanged.
- 2026-11-16: M1.l, the `.fpz` price, accessory, glass and colour tables. Supplier data 10 → 25%, ready ~28%;
  gap 1 30–60 → 20–40 h, alpha 36–68 h, total 310–610 h.
- 2026-11-15: M1.k, Database window column sort and profile section drawing. Grades unchanged;
  the Database window gap closed and the gaps after it renumbered.
- 2026-11-15: M1.j, price lists (`catalog.priceLists`, `catalog.createPriceList`). Menu breadth
  38.9 → 40.5% (measured); estimate 30 → 35%. Other grades and the hours unchanged.
- 2026-11-15: M1.i, the catalog library and `framecraft-cli catalog import`. Grades unchanged:
  imported series still need their defaults, colours, glass and prices entered by hand (gap 1).
- 2026-11-15: M1.e–h, the Database window and its tables. Catalogs 25 → 45%, estimate 25 → 30%,
  thermal 30 → 35%, CE 0 → 10%; feature breadth ~35%, ready ~25%, alpha 46–88 h, total 320–630 h.
- 2026-11-15: the main window compared with the manuals' screenshots; gap 3 reworded, alpha
  70–135 h, total 360–700 h. Later the same day the incumbent was installed in the dev VM; it
  stops at the hardware-key check without a licence, so nothing changed in the grades.
- 2026-11-15: first assessment, after milestone 1.
