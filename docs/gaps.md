# Where FrameCraft falls short of FP PRO

> **Last reviewed:** 2026-11-15 · **Last updated:** 2026-11-15 · **Change:** major (first ranked list, after milestone 1) · **Target:** FP PRO 9.7.1

Every known shortfall against the incumbent, one entry each, ranked by how much it stops a
fabricator from doing real work in FrameCraft. Agents: pick work from the top unless the owner
says otherwise. The numbers behind the ranking are in [`target-app-parity.md`](target-app-parity.md).
Hours are one agent working sequentially, tests included, calibrated as described there.
Everything is estimated unless marked measured.

## Ranked

Alpha blockers are marked. The alpha gate is in [`target-app-parity.md`](target-app-parity.md#alpha-gate).

| # | Gap | Kind | Hours | Doc |
|---|---|---|---|---|
| 1 | Supplier catalogs: `.fpz` import reads profile drawings and their data only, not prices, accessories, glass or defaults (**alpha blocker**) | Supplier data | 30–60 | [architecture](architecture.md#files-and-data) |
| 2 | No database editing in the UI: series, profiles, glass, accessories, kit rules and prices are edited as TOML (**alpha blocker**) | Feature | 25–45 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 3 | Not compared with the running incumbent: no black-box run, no side-by-side screens, no matching numbers on a shared job (**alpha blocker**) | Fidelity | 8–15 | [target-app-parity](target-app-parity.md#what-was-measured-and-how) |
| 4 | Rectangles only: no arches, slopes, polygons or template shapes | Feature | 25–45 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 5 | No sliding, folding, pivot or door styles; no threshold or bottom rail in a style (doors: **alpha blocker**, 12–20 h of this) | Feature | 30–60 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 6 | Members are one profile each: no multi-joints, couplings, compound profiles, separate beads or georgian bars | Feature | 20–35 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 7 | No style library or job tools: save a style for reuse, templates, the style wizard, store in job, copy between jobs, labels, history | Feature | 10–20 | [feature-names](feature-names.md) |
| 8 | Estimate depth: price lists, the customer offer, revisions, alternatives, labour and expense tables | Feature | 20–35 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 9 | Printouts: 5 of about 20; no preview, printer setup or company header, and page numbers restart in each printout | Feature | 15–25 | [cli](cli.md#export) |
| 10 | Calculation depth: optional groups, fitting parameters, per-area quantities | Feature | 15–30 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 11 | Thermal: Uw only, no thermal printouts or thermal data in the catalog | Feature | 6–10 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 12 | CE marking and factory production control | Feature | 15–30 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 13 | Production: machining, CNC output, lots, carts, the schedule, an offcut store kept between jobs | Feature | 40–80 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 14 | Platforms and stability: Linux and macOS never run, one short run on Windows 11 | Stability/platforms | 6–12 | [target-app-parity](target-app-parity.md#verified-behaviour) |
| 15 | English only | Localization | 10–20 | [architecture](architecture.md#the-ui) |
| 16 | Millimetres only: no inches or feet and inches | Localization | 4–8 | [architecture](architecture.md#files-and-data) |
| 17 | No facade module | Feature | 60–120 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 18 | Interaction fidelity: the canvas selects and offers a right-click menu but nothing is dragged; keyboard and mouse habits not compared tool by tool | UI/UX | 20–40 | [target-app-parity](target-app-parity.md#by-dimension-ready-for-real-work) |

Total ~360–690 h. To alpha: gaps 1, 2, 3 and the door part of 5, ~75–140 h.

## Entries

### 1. Supplier catalogs

A fabricator works from a supplier's series: profiles with prices per colour, the accessories and
glass that go with them, and the defaults that pick a frame, sash and bead for a new style. The
`.fpz` import reads the section drawings and the values in their attribute tags into a FrameCraft
series, and counts the rest of each archive's files without using them. Next: learn the remaining
data files' layout from public catalog downloads (supplier data, never the incumbent's program),
write each finding down in our own words, test with synthetic archives only, and import what
maps onto `catalog::Series`. The importer keeps running nothing an archive contains. Wide range:
it depends on what the files hold.

### 2. Database editing in the UI

The Database tab lists catalogs and imports them. Editing a series means editing its TOML. Needed:
tables for profiles, glass, colours, accessories and kit rules, each cell edit a command
(`database.*`) with undo, and the incumbent's Database menu items made live (1 of 16 today, see
[`parity-checklist.md`](parity-checklist.md)).

### 3. Comparison with the running incumbent

Everything is graded from the manuals. The next step is the black-box run planned for the
development VM: install the 9.7.1 package, see what runs without a licence, and if it runs,
enter the same synthetic two-light job in both programs and compare screens, cut lengths, glass
sizes and the estimate. Screenshots stay in the local notebook and are never committed. If the
program does not start without a licence, record that, and the grades stay manual-based.

### 4. Non-rectangular shapes

Styles are a rectangular frame. Arches (round, segmental, Gothic), raked heads, trapezoids and
free polygons need curved and angled members in `geom`, bending allowances in `calc`, and the
split tree working inside a shape.

### 5. Sliding, folding, pivot and doors

Only fixed lights and hinged sashes exist. Doors need a threshold and a bottom rail placed in the
style, a door leaf with its own profiles and kit rules, and the door's opening symbols. Sliding,
lift-and-slide, folding and pivot styles each need their own overlaps, tracks and hardware rules.

### 6. Joints and compound members

Each member is one profile, mitred or butted. Missing: a joint choice per corner and per
mullion end (the incumbent's multi-joints), couplings between frames, reinforcements and compound
profiles, beads as separate cut pieces, and georgian bars.

### 7. Style library and job tools

A style lives only inside its item. Missing: saving a style to a library and reusing it, templates
and the wizard that builds a style from a few questions, storing an item into another job,
copying between jobs, labels and the job history. FrameCraft's left panel shows open jobs where
the incumbent shows the series' styles ([`feature-names.md`](feature-names.md)).

### 8. Estimate depth

The cost cascade and its printout exist. Missing: price lists by customer, the offer document
with its texts, revisions and alternatives inside one job, zero-cost items, and labour and
expense tables that feed the cascade.

### 9. Printouts

Five printouts: style sheets, materials, cutting list, bar plan and estimate. The incumbent has
about twenty, a print preview, printer setup and a company header. FrameCraft's page numbers
restart in each printout; a print run should number its pages through.

### 10. Calculation depth

Accessories come from kit rules on opening kind and size. Missing: optional groups the user
switches on per item, fitting parameters asked at calculation time, and quantities by area.

### 11. Thermal

Uw per item by the area method. Missing: the thermal printouts and per-profile thermal data in
the catalog instead of series-wide values.

### 12. CE marking and factory production control

Nothing yet: CE setup per series, declarations of performance, labels, and the production control
records the manuals describe.

### 13. Production

Production times are stored per item and not used. Missing: machining on profiles, CNC output,
lots, carts, the schedule, and an offcut store the optimiser draws on across jobs.

### 14. Platforms and stability

`cargo xtask ci` and one manual run, both on Windows 11. Linux and macOS have never run the app,
and the wasm build is only checked to compile. A QA pass on each platform, with screenshots, is
the next step.

### 15. Localization

The `tr()` layer and `locales/en.toml` exist. The incumbent's main markets need Italian first;
labels are written fresh, never taken from the incumbent's translations.

### 16. Units

Millimetres only. Inches and feet-and-inches entry and display need a unit setting per job and
formatting in the UI and the printouts.

### 17. Facade module

Not started: facade parameters, the wizard, static checks, joints and floors.

### 18. Interaction fidelity

The canvas selects lights, and its right-click menu runs the style commands (add a mullion or
transom, split, merge, opening, glass, sizes) through forms. Drawing mullions by dragging, resizing parts by their dimension lines and the
incumbent's keyboard habits still need to be built and compared tool by tool.
