# Where FrameCraft falls short of FP PRO

> **Last reviewed:** 2026-11-15 · **Last updated:** 2026-11-16 · **Change:** minor (M1.p: colour prices from `.fpz` finish and colour-group tables) · **Target:** FP PRO 9.7.1

Every known shortfall against the incumbent, one entry each, ranked by how much it stops a
fabricator from doing real work in FrameCraft. Agents: pick work from the top unless the owner
says otherwise. The numbers behind the ranking are in [`target-app-parity.md`](target-app-parity.md).
Hours are one agent working sequentially, tests included, calibrated as described there.
Everything is estimated unless marked measured.

## Ranked

Alpha blockers are marked. The alpha gate is in [`target-app-parity.md`](target-app-parity.md#alpha-gate).

| # | Gap | Kind | Hours | Doc |
|---|---|---|---|---|
| 1 | Supplier catalogs: `.fpz` import reads profile drawings, prices, accessories, glass, colours, profile roles, the series' defaults, glazing beads, kits with their gaskets, colour prices and each series' door leaf, bottom rail, threshold and door kit; not sized kit rows (**alpha blocker**) | Supplier data | 9–20 | [architecture](architecture.md#files-and-data) |
| 2 | Compared with the manuals' screenshots for the main window only; the other screens and dialogs not yet, and the numbers checked only against hand-worked values on the invented series (**alpha blocker**) | Fidelity | 4–8 | [target-app-parity](target-app-parity.md#what-was-measured-and-how) |
| 3 | Rectangles only: no arches, slopes, polygons or template shapes | Feature | 25–45 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 4 | No sliding, folding or pivot styles, and no two-leaf doors (one-leaf hinged doors with a threshold and bottom rail exist) | Feature | 20–42 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 5 | Members are one profile each: no multi-joints, couplings, compound profiles, separate beads or georgian bars | Feature | 20–35 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 6 | No style library or job tools: save a style for reuse, templates, the style wizard, store in job, copy between jobs, labels, history | Feature | 10–20 | [feature-names](feature-names.md) |
| 7 | Estimate depth: the customer offer, revisions, alternatives, pricing a job from a price list | Feature | 13–25 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 8 | Printouts: 5 of about 20; no preview, printer setup or company header, and page numbers restart in each printout | Feature | 15–25 | [cli](cli.md#export) |
| 9 | Calculation depth: optional groups, fitting parameters, per-area quantities | Feature | 15–30 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 10 | Thermal: Uw only, no thermal printouts | Feature | 4–7 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 11 | CE marking: declarations of performance and labels; factory production control | Feature | 12–24 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 12 | Production: machining, CNC output, lots, carts, the schedule, an offcut store kept between jobs | Feature | 40–80 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 13 | Platforms and stability: Linux and macOS never run, one short run on Windows 11 | Stability/platforms | 6–12 | [target-app-parity](target-app-parity.md#verified-behaviour) |
| 14 | Two languages, English and Italian: no French, German or Spanish yet | Localization | 4–8 | [architecture](architecture.md#languages) |
| 15 | Millimetres only: no inches or feet and inches | Localization | 4–8 | [architecture](architecture.md#files-and-data) |
| 16 | No facade module | Feature | 60–120 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 17 | Interaction fidelity: the canvas selects and offers a right-click menu but nothing is dragged; the Design ribbon overflows a 1440-wide window; the drawing, properties and status bar differ from the manuals' screenshots | UI/UX | 28–55 | [target-app-parity](target-app-parity.md#by-dimension-ready-for-real-work) |

Total ~286–566 h. To alpha: gaps 1 and 2, ~13–28 h.

## Entries

### 1. Supplier catalogs

A fabricator works from a supplier's series: profiles with prices per colour, the accessories and
glass that go with them, and the defaults that pick a frame, sash and bead for a new style. The
`.fpz` import reads the section drawings and the values in their attribute tags into a FrameCraft
series, and the text tables in the archive's `Accessori/<maker>/` folder: profile prices per metre,
or per kg times the profile's weight (`.pro`), accessories (`.fit`), glass (`.glt`, priced from `.gla`) and colours (`.clr`), each at
its mill-finish (`GR`) row. Most archives list prices for only some of their profiles, and a few
keep them in a database file that is not read. The use tables (`.PRU`, `.PRI`) give each profile
its role by use code (frame, sash, mullion, transom, bead, threshold), the profile list (`.PRT`)
its glazing rebate, and the glazing table (`.PNS`) the bead for each glass thickness and rebate.
From these each series gets a default frame, sash and mullion, bead rules by glass thickness
(beads kept in a common series are copied in), the mill-finish colour and a glass its beads
hold. Archives don't name the defaults, so they are picked (the first sash and frame by code with
beads for their rebate, a priced one first) and the import report says to check them. The rest
of each archive's files are counted without being used. The kit table (`.kit`) gives kits of
accessories by the piece and gaskets by the metre: a kit keeps its rows with no size condition, a
gasket measured on the window's height, width, perimeter or three sides by the row's measure code
(read off the archives) or by a formula that adds its width and height, and each series
gets a kit rule for its one-sash casement, tilt-turn and hopper window, matched by the kits' names
(archives don't say which kit a window takes; sliding kits are not taken for a casement). The profile prices in other finishes (`.pro`) and per
colour group (`.CCP`, with the groups in `.cls`) give each finish a price per kg over the mill
finish, the median over the profiles priced both ways: a colour group becomes a surface treatment
its colours are made with, and a finish named like a colour prices it. Profiles without a weight
can't price a finish per kg, so some archives' finishes stay unpriced. Still missing: the kit rows left out (profiles,
rows by size, other formulas), gaskets measured on the sash or glass rather than the window's
outer size, the hardware makers' own kit files some archives carry,
and the picked defaults compared with the supplier's own. Doors import: a series' door leaf is
the first sash whose description names a door (*porta*, *portoncino*; a French window's
*portafinestra* doesn't, and a double-action leaf comes last), the bottom rail the first profile
with use code 8120 and the leaf's rebate, the threshold the first with 8130, and the door kit the
shortest one-leaf door kit name (inward before outward, double-action not taken). Next:
learn the remaining data files' layout from public catalog downloads (supplier data, never the incumbent's program),
write each finding down in our own words, test with synthetic archives only, and import what
maps onto `catalog::Series`. The importer keeps running nothing an archive contains. Wide range:
it depends on what the files hold.

Imported catalogs are kept in the catalog library between sessions, and `framecraft-cli catalog
import` fills it in bulk. Measured on 89 public supplier archives: every one imports (2,787 series,
229,329 profiles, 1.3 GB of TOML, 96 s on a release build); a few DXF drawings per archive are
skipped as out of range. 2,280 of the 2,787 series get default profiles and 1,520 get bead rules;
the rest lack a frame or sash in the use tables or a glazing table. Checked in the VM on one
imported aluminium series with nothing entered by hand: a new 1200 × 1400 mm two-light window
(one fixed light, one casement) took the picked frame, sash, mullion, beads, colour and glass and
calculated from the archive's own profile and glass prices. 42,726 kits import and 658 series get
kit rules.

### 2. Comparison with the manuals

The incumbent can't be observed. It is installed in the dev VM, but without a licence it stops
at its first screen (the hardware key is missing) and exits. Its licence agreement also restricts
using it to develop or test similar software. The reference is the published manuals and the
screenshots printed in them.

Done: FrameCraft's main window at 1440 × 900 against the manual's main window, Home ribbon and
Design tab. The Home tab has the same groups and items in the same order. The differences found
are listed under gap 17, and the defects fixed (window placement, a missing glyph, wrong and
placeholder icons, cut-off labels).

Next: the same side-by-side for the screens the manuals show (the style designer's sections, the
job and estimate dialogs, the database tables, the printouts), and the manuals' worked numbers
(the sliding-door kit counts, the facade static check) as tests once those features exist. The
cutting list and estimate are checked against values worked out by hand; repeat that on an
imported supplier series once gap 1 lands. Screenshots stay in the local notebook and are never
committed.

### 3. Non-rectangular shapes

Styles are a rectangular frame. Arches (round, segmental, Gothic), raked heads, trapezoids and
free polygons need curved and angled members in `geom`, bending allowances in `calc`, and the
split tree working inside a shape.

### 4. Sliding, folding, pivot and doors

Fixed lights, hinged sashes and one-leaf hinged doors exist. A door opening (hinges left or
right, inward or outward) takes the series' door leaf and door kit, a bottom rail across the
leaf, and a threshold in place of the bottom frame member; `style.threshold` sets the threshold
under a door (the default), always or never. Missing: two-leaf doors (a fixed and an active leaf,
the meeting stile), side panels, double-action doors, and the sliding, lift-and-slide, folding and
pivot styles, which each need their own overlaps, tracks and hardware rules.

### 5. Joints and compound members

Each member is one profile, mitred or butted. Missing: a joint choice per corner and per
mullion end (the incumbent's multi-joints), couplings between frames, reinforcements and compound
profiles, beads as separate cut pieces, and georgian bars.

### 6. Style library and job tools

A style lives only inside its item. Missing: saving a style to a library and reusing it, templates
and the wizard that builds a style from a few questions, storing an item into another job,
copying between jobs, labels and the job history. FrameCraft's left panel shows open jobs where
the incumbent shows the series' styles ([`feature-names.md`](feature-names.md)).

### 7. Estimate depth

The cost cascade and its printout exist. Labour rates, per-job expenses, kits, panels and
surface treatments come from the catalog's tables, and an estimate preset fills the job's pricing
in one step (`job.applyEstimateConfig`). Price lists hold what one window style sells for across a grid of sizes,
per customer if wanted (`catalog.createPriceList`). Missing: pricing a job's positions from a
price list instead of the cascade, the offer document with its texts, revisions and alternatives inside one job, and zero-cost items.

### 8. Printouts

Five printouts: style sheets, materials, cutting list, bar plan and estimate. The incumbent has
about twenty, a print preview, printer setup and a company header. FrameCraft's page numbers
restart in each printout; a print run should number its pages through.

### 9. Calculation depth

Accessories come from kit rules on opening kind and size. Missing: optional groups the user
switches on per item, fitting parameters asked at calculation time, and quantities by area.

### 10. Thermal

Uw per item by the area method, with Uf per profile and Ug and Ψ per glass from the catalog's
thermal tables when they are filled in. Missing: the thermal printouts.

### 11. CE marking and factory production control

The company's CE setup (manufacturer, notified body, DoP numbering) is saved per user
(`ce.setup`), and the catalog has a CE certificates table per series. Missing: the declarations of
performance and labels printed from them, and the production control records the manuals
describe.

### 12. Production

Production times are stored per item and not used. Missing: machining on profiles, CNC output,
lots, carts, the schedule, and an offcut store the optimiser draws on across jobs.

### 13. Platforms and stability

`cargo xtask ci` and one manual run, both on Windows 11. Linux and macOS have never run the app,
and the wasm build is only checked to compile. A QA pass on each platform, with screenshots, is
the next step.

### 14. Localization

English and Italian: the window, the errors it shows and the printouts, with Italian number,
money and date formats; the language is picked at start (`--lang`, `FRAMECRAFT_LANG`, the saved
choice, the OS) and switched live from View → Language. Labels are written fresh, never taken from
the incumbent's translations. Next: French, German and Spanish, each a new `locales/*.toml` and a
`Lang` variant; a translator's review of the Italian.

### 15. Units

Millimetres only. Inches and feet-and-inches entry and display need a unit setting per job and
formatting in the UI and the printouts.

### 16. Facade module

Not started: facade parameters, the wizard, static checks, joints and floors.

### 17. Interaction fidelity

The canvas selects lights, and its right-click menu runs the style commands (add a mullion or
transom, split, merge, opening, glass, sizes) through forms. Drawing mullions by dragging,
resizing parts by their dimension lines and the incumbent's keyboard habits still need to be
built and compared tool by tool.

From the side-by-side with the manuals' screenshots (gap 2):

- The Design tab is wider than a 1440-pixel window. Its last panels sit off the right edge and
  only the thin scroll bar that shows on hover reaches them, not the wheel.
- The incumbent draws on a grey gradient with shaded profiles; FrameCraft draws flat on white.
- Its right panel is a property grid with a selector and a tree of the style's components
  (profiles, glass, panels, kit, accessories, with counts); FrameCraft has collapsible sections.
- Its left panel browses style files by series with a preview; FrameCraft lists open jobs (the
  style library is gap 6).
- Its status bar has cursor coordinates, a progress bar, toggles and a zoom slider.
- An application button and a quick-access bar sit in its title bar.
- The style tools FrameCraft lacks still show a placeholder icon.
