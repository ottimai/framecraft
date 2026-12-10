# FrameCraft Roadmap

**Stage: pre-alpha** · next: alpha, ~5–11 h away (one agent)

> **Last reviewed:** 2026-11-15 · **Last updated:** 2026-12-10 · **Change:** patch (M1.bm: Profile database opens the Database window) · **Target:** FP PRO 9.7.1

FrameCraft is a clean-room, open-source, pure-Rust reimplementation of the window and door
fabrication workflow of FP PRO 9.x, drivable by agents through the CLI and a JSON control
channel. This page is the one-page summary; agents choosing work start with
[`docs/gaps.md`](docs/gaps.md). The full assessment is
[`docs/target-app-parity.md`](docs/target-app-parity.md).

## Headline numbers

| | Value | Kind |
|---|---|---|
| Menu/command breadth | **43.1%** (56 / 130) | measured, [`docs/parity-checklist.md`](docs/parity-checklist.md) (`cargo xtask parity`) |
| Feature breadth | **~38%** | estimated, [`docs/target-app-parity.md`](docs/target-app-parity.md#by-feature-area) |
| Ready for real work | **~35%** | estimated, same doc (dimension weights and scores) |
| Remaining to alpha | **~5–11 h** one agent | estimated |
| Remaining to full parity | **~271–546 h** one agent | estimated |

Hours are one agent working sequentially, at about one agent-hour per 1,000 added lines
([how the hours are calibrated](docs/target-app-parity.md#how-the-hours-are-calibrated)). Grades
come from the published manuals and from the incumbent itself, which runs in the dev VM (no
supplier series is installed in it yet).

## Stage

**Pre-alpha.** One vertical slice works end to end on FrameCraft's own data: import or load a
series, design rectangular windows and doors from fixed lights, hinged sashes and door leaves, keep them in a job,
calculate the cuts, glass, accessories, weights and costs, optimise the bars, and print style
sheets, materials, a cutting list, a bar plan, an estimate and the offer to the customer in a
colour theme with the company's logo and texts. It works on the invented Demo 70
series. A catalog's tables are edited in the Database window. A folder of profile section drawings (`.dxf`, a USB stick's for one) imports as a series. A real supplier's series imports with
its profile prices, accessories, glass, colours, picked defaults, glazing beads, accessory kits (sized rows, choice groups and the profiles they cut to length included), the hardware makers' fittings tables, colour prices and door profiles and kits, and calculates as imported, one-leaf doors included. The main window has been compared side by side with
the manuals' screenshots; the other screens have not.

**Alpha gate:** a fabricator can price, cut and print a real supplier's casement window and door
job end to end, and the cutting list and estimate agree with values worked out by hand from the
series' rules ([alpha gate](docs/target-app-parity.md#alpha-gate)). Work: supplier catalogs (gap
1, 1–3 h) and the comparison with the manuals and a supplier series checked by hand (gap 2, 4–8 h).

## By dimension

| Dimension | Ready | Hours | Doc |
|---|---|---|---|
| Features (depth) | 29% | 229–448 | [target-app-parity](docs/target-app-parity.md#by-feature-area) |
| Supplier data | 55% | 1–3 | [gaps](docs/gaps.md#1-supplier-catalogs) |
| UI/UX fidelity | 20% | 32–63 | [gaps](docs/gaps.md#17-interaction-fidelity) |
| File exchange | 20% | 0.5–1 (DXF drawings) | [gaps](docs/gaps.md#18-profiles-from-dxf-drawings) |
| Stability | 50% | 6–12, with platforms | [gaps](docs/gaps.md#13-platforms-and-stability) |
| Platforms | 35% | with stability | [gaps](docs/gaps.md#13-platforms-and-stability) |
| Localization | 50% | 8–16 | [gaps](docs/gaps.md#14-localization) |

## Features

| Area | Ready | Hours | Gaps |
|---|---|---|---|
| Catalogs and the database | 45% | 30–60 | 1 |
| Style designer | 30% | 65–122 | 3, 4, 5 |
| Jobs | 50% | 10–20 | 6 |
| Calculation | 45% | 15–30 | 9 |
| Bar optimisation | 60% | part of 12 | 12 |
| Estimate | 40% | 11–22 | 7 |
| Printouts | 30% | 13–22 | 8 |
| Thermal transmittance | 35% | 4–7 | 10 |
| CE marking and quality | 10% | 12–24 | 11 |
| Production and machining | 5% | 40–80 | 12 |
| Facade module | 0% | 60–120 | 16 |

The rest of the hours are the comparison with the manuals (gap 2), platforms (13),
localization and units (14, 15) and interaction fidelity (17).

## Upcoming

Ranked; detail in [`docs/gaps.md`](docs/gaps.md).

1. Correct cuts from supplier catalogs: the two-sash meetings still off (Domal's rebated
   stiles, hidden sashes, dummy mullions), the bead a light takes by its glass, and a door of one
   real series checked by hand: 1–3 h (in gap 1).
2. Supplier catalogs: the kit rows still left out (formulas of the other sashes' widths `O2`…, `AE` once, `SX`; gaskets on the sash; other conditions), the hardware makers' two-sash tables, and one real series checked by hand end to end: 2–5 h.
3. The rest of the side-by-side with the manuals' screenshots (style designer sections, job and
   estimate dialogs, database tables, printouts): 4–8 h.

## Progress log

- **2026-12-10** · M1.bm: Home ▸ Tools ▸ Profile database opens the Database window on its
  profiles. The incumbent's item starts its separate archive program (profiles, fittings, kits,
  colours and treatments, per its 9.5 manual); FrameCraft's item ran the catalog list instead,
  which opens nothing and only said "done", so it seemed not to work. The catalog list moves to
  Database ▸ Catalogs as FrameCraft's own item and says how many catalogs there are and which one
  the job uses. Menu breadth 43.5 → 43.1%: the item now shares the Profiles item's command, which
  the count takes once, and the catalog list is no longer counted as the incumbent's.
- **2026-12-05** · M1.bl: the DXF import reads the use table of a drawing folder. The incumbent
  keeps `SHAPES.DAT` beside a series' drawings, with each profile's uses and shape; a profile
  now takes its role from it (the role an archive's use tables give) and from its description
  only when the table says nothing FrameCraft has a role for. The layout was found by reading
  the files and checked on the 2,655 tables of 89 supplier archives: all read to the last byte,
  and 99.6% of 198,028 profiles get the role the archive's own tables give. The incumbent's
  database names the codes and the shapes. On the stick's 74-profile folder four roles change
  and the default mullion is the profile listed as one. No parity number moves.
- **2026-12-04** · M1.bj: the Assistant panel at the window's right edge, shown by default. An AI
  model behind any OpenAI-compatible endpoint (OpenRouter's DeepSeek V4.1 Flash by default) is
  told every command and works on the job through them, one undo step each; a command that
  touches a file or drops unsaved work waits for the person's Allow. The new `assistant` crate
  sends the requests through the system's curl, like the updater. The incumbent has no such
  panel, so it moves no parity number.
- **2026-12-03** · M1.bh: a profile in a finish is priced at its supplier's own price. The
  archives' profile prices in other finishes and per colour group are kept on each profile and
  come before the finish's rate per kg. The rate was within 1% for 65% of the 100,162 prices
  kept but 30% off at the 90th percentile, and priced a finish on a profile without a weight at
  nothing. A DOMAL TOP65 window in a group C colour now costs, in its profiles, exactly their
  metres at the archive's prices.
- **2026-12-03** · M1.bg: cuts and estimates checked. A test independent of the optimiser checks
  every bar plan of 3,000 random jobs (each piece placed once, cuts, kerfs and trims within the
  bar to the hundredth, offcuts and scrap adding up). Against an exhaustive count, best-fit
  decreasing took a bar too many in 26 of 1,500 small jobs. A bounded search for fewer bars now
  follows it and none of those jobs is over; over 5,000 mixed jobs it saves 88 of 67,396 bars.
  Whole-bar pricing now charges all the scrap to the pieces. The estimate's line formulas agree
  with FP PRO's own estimate of its demo job, read from its database in the VM: profiles to the
  rounding of the stored values, glass and accessories exactly. The finish rate per kg is 4.8%
  off the archives' per-profile finish prices at the median, so those prices come next.
- **2026-12-03** · M1.bf: the 3D view. The selected item's window is drawn in 3D in the canvas
  (`view.3d`): each profile's section drawing drawn along its piece, sashes proud of the frame,
  beads, glass against its bead, a handle; drag turns it, right-drag moves it, scroll zooms.
  Drawn in software by the renderer, so `export.png` with `view: 3d` gives the same picture,
  and `export.stl` writes the model. Checked on Windows 11 in the dev VM: a two-light DOMAL
  BREAK52 window turned, zoomed and seen from inside and outside, its real section drawings
  drawn. The incumbent's 3D preview (its separate View3D program) cannot be compared: the VM's
  installation has no series with section drawings.

- **2026-12-03** · M1.be: catalogue sheets from DXF. A drawing of several sections imports as
  one profile per section, named by the code in the label beside each (the reader now keeps
  `TEXT` and `MTEXT`), dimension lines and the sheet's border left out; split by default only
  when labels name at least two sections (`split` forces it either way). Checked on a sheet
  made of 12 real sections from the USB stick's folder with their codes beside them: all 12
  read as the same face and depth as their own drawings, with labels above or below; without
  labels the sheet stays one profile with a note, and `split` names them in reading order.
  17,000 drawings of nine supplier archives and the stick's 79 import exactly as before (none
  split: they carry no labels, an aluminium-wood profile's wooden cover drawn beside it stays
  with it).

- **2026-12-03** · M1.bd: glazing accessories. The archive's `.PNF` table (FP Pro's
  `AccessoriRiempimenti`, checked in its database in the VM) imports with each bead rule: the
  glass gaskets measured round the light's glass and pieces such as the beads' corners, counted
  per light, by the light's bead family. Against the fittings FP Pro saved on the glass of 138
  styles that calculate, all are in the estimate for 101 (none before), the glass sizes
  unchanged (112 match); tried on Windows (TOP65 casement: D4010003 and D4210042, 3.7 m each,
  the glass's perimeter, as FP Pro's style). The Database writes a bead rule's items in its
  row, and a long list field scrolls in its box.
- **2026-12-03** · M1.bb: glazing bead families and a bead per side of a light. A series' glazing
  table names a bead family on each row (Domal's TOP65 has eight, one a 3+1 with a clipped bottom
  bead under three snap-in ones); the import keeps each family and its bottom bead, a light picks
  its family (`style.glazingBead`, Selection panel and form) and Define profiles sets a side's
  bead, each side's glass placed by that side's bead. A bead's seat for a glass is now the first
  record in the node files taken in path order, as FP Pro lists its series folders. Against FP
  Pro's glass sizes in 169 styles with each piece defined as drawn, 112 match (98), 13 closer,
  none further; tried on Windows (TOP65 casement switched to the 3+1 family: the bottom bead
  D3290028, the others D3290037). Menu breadth 42.7 → 43.5%.
- **2026-12-03** · M1.ba: a job draws at once with the profiles it imports from DXF. Tried on
  Windows end to end (the USB stick's TR_590TH folder picked in the native folder dialog), the
  import added series TR_590TH to the job's catalog but the job kept its old copy, so a new
  door/window refused the series until Use in the active job. Now an import into the job's
  catalog, or into a new catalog while the job has nothing drawn, is the copy the job uses (the
  result says `in_job`); other open jobs keep theirs, as after any catalog edit. The status bar
  names the series and counts the profiles read and the drawings left out, and the form's path
  field is as wide as the others.
- **2026-12-03** · M1.az: a slide-in sash's glass placed glass by glass. A sash that holds its
  glass with no bead takes its glass bite from its own glass nodes (M1.at), and those place each
  glass separately too (Twin's WX7123F: a 28 mm unit 4 mm short of its start line, a 6_12_6 one
  5), where FrameCraft kept the most common. Such a profile now keeps its place for every glass,
  and the light's glass takes it when no bead the profile places seats it. Against FP Pro's glass
  sizes in 169 styles with each piece defined as drawn: 98 exact (92), 64 off (70), 7 styles
  closer and none further (Twin's WX710 slide-in windows 2.1 mm → 0, CX450 F2A_VI 9.5 → 0).
  Import version 32.
- **2026-12-03** · M1.ay: the glass's seat in its bead, glass by glass. FP Pro's node files seat
  each glass in a bead separately, and the seat changes with the glass (Alumil's S60431: a 6_12_6
  unit 14.8 mm in front of its start line, 6_20_6 13.2, 48 mm 12), while FrameCraft kept one
  place per profile, so Alumil's sashes were about 3 mm a side off. Each bead now keeps its seat
  for every glass and each holder where its beads start on it, and a light's glass sits where
  its bead seats it: by the glass's code (an imported catalog's glass table uses the nodes'
  codes), else its thickness, a pane-coded glass first. Over the 20 public archives 2,062 beads
  seat 26,433 glasses. Against FP Pro's glass sizes in 169 styles with each piece defined as
  drawn: 92 exact (76), 5 within 1 mm (8), 70 off (83); with the defaults 46 exact (44). Four
  styles went from right or nearly to off (Alumil's S77 fixed window, Gastaldello's EL50N and
  EL76E two-sash, Rabel's 720-F), their nodes giving another place than FP Pro cuts. Import
  version 31.
- **2026-12-03** · M1.ax: DXF drawings from other CAD programs. The DXF reader now draws blocks
  where they are inserted (scaled, turned, mirrored, repeated, nested), splines (rational ones
  included) and ellipses, and reads the header's units: a profile drawing in centimetres, metres
  or inches comes in in millimetres when that gives a plausible section, else as millimetres with
  a note (drawings made in mm on an inch template). The archive importer's version is raised, as
  39 of its 228,836 drawings insert blocks. File exchange 18 → 20%; gap 18 0.5–1 h (several
  profiles in one drawing, `.dwg`); total 269–541 h.
- **2026-12-03** · M1.aw: profiles from DXF drawings. Database ▸ Catalogs ▸ Import profiles from
  DXF… (`catalog.importDxf`) reads a folder of profile section drawings (a system's drawing
  folder, a supplier's DXF set, a USB stick), its subfolders' included, or single drawings, into
  a series named after the folder, in the job's catalog or a new one that takes the job's
  catalog's glass and colours. The incumbent's drawings read in full (role from the description,
  face and a frame's wing from the calculation lines, weight and bar length from the attributes;
  its additional drawings with an `.ADD` record are left out), plain ones by their extent; the
  series' empty defaults are filled so a window calculates at once, and one catalog undo takes the
  import back. A real 79-drawing folder from a USB stick gave 74 profiles and a two-light window
  that calculates. File exchange 15 → 18%, ready ~34 → ~35%; gap 18 (blocks, splines, ellipses,
  units) 2–4 h; total 270–544 h.
- **2026-11-27** · M1.av: the customer offer. `print.offer` prints the job's positions and totals
  for the customer as the incumbent's offer program does, from the manual's screenshots of it: a
  block per position with its drawing, description, size, pieces, variants and prices, in the
  bars of one of its six theme colours (orange, light blue, grey, black, green, violet) or any
  `#RRGGBB`. Around them, each optional: a cover with the logo, a title and a photo, a covering
  letter, a page about the company with a picture above or below its text, a closing text after
  the totals, the general terms of sale and a back cover with the company's details. Each inner
  page carries the logo, the date and offer number and the company at its foot. Customer offer
  setup (`offer.setup`, under Estimate ▸ Print) sets them in one form, saved with the app's
  settings like the CE setup; the company and address default to the CE marking's. Pictures are
  PNG or JPEG, checked when set and read again when printed, so a missing one stops the print and
  says which. The texts are the user's, in English or Italian printouts alike.
- **2026-11-27** · M1.au: the bead for the glazing rebate. A series' glazing table gives its beads
  by the rebate of the profile holding the glass and by the glass's thickness, but the import kept
  only one rebate's rows, the sash's, so a fixed light in a frame with a deeper or shallower
  rebate took the sash's bead, or none. Every profile now keeps its rebate (`Sede vetro`), the
  bead rules come from every rebate, each marked with its own, and a light takes the bead for its
  holder's rebate: the sash's, or for a fixed light the profile at its top. Over the 20 public
  archives 3,406 profiles have a rebate, and 2,876 bead rules come in where 1,496 did, 106 series
  having rules for several rebates. Checked against the beads FP Pro saved in the same 169 styles,
  with each piece defined as drawn: 72 take FP Pro's bead (47 before), and none that took it
  before has lost it. The glass sizes are as before in every style. A bite of the glass per bead,
  from the nodes of a profile with each bead, was tried and left out: it put 9 styles closer and
  11 further off, the nodes of a bead often having no measured place.
- **2026-11-27** · M1.at: slide-in glass. A sash that holds its glass with no bead (Twin's
  `vetro infilare` sashes, a structural-glazing vent) has no bead nodes, so its glass ran to the
  line its face ends at. Its own nodes with the glass give where the glass's edge is from its
  start line, and that is now its glass bite, the most common over its nodes. The start line
  may be the sightline, so the glass may run into the profile as far as its outer edge: Twin's
  RX70203 takes +16.75 mm, its CX60203 −10. Over the 20 public archives 3,441 profiles take a
  glass bite from the nodes (2,832 before). Checked against FP Pro's glass sizes in 169 styles:
  with each piece defined as drawn 76 exact and 8 within 1 mm (58 and 7 before), 19 styles
  closer and none further off; with the series' defaults unchanged (44 and 4). Twin's CX600,
  RX600 and RX700 `VI` styles and its CX700 styles now cut as FP Pro does: the CX600 casement at
  1000 × 1500 mm cuts its glass 850 × 1350 mm (it was 870 × 1370). Still off: the CX450 two-sash
  `VI` (9.5 mm), whose sash's nodes place a different glass at a different place. Numbers
  unchanged.
- **2026-11-27** · M1.as: frame wings. FP Pro measures a window at its frame's end line, the
  calculation line where a Z frame's wing, lapping the wall round the opening, starts. Over the
  archives' one-light styles the size is the frame's section box less both end lines for Z
  frames (145 of 149 in seven archives) and the box itself for L frames, whose end line is their
  outer edge (215 of 215). The import gives a frame or threshold whose end line lies off its
  outer edge (0.5 to 150 mm in, and at least 1 mm short of its face) that much wing; the
  calculation cuts the frame round the window grown by its wings and takes the face less the
  wing from the light, and the elevation draws the wings outside the window's size. Over the 20
  public archives 2,944 profiles take a wing. Checked against FP Pro's own glass sizes in 169
  styles: with each piece defined as drawn 58 exact and 7 within 1 mm (11 and 6 before), with the
  series' defaults 44 and 4 (37 and 4); 74 styles closer, 9 further off. The Twin Z frames, the
  Gastaldello EL series, Ponzio's PNT65TT and PNT75TTH and Domal's TOP55 now cut as FP Pro does.
  Further off, each already wrong before: Alexia's 74MAGNUM doors and hidden sash, Edilsider's
  AL_NAT70 door and Twin's slide-in glass (`VI`) styles, whose sash had offset the frame's error.
- **2026-11-27** · M1.ar: per-piece profiles. As FP Pro's Define profiles (Design ▸ Piece) does,
  `style.defineProfiles` picks the profile a piece takes from its series' profiles: one side of
  the frame or of a sash, every side at once, or the mullions and transoms of a split; an empty
  choice goes back to the series' default. The calculation cuts each member from its own
  profile (its face, overlap, glass bite and joints), so a sash's bottom rail, a frame's
  threshold or a heavier mullion can differ from the rest. Define profiles… is on the canvas
  menu and under each light and split in Properties, which also list the profiles chosen.
  Checked against FP Pro's own glass sizes in 169 public styles of one or two lights,
  each piece defined as the style names it: the ECO68 styles drawn with a non-default sash or
  meeting stile (FIN 1AR with 560592, 2AR-STULP, ZT, SPORGERE) now come out as FP Pro cuts them,
  where none did with the series' defaults. Overall fewer match than with the defaults (11 exact
  and 6 within 1 mm, against 37 and 4), because the pieces then take profiles whose numbers are
  wrong: the Twin Z frames (CX60102, start 50) place the light 22 mm further in than FP Pro,
  which places it as for the L frame (28); the Alumil S67 and S91 beads; the ECO68LL 561592
  glass bite. FP Pro's dialog also offers profiles from other series, which this one does not
  yet.
- **2026-11-27** · M1.aq: two-sash windows meet with no mullion. Two leaves side by side now
  meet the way FP Pro's `ZT` and `STULP` styles draw them: `style.setMeeting` (the Meeting
  picker in Properties, Leaves meeting… on the canvas) makes a vertical split's divider a
  meeting instead of a mullion, rebated (the secondary leaf's stile closes over the main one) or
  closed by a cover fixed on the secondary leaf, and names the main leaf (the right one by
  default). A series' meeting rules (`[[series.meetings]]`: the leaf profile, the kind, the
  stile or cover, the gap between the leaves' meeting edges and the cover's trim) are read from
  the archives' sash–sash nodes: over the 20 public archives 1,979 nodes give 1,188 rules in 170
  series (260 rebated, 928 with a cover), and the styles' cover pieces give 492 trims. The leaves'
  glass is set symmetrically about the axis, the cover is a member cut to the leaves' height less
  its trim, and the elevation draws no mullion, the cover over both leaves and a handle on the
  main leaf only. Against the glass sizes FP Pro saved in 66 two-sash windows: 31 are right at
  the meeting side (within 0.6 mm; Gastaldello's ECO68 at 1400 × 1500 mm cuts 567.5 × 1348 mm
  with a cover and 579 × 1348 rebated, as FP Pro does), 16 are off by the same amount on every
  side (the series' one-sash error), 19 are off at the meeting side (Domal's TOP55 and TOP65
  rebated by 1.5 mm, Twin's `VI` styles and Alexia's hidden sash by 10 to 20, Alumil's S77 with
  a dummy mullion by 12) and 2 styles' sashes have no rule. The cover's trim is not checked against a saved cut, two-sash kits and hardware
  still take each leaf's one-sash kit, and a position can't pick a series' other sash. Import
  the archives again (import version 26).
- **2026-11-27** · M1.ap: outward-opening sashes take their overlap. The node files draw an
  outward-opening sash with its frame moved through the depth, and some series move both
  profiles; those nodes were skipped, so such a sash overlapped its frame by 0 and its glass came
  out too big by twice the overlap. They are now read for a sash without a usable node as drawn
  (where both exist, the ones as drawn win: some moved nodes are drawn loosely). Over the 20
  public archives 9,367 frame–sash nodes are read, 6,863 before; 1,785 sashes and bottom rails
  take an overlap (536 on the default frame), 1,309 before, and none of those changes. Against
  the glass sizes FP Pro saved in 56 one-light styles, 6 now match exactly and 8 within 1 mm (4
  and 6 before): Gastaldello's ECO68 outward casement (FIN SPORGERE, sash 560589) at 1200 × 1500
  mm cuts its glass 1010 × 1310 mm as FP Pro does, 1022 × 1322 before, and Sistemas' KONCPT40
  tilt-turn 848.2 × 1348.2. Numbers unchanged.
- **2026-11-27** · M1.ao: section drawings read from their local frame. A profile's face was
  measured from its drawing's lower or left edge, but about one drawing in fourteen (2,047 of
  29,098 with calculation lines over the 20 public archives, 1,193 of them turned) has the
  profile's outer edge at the other side. Three more attribute definitions say which:
  `FP_LCS_ORIG` the outer corner, `FP_LCS_INTERN` a point from it towards the light and
  `FP_LCS_HOT` one towards the inside. The face is now measured from the side the origin is on,
  and the section is drawn from it and from the outside, so the node files' places line up: of
  5,313 frame–sash nodes, 5,262 now agree with the bead–glass relation, 4,983 before. 15,006
  profiles take their face from the lines (14,881 before) and 1,309 an overlap (1,304); 198
  frames, 170 sashes and 11 bottom rails change face, 36 of them a series' default. Aluk's PL80
  frame K154 takes 78 mm from the light, not 36: a 1200 × 1400 mm fixed window's frame is cut
  1200 and 1244 mm, square, hand-checked again (M1.an's 1328 mm came from the misread face).
  Gastaldello's ECO68 sash takes 53 mm, not 22: its casement's glass is cut 1034 × 1234 mm, not
  1096 × 1296. Aluk 45N and Rabel R3600 cut as before. Numbers unchanged.
- **2026-11-27** · M1.an: series without a default sash or mullion calculate their windows. The
  calculation looked up the series' sash, mullion and transom before anything else, so a series
  without one calculated nothing, not even a fixed window: 191 of the 342 series with a default
  frame over the 20 public archives, 133 of them with no sash. Now a light that opens takes the
  sash and a divider its mullion or transom, and a window that needs one the series lacks is an
  error naming it. Aluk's PL80 (its
  frame cut long) now cuts a 1200 × 1400 mm fixed window's frame 1200 and 1328 mm, square, and
  Rabel's R3600 49 Step casement (its frame cut short) 1400 and 1158 mm, its sash 1142 × 1342 mm
  mitred and its beads 1058 and 1213 mm, square, all hand-checked. Numbers unchanged.
- **2026-11-27** · M1.am: the profiles' corner joints from the styles' preview drawings. Every
  imported frame, sash and bead was cut mitred, but many series cut their beads square with the
  horizontals running through, and some their frames. A style file (`str/*.STR`) draws its
  pieces in a preview, each bar by its four corners, before it lists them: a bar with slanted
  ends is mitred, one cut square is long or short as the horizontals or the verticals run
  through. A frame, sash or bead takes the most common over its series' styles, else over every
  style with a profile of its code (a range's styles draw their beads from a folder of common
  profiles). Over the same 20 public archives 9,132 of 9,223 styles match their pieces and give
  3,394 frames, sashes and beads a joint: 2,357 mitred, 673 long (573 of them beads) and 364
  short (289 frames). Aluk 45N's bead K1606 is now cut 1144 mm across and 1291.2 mm up, square,
  on a 1144 × 1344 mm light, hand-checked. Supplier data 54 → 55%; gap 1 1–3 h, alpha 5–11 h,
  total 274–549 h.
- **2026-11-27** · M1.al: glass bites and the mullions' reach into the frame from the node
  files. An imported profile's glass ran to the line its face ends at, and a mullion or transom
  stopped at the frame's, so the glass was cut too big and the mullions too short. The node files
  that draw a glazing bead on its profile and the glass in its bead now give where the glass
  stops: from the profile's start line to the bead, across it, and on to the glass's edge, 5 to
  9.5 mm short of the line on most series. It is kept as a negative glass bite, the most common
  over the profile's beads. The nodes of a frame or threshold with a mullion or transom give how
  far the bar reaches into the frame, most often 4.5 or 5 mm. Over the same 20 public archives
  2,831 profiles take a glass bite from 70,623 bead and glass nodes and 343 mullions and transoms
  an engagement from 2,755 nodes (148 on the series' default frame or threshold). Aluk's 45N
  casement at 1200 × 1400 mm now cuts its glass to 1040 × 1240 mm (it was 1054 × 1254), and a
  1200 × 1400 mm fixed window split by a mullion cuts the mullion to 1353 mm (it was 1344) and
  each glass to 543 × 1330 mm, hand-checked. A light too small for its glass is now an error.
  Supplier data 53 → 54%; gap 1 1–4 h, alpha 5–12 h, total 275–550 h.
- **2026-11-27** · M1.ak: faces from the calculation lines, sash overlaps from the node files.
  An imported profile's face was its drawing's whole extent and every sash's overlap 0, so frames
  and mullions took too much of the light and sashes were cut to the light. The drawings' marked
  calculation lines (`VC_START`/`VC_END`, `HC_*` when drawn turned) now give a frame's, sash's,
  threshold's and bottom rail's face up to where its light or glass starts, and a mullion's and
  transom's between its two lines. The binary node files that draw a sash on its frame give each
  sash and bottom rail its overlap, the most common on the series' default frame or threshold,
  negative for a flush door leaf. Over 20 public archives 14,881 of 30,560 profiles take their
  face from the lines and 1,304 sashes and rails an overlap from 6,863 nodes, mostly 6 mm on the
  casements. Aluk's 45N casement at 1200 × 1400 mm is now cut to a 1156 × 1356 mm sash (it was
  1110 × 1310), hand-checked. The glass's bite and the mullions' reach into the frame are next.
  Gap 1 2–5 h, alpha 6–13 h, total 276–551 h.
- **2026-11-27** · M1.ai: kit rows on the sash's size. A kit formula on the sash's size
  (`H+AE+AE`, `O1+AE+AE`, `(O1+AE+AE)/2`, `H+AE+AE-HND`: the opening or the first sash's width
  with the profiles' overlap `AE` on both sides) was left out, which dropped most of Metra's and
  Ponzio's size conditions. The rows are now read on the outer size of the sash the kit is fitted
  to. Over the 90 public archives 5,135 more profile pieces and 24,307 more pieces import, 365
  more kits are kept and 2 more optional kits are offered; no kit item is lost. A kit of the
  transmission rods alone (`PSCUDO 1A - ASTE`), kept now, is no window's kit, so no rule changes.
  Metra's NC65STH sliding rods cut to 650, 199.5, 593 and 1012.5 mm on a 1220 × 1420 mm sash, read
  by hand against the kit's rows, and its track set and stay are picked by the sash's width. Gap 1
  2–5 h, alpha 6–13 h, total 276–551 h.
- **2026-11-27** · M1.ah: kit rows on the outer box. A kit formula on the outer box's width and
  height (`LBOX`, `HBOX`: Domal's tracks and drips `LBOX-98`, Alumil's frame gaskets
  `2*LBOX+4*HBOX`) was left out. The manual defines the box as the window's outer size, which
  FrameCraft's `L` and `H` already are, so the rows are read as `L` and `H`. Over the 90 public
  archives 8,496 more profile pieces, 1,103 gaskets and 1,465 pieces import, 41 more profiles
  are copied in, 710 more kits are kept and 44 more optional kits are offered; no kit rule is
  lost, and 14 Alumil gaskets add their box rows to their plain ones. Domal's TOP65 casement at
  1200 mm cuts its drip to 1058 mm, read by hand against the kit's row. Gap 1 2–5 h, alpha
  6–13 h, total 276–551 h.
- **2026-11-27** · M1.ag: kit pieces on the handle's height. A kit's rows measured on the
  handle's height (`HMAN`, `HND` in a formula: Aluk's drive rods `H-HMAN-215` and `HMAN-123`,
  Metra's `HND-67`) were left out. The incumbent asks for the height when a window goes into a
  job, and the archives store none. Now the pieces are cut on the item's handle height
  (Properties ▸ Item, `position.setHardware`), else on the highest the kit's own items are made
  for.
  With neither they are left out, with a warning that names them; FrameCraft invents no height.
  Over the 90 public archives 1,718 more kit items import, all profile pieces (Aluk 123–125 per
  archive, Metra 109–110, Ponzio 20), and 37 more profiles are copied in. No kit rule or item is
  lost. Aluk's 45N 1300 × 1500 mm tilt-turn with the handle at 1000 mm cuts its drive rod to 328
  and 857 mm as well as the three pieces before, read by hand against the kit's rows. Gap 1
  2–5 h, alpha 6–13 h, total 276–551 h.

- **2026-11-27** · M1.af: kit profiles cut to length. A kit's rows of kind 10 are profiles cut
  to length: drive rods, tracks, a sliding sash's interlock. Each piece is the window's height,
  width or a formula of them (`(H-312)/2`) plus the row's length offset, which also cuts a
  gasket's runs. They were left out, so a tilt-turn took none of its drive rods. Now the pieces
  are on the cutting list (square cuts) and the bar plan, weighed and priced like the series'
  profiles, which are copied from the range's common series when the series lacks them. Over the
  90 public archives 41,830 kit items are profiles and 2,942 gaskets take an offset; 450 profiles
  are copied, kits 50,567 → 51,709 and optional kits 4,896 → 5,031 (kits that were empty before),
  and Gastaldello's EL60 gains its casement kit. A count of tracks in a kit's name (`1B`) now marks
  a sliding window's, so Domal's SLTB65 drainage cover is not taken as a casement's. Aluk's 45N
  1300 × 1500 mm tilt-turn cuts its drive rod to 615.5, 551.5 and 551 mm, read by hand against
  the kit's rows. Supplier data 52 → 53%; gap 1 2–6 h, alpha 6–14 h, total 277–552 h.

- **2026-11-27** · M1.ae: hardware makers' selection tables. The `.roto` and `.gu` tables some
  archives carry (Roto's and GU's fittings for each window type, by the sash's height and width,
  the hand, the handle height and options such as a strike plate) import as hardware sets: one for
  each one-sash casement, tilt-turn and hopper type, with a kit for each hand. The tables name no
  series, so an item takes one by hand (`position.setHardware`, the Hardware set row of
  Properties, with a handle height or the kit's own); each sash it fits takes the kit for its
  hand, sized on the sash, and a set that fits no sash, or has nothing for its size, says so. Over
  the 90 public archives 395 sets with 709 kits import from 24 archives (Domal's Designo,
  Poolfile and TOP65 GU tables, Askey's Poolfile); 52 rows are left out. A Domal TOP65
  1000 × 1400 mm tilt-turn with `DOMAL_POOLFILE F1-dk` takes its ten GU fittings (40.47 before
  mark-up, read by hand against the table's rows), unit price 434.58 → 508.40. Supplier data
  51 → 52%; gap 1 2–7 h, alpha 6–15 h, total 278–553 h.
- **2026-11-27** · M1.ad: kits of series codes cut short. The older `.fpz` archives cut a series'
  code to eight characters (`PNT75TTH`, `AL_CONCE`) while its kits keep the whole name
  (`PNT75TTHI 1AR`, `AL-CONCEPT 1AR`), so those series got no kit rule. Now a kit whose first word
  starts with such a code and goes on is the series', when no other series' code as long fits it
  (`AL-CONCEPT` is not series `AL`'s), a kit named by the code itself first. Over the 90 public
  archives 848 series get kit rules (818 before) and 585 a door kit (564); no rule changed.
  Ponzio's `PNT75TTH` (21 archives) now calculates with its casement, tilt-turn, hopper and door
  kits: a 1000 × 1400 mm tilt-turn's gaskets and fittings come to 37.98, checked by hand against
  the kit's rows. The hardware makers' kits of gap 1 turn out to be their selection tables
  (`.roto`, `.gu`, 24 archives), next. Grades unchanged.
- **2026-11-27** · M1.ac: optional kits. The `.fpz` import reads the kit groups that take one
  or none, or any (`.KNF`, the 7.0 manual's optional kits pages of the wizard that adds a style
  to a job): each is a series' optional add-ons (locks, burglar-resistance kits, handles,
  gaskets on three or four sides, base fixings), offered to the series the kits are named after
  or linked to by `.KPS`, less its own kit rules' kits and their alternatives. An item ticks
  them, or picks one or none, in Properties ▸ Optional fittings (`position.pickOptionalKit`),
  and their items join the bill of materials sized by the window. Over the 90 public archives
  390 series in 61 archives (Domal, Ponzio, Metra, Aluk and three more) get 892 groups with
  4896 kits; the 818 series with kit rules and the 812 alternatives are unchanged. Looked at on
  Windows with Domal's `TOP65` (a pivot lock and a facade gasket kit: 294.10 → 421.19), and
  Properties now puts every choice group's name above its choices, so long suppliers' names no
  longer widen the panel. Supplier data 50 → 51%, ready ~34%; gap 1 3–9 h, alpha
  7–17 h, total 279–555 h.
- **2026-11-27** · M1.ab: kit groups. The `.fpz` import reads the archive's kit groups (`.KNF`,
  the 6.0 manual's groups of kits): a series' window kit in a group that takes exactly one gets
  the group's other kits for the same window as alternatives, read from their names as the
  rule's own kit was (a mounting variant stays with its window; two-sash, sliding and other
  series' kits are left out), and an item swaps one in for the series' kit (`position.swapKit`, a
  list in Properties ▸ Optional fittings with a way back to the series' kit). Over the 90 public
  archives 366 kit rules of 200 series get 812 alternatives, 15 distinct sets each checked by
  hand; the 818 series with kit rules and 564 with a door kit are unchanged. Looked at on Windows
  with Domal's `TOP55`: the casement swaps `TOP55 1ANTA FIN` for `MINIMALE 1ANTA FIN` and its
  price follows. Groups of optional add-on kits (one or none, any) are not read yet. Supplier
  data 49 → 50%; gap 1 4–10 h, alpha 8–18 h, total 280–556 h.
- **2026-11-26** · M1.aa: Check for updates (FrameCraft's own, `app.checkForUpdates`). It looks
  up the latest GitHub release of FrameCraft's repository (or another source), downloads the
  Windows executable with the system's curl, checks its SHA-256, size and header, and swaps it in
  for the running one; Restart now starts it. Verified end to end on Windows 11 against a local
  HTTPS mirror serving a newer release. No grade changes.
- **2026-11-26** · M1.z: kits linked to series by the archive's `.KPS` table. Some makers name
  their kits after a hardware line (Alsistem's `PLANET 1ANTA FIN`, Aluk's `67IW 1AR` for `77IW`)
  and list the series each is for in a kit–series table; a series none of whose kits is named for
  a window now takes one that table links to it, a described one first. Lock kits (`SERRATURA 1
  ANTA`) and French-window kits (`PORTA/FINESTRA`) are left out. Over the 89 archives 818 series
  get kit rules (596), 240 of them by link, and 564 a door kit (389); no rule was lost, and the
  30 distinct kits added were each checked against their descriptions.
- **2026-11-26** · M1.y: kit rules checked against the kits' descriptions. The `.fpz` import no
  longer takes a sliding window's kit by its description (`scorrevole`, `alzante`, `1 binario`), a
  kit for a sash's sizing errors, a handle's kit or one named after a longer series code
  (`DSLIDE_PA80 1 ANTA` for `DSLIDE`), and a kit named like a casement's but described as a door's
  is the door's. Over the 90 public archives 596 series get kit rules (707): the 111 that lost them
  are five sliding series across the archives' versions (`DASTB65`, `DSLIDE`, `SL1300TT`,
  `SL1600TT`, `SLTB65`), each kit checked by hand, and door rules went from 343 to 389.
- **2026-11-26** · M1.x: optional fittings per item. An item picks the alternatives of its kits'
  choice groups (`position.pickKit`, read with `position.kitChoices`) in the Optional fittings
  section of Properties; a stale pick is warned about and its group takes the defaults. The Demo 70
  tilt-turn kit has a handle group and extras. Gap 1 4–11 h, alpha 8–19 h, total 281–557 h. Not
  looked at in a screenshot yet (no display on the dev host).
- **2026-11-26** · M1.w: kit choice groups. A kit item can be one of a choice group's
  alternatives (the manual's optional kits and fittings), a group taking exactly one, one or none,
  or any of them; a window takes the ones picked by default, and of a group of exactly one with
  none picked the first that fits its size. The `.fpz` import reads the groups from the `.kgo`
  table and each row's group and default from the kit table: 12,028 of the 49,858 kits from 90
  public archives have choice groups, 20,964 groups with 72,171 alternatives, 15,878 picked by
  default. Until now every alternative was counted. Picking others per position is next.
- **2026-11-26** · M1.v: sized kit rows. A kit item can hang on the window's size, as the
  manual's range and distance systems do: up to eight conditions, each a size in a range (the
  window's width, height, perimeter, three sides, the first sash's width, or a formula of the width
  and height such as `L/2+45`), and a count of one per whole distance along such a size, between
  the item's quantity and an optional most. The `.fpz` import reads them from the kit table's
  condition and distance fields (laid out from the archives): 49,858 kits from 90 public archives
  (47,272 before), 149,916 sized items, 707 series with kit rules (684). Domal's TOP55 casement kit
  gives two, three or four hinges by the window's width, checked with the CLI. The count rounds
  down (an assumption: supplier formulas add one distance to round up); a sash is measured at its
  outer width.
- **2026-11-16** · M1.u: doors. A light can open as a one-leaf door, hinged left or right, inward
  or outward: it takes the series' door leaf and door kit, a bottom rail across the leaf and a
  threshold in place of the frame's bottom member (`style.threshold`: under a door, always or
  never), and draws its swing and handle. The `.fpz` import picks each series' door leaf (a sash
  whose description names a door), bottom rail (use code 8120), threshold (8130) and one-leaf door
  kit: 586 of 2,280 series get a door leaf, 1,420 a bottom rail, 1,200 a threshold, 343 a door
  kit. Demo 70 has an invented door leaf, bottom rail, threshold, hinges and lock, and a door is
  checked by hand against its cuts and kit counts.
- **2026-11-16** · M1.t: the `.fpz` import keeps kit gaskets by the metre. A kit item can be a
  length, `qty × (a × width + b × height)` of the window, priced by the metre in the bill of
  materials; the Database window edits the two factors. A gasket row is measured by its code
  (height, width, perimeter, three sides), read off the archives, or by a formula that adds the
  width and height (`2*L+3*H`). 45,745 kits from 89 public archives with 53,899 gasket items;
  sliding kits are no longer taken for a casement (637 series get kit rules).
- **2026-11-16** · M1.s: Italian checked end to end in the VM (every ribbon tab, the tables below,
  the Database forms, CE marking setup, options, estimate presets, expenses, price lists, and the
  printouts). Fixed along the way: the first job starts on the default catalog chosen in Options;
  form fields keep their width when empty; a price list's note on how a size was priced reads in
  Italian; ribbon labels never break inside a word or lose a word ("Nuovo preventivo o
  commessa"); a language switch reports itself in the new language; the bar plan says "1 barra" /
  "1 bar"; and the printout font's "p", "b", "%" and "8" lost a stray stroke.
- **2026-11-16** · M1.r: the Database window's list fields read as text, not JSON: a kit's items
  and a series' bead rules one per line (`A-TTG; 1`), sizes, codes and colours with `;` between
  values, a price grid a row per line and a series' default profiles as `frame = …`. A record
  the catalog lacks reads whole in Italian ("il vetro o pannello `X` non è nel catalogo"). In
  the VM, every table took an added, changed and deleted record through its form in Italian.
- **2026-11-16** · M1.p: the `.fpz` import prices finishes. Each finish and colour group gets a
  price per kg over the mill finish: the median of (finish price − mill price) / kg per metre over
  the profiles priced both ways. A colour group becomes a surface treatment and its colours are
  made with it. In 18 of 89 public archives, 90 colour groups and 245 finishes are priced. Domal's
  five groups come out at €1.75–7.09/kg, the same on all 392 profiles priced both ways. In the VM,
  a window in an imported series calculated at €393.36 in mill finish and at €475.42 in a group-C
  colour (14.87 kg × €2.75 plus waste).
- **2026-11-16** · M1.o: the `.fpz` import reads the kit table. A kit keeps its rows of accessories by
  the piece with no formula or size condition; each series gets a kit rule for its one-sash
  casement, tilt-turn and hopper window, matched by the kits' names. 42,726 kits from 89 public
  archives; 658 series get kit rules. Gaskets by the metre, profiles and sized rows are left out.
- **2026-11-16** · M1.n: the `.fpz` import reads the use, profile-list and glazing tables. Profiles
  get their role by use code; each series gets a default frame, sash and mullion, glazing beads by
  glass thickness, the mill-finish colour and a glass (picked, since archives don't name them; the
  report says to check them). 2,280 of 2,787 public series get defaults and 1,520 get beads. In
  the VM a new window in an imported series calculated with nothing entered by hand.
- **2026-11-16** · M1.m: a profile priced per kg in an archive's `.pro` table gets a price per
  metre from its weight. In the VM, an imported supplier series with its defaults entered priced
  a two-light window from the archive's profile and glass prices.
- **2026-11-16** · M1.l: the `.fpz` import reads the text tables in an archive's `Accessori` folder:
  profile prices per metre (or per kg, by the profile's weight), accessories (by the piece or the metre), glass with thickness, weight
  and price, and colours, at their mill-finish prices. The 89 public archives give 485k
  accessories, 6.9k glass types, 24.9k colours and prices for 50k of 229k profiles (most
  archives list prices for only some profiles). A changed importer re-reads files already in the
  library.
- **2026-11-15** · M1.k: the Database window sorts its rows by any column (click a heading; numbers
  by value, empty cells last) and draws the selected profile's cross-section from its catalog,
  with its width and depth. The Database window gap is closed.
- **2026-11-15** · M1.j: price lists. `catalog.createPriceList` prices the selected window at each
  width and height of a grid (a list, or ranges such as `600-1800/200`) exactly as an estimate of
  that one window would, and keeps the grid in the catalog for every customer or for one, with
  that customer's discount. The Database window lists them and shows the grid.
- **2026-11-15** · M1.i: the catalog library. Imported, duplicated and edited catalogs are kept
  per user between sessions and loaded the first time something uses them; `framecraft-cli
  catalog import` fills the library in bulk. All 89 public supplier archives tried import (2,787
  series, 229,329 profiles); in the VM an imported supplier series priced a position after its
  default profiles, a colour and a glass were entered in the Database window. The archives are
  not in the repository.
- **2026-11-15** · M1.e–h: the Database window. Every Database menu item opens it on its table
  (series, profiles, fittings, glass, panels, colours, surface treatments, kits, estimate presets,
  labour, expenses, profile and glass thermal data, CE certificates); records are added, edited
  and deleted with undo, and the read-only demo is duplicated first. Labour, expenses, kits,
  panels and treatments feed the calculation; CE setup and the app options are saved per user.
  Driven in Italian in the VM.
- **2026-11-15** · M1.8: at the owner's decision the incumbent was then installed in the VM.
  Without a licence it stops at its first screen, a message that the hardware key is missing, and
  exits; its offer tool exits at once too. Nothing past that can be observed, so the grades still
  come from the manuals.
- **2026-11-15** · M1.8: the incumbent's installer was started in the VM. Its licence agreement
  forbids using the program to develop or test similar software, so it was declined at first and
  nothing was installed. Instead the main window was compared with the 8.0 manual's
  screenshots. Fixed from that: the window opens maximised, the dropdown arrow and the Block and
  quality icons are drawn, long labels wrap at a wider width instead of losing a line, and ribbon
  text no longer wraps at the right edge. The remaining differences are in gap 17.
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

- 2026-11-16: M1.u, doors; style designer 25 → 30%, supplier data 43 → 45%, menu breadth 41.2%, alpha 13–28 h.
- 2026-11-16: M1.t, kit gaskets by the metre; supplier data 41% → 43%.
- 2026-11-16: M1.s, Italian end to end and default catalog at start; grades unchanged.
- 2026-11-16: M1.r, Database list fields as text; grades unchanged.
- 2026-11-16: M1.p, `.fpz` colour prices; supplier data 41%, ready ~31%, gap 1 11–24 h, alpha 27–52 h.
- 2026-11-16: M1.o, `.fpz` kits; supplier data 38%, ready ~31%, gap 1 13–27 h, alpha 29–55 h.
- 2026-11-16: M1.n, series defaults and beads from `.fpz`; supplier data 35%, ready ~30%, gap 1 15–30 h, alpha 31–58 h.
- 2026-11-16: M1.m, prices per kg; grades unchanged.
- 2026-11-16: M1.l, `.fpz` tables; supplier data 10 → 25%, ready ~28%, gap 1 20–40 h, alpha 36–68 h.
- 2026-11-15: M1.k, Database window sort and section drawing; gaps renumbered, alpha unchanged.
- 2026-11-15: M1.j, price lists; menu breadth 40.5%, alpha unchanged.
- 2026-11-15: M1.i, the catalog library; alpha unchanged.
- 2026-11-15: M1.e–h, the Database window; alpha 46–88 h.
- 2026-11-15: M1.8, the side-by-side with the manuals' screenshots; alpha 70–135 h.
- 2026-11-15: first roadmap, after milestone 1.
