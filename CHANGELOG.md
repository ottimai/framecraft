# Changelog

All notable changes to FrameCraft. The version is [semantic](https://semver.org/): before 1.0, a
release with new features raises the minor number and one with only fixes the patch number. Each
section, `## [X.Y.Z] - date`, becomes that release's notes ([updates](docs/updates.md)).
The milestone ids (M1.ab) are the commits' and [`ROADMAP.md`](ROADMAP.md)'s.

## [Unreleased]

## [0.15.1] - 2026-12-10

### Fixed

- Home ▸ Tools ▸ Profile database now opens the Database window on the profiles, where the
  catalog's series, profiles, fittings, glass, colours and the other tables are edited (M1.bm).
  It used to run the catalog list, which opens nothing and only wrote "done" in the status bar,
  so the button seemed not to work. The catalog list has its own button, Database ▸ Catalogs ▸
  Catalogs, and now says how many catalogs there are and which one the job uses.

## [0.15.0] - 2026-12-05

### Added

- Import profiles from DXF… reads the use table a profile system's drawing folder keeps beside
  its drawings (`SHAPES.DAT`; M1.bl). The table lists each profile's uses (frame, sash, mullion,
  transom, bottom rail, threshold, glazing bead and others) and its shape (Z, T or L). A profile
  now takes its role from its uses, the same role a supplier's archive gives it, and from its
  description only when the table does not list it or lists no use FrameCraft has a role for,
  such as a multi-purpose profile. Until now the role was always guessed from the description,
  so a profile with no description, or described by another word, came in with no role. The
  series' default profiles prefer one the table lists for the role. On a real folder of 74
  profiles, four roles change and the default mullion becomes the profile listed as a mullion
  instead of a multi-purpose one described as one. The command's result reports each profile's
  uses and shape, where its role came from and the table read. A folder without the table
  imports as before.

## [0.14.1] - 2026-12-04

### Fixed

- Paste (Ctrl+V) in FrameCraft's text fields takes text copied in other programs, such as an API
  key copied from a browser into the assistant's settings, and text copied in FrameCraft reaches
  other programs. The window was built without the system clipboard, so only text copied inside
  FrameCraft could be pasted. On Windows this brings two BSL-1.0 crates, an approved exception
  ([licences](docs/licences.md)).

## [0.14.0] - 2026-12-04

### Added

- The Assistant panel at the window's right edge, shown by default (View ▸ Assistant hides it;
  M1.bj): a conversation with an AI model that works on the open job through FrameCraft's own
  commands. Ask it to add items, set the customer or the dates, split a window, change the glass,
  or calculate and price the job. The model is told every command and runs them with one tool,
  each exactly as a menu would, so every edit is an undo step. The panel lists what it ran, with
  each result. A command that reads or writes a file, or closes a job without saving, runs only
  after you press Allow. The endpoint is any OpenAI-compatible one: by default OpenRouter, with
  DeepSeek V4.1 Flash. Its Settings take the endpoint, the model and the API key (kept in
  `settings.toml`, or `FRAMECRAFT_AI_KEY`). Requests go through the system's curl, the key on its
  standard input ([assistant](docs/assistant.md)).
- Over the control channel, `ui.set` types in the panel and presses its buttons
  (`assistantInput`, `assistantAction`), `ui.inspect` reports its state and `assistant.inspect`
  the conversation.

## [0.13.2] - 2026-12-03

### Added

- Every release carries FrameCraft for Windows x64: `framecraft-<version>-windows-x64.zip`, the
  desktop app and the command line with the read-me, the changelog and the licences, and the
  desktop app alone (`framecraft-windows-x64.exe`) for Check for updates, each with its SHA-256.
  The Release (Windows) workflow builds them for every tag `v<version>` on `main`: when the tag
  is pushed, once a day for a newer tag still without a release, or by hand
  ([releases](docs/releases.md)). It refuses a tag that disagrees with `Cargo.toml` or is not on
  `main`, and never replaces a file a release already has. Every earlier tag on `main` now has its
  release and package too.

## [0.13.1] - 2026-12-03

### Fixed

- The estimate's commission and expenses follow FP PRO's estimate (M1.bi). Commission is now a
  percentage of the industrial cost, like profit, and the three add up to the total cost; it was
  taken on the selling price (the total cost divided by 1 − commission), so with profit at 30% a
  10% commission charged 4.4% of the industrial cost more. The catalog's expenses (transport,
  scaffolding) now come after the total cost, into the taxable amount as they are, and print as
  their own row, Fixed expenses; they were counted in the net cost, so overheads, profit and
  commission were charged on them (about 50% more with overheads at 15% and profit at 30%).
  Checked against FP PRO's own estimates in its 9.5 and 8.0 manuals, which FrameCraft matches to
  the cent, and against its data layer, which adds up the industrial cost, profit and commission
  and prices each expense line as a fixed amount or a percentage of that total.

## [0.13.0] - 2026-12-03

### Changed

- A profile in a finish is priced at its supplier's own price for it (M1.bh). An imported
  archive's profile prices in other finishes (`.pro`) and per colour group (`.CCP`) are kept on
  each profile, under the code of the colour or surface treatment each prices, and the estimate
  takes them before the finish's rate per kg. The rate is the median over the profiles priced
  both ways, so it priced most profiles near their list price but missed many by far. The
  archives at hand list 100,162 such prices (46 of the 90 archives list any). Of those on
  profiles with a weight, the rate was within 1% for 65%, but 30% off at the 90th percentile and
  88% at the 99th. The 36,489 on profiles without a weight it priced at nothing over mill. A
  colour made with a surface treatment takes the profile's price in the treatment, with the
  colour's own rate on top. A profile without a price of its own in the colour, or with one below
  its mill price, keeps the rate. Catalogs imported before need
  importing again to get the prices (the import version is now 35).

## [0.12.0] - 2026-12-03

### Added

- Bar optimisation looks for fewer bars (M1.bg). After best-fit decreasing, a bounded search
  tries to cut a profile's pieces from fewer bars. It covers up to 200 pieces of one profile and
  colour, takes at most 100,000 steps and keeps best-fit's plan when it finds nothing better. In
  1,500 random small jobs best-fit took a bar too many 26 times and the search none. Over 5,000
  mixed jobs it saved 88 of 67,396 bars.

### Fixed

- Priced by whole bars, an item now pays for all the scrap of its bars (trims, kerfs, remnants
  too short to keep), shared by the pieces' net length. Before, part of it went back to stock
  with the kept offcuts: on a 6500 mm bar of 5200 mm of pieces that leaves a 1264 mm offcut, the
  job paid for 5229 mm instead of 5236 mm.

### Checked

- Every bar plan is checked by a test that works independently of the optimiser, over 3,000
  random jobs. It checks that each piece is placed once, that each bar's cuts, kerfs and trims fit
  its length to the hundredth of a millimetre, and that offcuts and scrap add up. A further test
  checks small jobs against an exhaustive count of the fewest bars possible.
- The estimate's line formulas match FP PRO's own estimate of its demo job, read from its
  database in the dev VM. Profiles match to the rounding of the stored values (176 values: weight,
  raw and treated cost, each line's net cost). Glass matches exactly (24 values: area and cost);
  so do accessories (31 lines), whose price is per piece or metre as in the supplier archives.

### Added

- 3D view (M1.bf): the selected item's window in 3D, in the canvas in place of its elevation
  (Design ▸ Section ▸ 3D view, or 3D view in the View menu). Each profile is its section drawing drawn along its piece, its
  ends cut as the piece's joints are; sashes stand proud of the frame on the inside, glazing beads
  sit on the inner face, the glass sits against its bead (a double-glazed unit as two panes and
  the spacer between them) and each sash has a handle on the side away from its hinges. A profile
  without a drawing shows as a block of its face and depth. Drag to turn the window round,
  right-drag (or middle-drag) to move it, scroll to zoom and double-click for the starting view;
  buttons look straight at the inside or the outside or from the corner, hide the glass, and go
  back to the elevation. The camera is kept while the program runs, so a script gets the same
  picture: `view.3d` sets it, `export.png` with `view: 3d` draws through it and `ui.inspect`
  reports it.
- Export 3D model… (`export.stl`, Job ▸ Print ▸ Item 3D model as STL…): the item as a binary STL
  in millimetres, with or without its glass, for a CAD program or a 3D printer.

## [0.10.0] - 2026-12-03

### Added

- Catalogue sheets from DXF (M1.be): a drawing of several profile sections, as suppliers publish
  their catalogues, imports as one profile per section with Import profiles from DXF…. Each
  section is named by the code in the label written beside it (`TEXT` or `MTEXT`, its
  formatting taken out) and described by the rest of the label, the role guessed from that; a
  section without a label is named after the file and its place on the sheet (rows from the top,
  each from the left). Dimension lines and arrows, which make no section, and a border round the
  sheet are left out. Sections whose outline is drawn in open pieces, as profile drawings often
  are, and pieces lying loose inside them are kept together. A drawing is split by default only
  when labels name at least two of its sections, so an aluminium-wood profile drawn with its
  wooden cover beside it stays one profile; the form's new switch, or `split` in a script,
  splits a sheet without labels too (`split: false` never splits). The incumbent's own drawings,
  one profile a file, are read as before.

## [0.9.0] - 2026-12-03

### Added

- Glazing accessories (M1.bd): what a supplier's glazing table makes each light take with its
  glass, FP PRO's glazing-table accessories (the `.PNF` table), now imports with each glazing
  bead rule: the glass gaskets, measured round the light's glass, and pieces such as the beads'
  corners, counted per light. The estimate and accessory list carry them: Domal's TOP65 casement
  now takes its outer glass gasket and its glazing gasket at the glass's perimeter, as FP PRO's
  saved style does. The Database shows a bead rule's items at the end of its row (`G1 1 2 2 +
  CN 4`: code, quantity and, for a length, the width and height factors). Optional rows, rows
  on size ranges and rows with a length offset are not imported yet. Import supplier archives
  again.

### Fixed

- The Database's record form showed nothing below a long list (an imported series' bead rules
  filled thousands of lines): a list field now scrolls in a box of at most eight rows.

## [0.8.0] - 2026-12-03

### Added

- Glazing bead families (M1.bb): a supplier's glazing table names several families of beads for
  a series (rounded or square, snap-in or clipped, a 3+1 with a different bottom bead), and the
  import now keeps them all. Glazing bead (`style.glazingBead`, also in the Selection panel)
  picks a light's family; Define profiles can set the bead of each side of a light; the Database
  shows each bead rule's family and bottom bead. Each side's glass is placed by its own bead.

### Fixed

- A glazing bead's seat for a glass is taken from the node files in the order FP PRO reads them
  (by folder name), not the archive's order: Domal's TOP65 windows now cut their glass as FP PRO
  does (3 mm off before). Against FP PRO's glass sizes in 169 saved styles, 112 now match (98
  before). Import supplier archives again.

## [0.7.2] - 2026-12-03

### Fixed

- Profiles imported from DXF drawings can be used straight away (M1.ba): the import added the
  series to the job's catalog, but a new door/window could not take it until the catalog was
  chosen again with Use in the active job. The status bar now says which series the profiles
  went into, how many were read and how many drawings were left out, and the form shows more of
  the folder's path.

## [0.7.1] - 2026-12-03

### Fixed

- A sash that holds its glass with no bead (slide-in glazing) places each glass where its own
  node files hold that glass, not at the most common place over all its glasses (M1.az): Twin's
  WX710 slide-in windows and CX450 F2A_VI now cut their glass as FP PRO does. Against FP PRO's
  glass sizes in 169 saved styles, 98 now match (92 before). Import supplier archives again.

## [0.7.0] - 2026-12-03

The glass is cut to where its bead seats that glass.

### Changed

- A light's glass sits where its glazing bead seats that glass, as FP PRO's node files draw each
  glass in each bead (M1.ay): an imported bead keeps its seat for every glass, and a profile
  holding glass where its beads start on it. The light's glass is matched by its code, else by
  its thickness. Against FP PRO's own glass sizes in 169 saved styles, 92 now match (76 before).
  Import supplier archives again to get the seats.

## [0.6.0] - 2026-12-03

DXF drawings from any CAD program: blocks, splines, ellipses and drawing units.

### Added

- Import profiles from DXF reads drawings made in other CAD programs (M1.ax): blocks drawn where
  they are inserted (scaled, turned, mirrored, repeated in columns and rows, blocks within
  blocks), splines and ellipses, and the drawing's units. A drawing in centimetres, metres or
  inches comes in in millimetres; one that says inches but was drawn in millimetres (a common
  template mix-up) is read as millimetres, with a note.

### Changed

- Supplier archives are read again the next time they are imported, as the drawings of a few of
  them insert blocks that are now drawn.

## [0.5.0] - 2026-12-03

Profiles from DXF drawings: point FrameCraft at a folder of section drawings, a USB stick's for
one, and it becomes a series you can draw and calculate windows with.

### Added

- Import profiles from DXF (Database ▸ Catalogs ▸ Import profiles from DXF…,
  `catalog.importDxf`): a folder of profile section drawings, its subfolders' included, or single
  `.dxf` files, read into a series named after the folder (M1.aw). The form's Folder… button picks
  the folder. Into the job's catalog, or a new catalog that takes the job's catalog's glass and
  colours; a job on the bundled demo gets a new catalog named after the series. Each drawing is a
  profile named after its file: FP Pro's drawings give its role (from the description), its face
  and a frame's wing (from the calculation lines), its weight and bar length, and other drawings
  their extent. FP Pro's additional drawings (an `.ADD` file beside the drawing) are left out,
  profiles already in the series kept unless `replace` is given, and the series' empty defaults
  filled, so a window calculates straight away. One catalog undo takes it back.

## [0.4.0] - 2026-11-27

The offer to the customer: the job's positions and totals as a PDF in your colours, with your
logo and texts.

### Added

- The offer to the customer (Estimate ▸ Print ▸ Offer to customer, `print.offer`): the job's
  positions and totals as a PDF for the customer, after FP Pro's offer program (M1.av). Pick one
  of its six colour themes or any colour, add the company's logo, and choose the parts: a cover
  with a title and a photo, a covering letter, a page about the company with a picture, a text
  after the totals, the general terms of sale and a back cover. Customer offer setup
  (`offer.setup`) keeps them with your settings; the company's name and address default to the CE
  marking setup's.

## [0.3.3] - 2026-11-27

A light takes the glazing bead for the rebate of the profile holding its glass.

### Fixed

- Supplier catalogs give a light the glazing bead for the rebate of the profile holding its
  glass, as FP Pro does. The import kept the glazing table's rows for the sash's rebate only, so
  a fixed light in a frame with another rebate took the sash's bead, or none (M1.au). Each
  profile now keeps its glazing rebate, shown in the Database, and the bead rules come for every
  rebate. Checked against the beads FP Pro saved in 169 styles, 72 now take FP Pro's bead where
  47 did, and none that took it before has lost it. Import the archives again to get them.

## [0.3.2] - 2026-11-27

Supplier catalogs cut the glass of sashes with no glazing bead, such as slide-in glass sashes,
as FP Pro does. Import the archives again after updating.

### Fixed

- Supplier catalogs cut the glass of a sash with no glazing bead to FP Pro's size. A sash that
  holds its glass itself, such as a slide-in glass sash, took no glass bite, so its glass ran to
  the line its face ends at: Twin's CX600 casement with slide-in glass at 1000 × 1500 mm cut its
  glass 870 × 1370 mm instead of FP Pro's 850 × 1350 (M1.at). The archive's nodes of the sash and
  its glass now give where the glass stops, or how far it runs into the sash. Checked against FP
  Pro's saved glass sizes in 169 styles, with each piece defined as the style draws it, 76 now
  match where 58 did, and none is further off. Import the archives again to get them.

## [0.3.1] - 2026-11-27

Supplier catalogs measure windows with a Z frame where FP Pro does, so their frames and glass
cut closer. Import the archives again after updating.

### Fixed

- Supplier catalogs measure a window where its frame's wing starts, as FP Pro does. A Z frame
  laps the wall round the opening with a wing outside the window's size. The archives' drawings
  mark where the wing starts with their end line, and FP Pro measures the window's width and
  height there. The frame was cut to the window's size and took its whole face from the light,
  so the glass came out the wing's width too small on each side: Ponzio's PNT75TTH casement at
  1000 × 1500 mm cut its glass 797 × 1297 mm instead of FP Pro's 841 × 1341 (M1.as). The frame is
  now cut that much longer at each end and drawn outside the window's size. Checked against FP
  Pro's saved glass sizes in 169 styles, with each piece defined as the style draws it, 58 now
  match where 11 did, and with the series' defaults 44 where 37 did. Import the archives again
  to get the wings.

## [0.3.0] - 2026-11-27

Supplier catalogs cut closer to FP Pro: faces, overlaps, glass bites, mullion reach and
corner joints now come from the archives' calculation lines and node files. Import the archives
again after updating. New: two-sash windows with no mullion, and Define profiles.

### Added

- Define profiles: pick the profile each piece takes from its series, one side or every side of
  the frame or of a sash, or the mullions and transoms of a split, as the incumbent's Define
  profiles does (M1.ar). Open it from the canvas menu or from a light or split in Properties,
  which list the profiles chosen; `style.defineProfiles` from the CLI. Each member is cut from
  its own profile, so a bottom rail, a threshold or a heavier mullion can differ from the rest.
  Styles drawn with a non-default sash now cut as the incumbent cuts them (checked on the
  ECO68 series); some other profiles' numbers are still wrong, so not every style improves.
- Two-sash windows and doors whose leaves meet with no mullion between them, as the incumbent's
  `ZT` and `STULP` styles do: the secondary leaf's rebated stile closes over the main leaf, or a
  cover fixed on the secondary leaf closes the gap. Pick it in Properties (Meeting, and which
  leaf is the main one) or with Leaves meeting… on the canvas; `style.setMeeting` from the CLI
  (M1.aq). The glass of both leaves is set symmetrically about the axis, the cover is cut to the
  leaves' height less its trim, and only the main leaf is drawn with a handle. Supplier
  catalogs read each series' meeting stiles and covers from the archives' node files: import
  them again to get them. Checked against FP Pro's saved glass sizes, Gastaldello's ECO68 at
  1400 × 1500 mm cuts 567.5 × 1348 mm with a cover and 579 × 1348 rebated, as FP Pro does; 31
  of 66 two-sash windows over 20 archives are right where the leaves meet. Two leaves still take
  each leaf's one-sash kit and hardware, and the cover's trim is not checked against a saved
  cut.

### Fixed

- Supplier catalogs cut their sashes, mullions, beads and glass to the right size. A profile's
  face, the width it takes from the light, is read from its drawing's calculation lines instead
  of the drawing's whole width, and a sash's overlap on its frame from the archive's node files
  instead of 0 (M1.ak). Import the archives again to get them. A flush door leaf's negative
  overlap is accepted.
- Supplier catalogs size the glass and the mullions right. The glass stops short of each frame,
  sash and mullion by what the archive's node files give, instead of running to the line the
  face ends at, and a mullion or transom is cut to reach into the frame by the nodes' amount
  instead of stopping at it (M1.al). Import the archives again to get them. A profile's glass
  bite can now be negative; a light too small for its glass is an error.
- Supplier catalogs cut the corners of frames, sashes and glazing beads the way the series'
  styles draw them. A profile the styles show cut square is cut square, with the horizontals or
  the verticals running through, instead of every corner being mitred (M1.am). Import the
  archives again to get them.
- A series without a default sash, mullion or transom, such as fixed glazing, calculates its
  windows. Only a window that opens or is split needs them, and one that does is an error naming
  what the series lacks (M1.an).
- Supplier catalogs read a profile's face and section from the right side of its drawing. About
  one drawing in fourteen is drawn with the profile's outer edge at its top or right, as the
  drawing's local frame (`FP_LCS_ORIG`, `FP_LCS_INTERN`, `FP_LCS_HOT`) says, and its face was
  measured from the wrong edge: Aluk's PL80 frame took 36 mm from the light instead of 78, so a
  1200 × 1400 mm fixed window's verticals were cut 1328 mm instead of 1244 (M1.ao). Import the
  archives again to get them.
- Supplier catalogs give outward-opening sashes their overlap on the frame. The archives' node
  files draw them with the frame moved through the depth, and those nodes were skipped, so the
  sash overlapped by 0 and its glass came out too big: Gastaldello's ECO68 outward casement at
  1200 × 1500 mm cut its glass 1022 × 1322 mm instead of FP Pro's 1010 × 1310 (M1.ap). Import
  the archives again to get them.

## [0.2.0] - 2026-11-27

The first published release: one Windows executable, `framecraft-windows-x64.exe`, with nothing
to install. Application ▸ Check for updates… installs later releases.

### Added

- Check for updates… downloads the latest release's executable, checks it against its `.sha256`,
  and swaps it in on restart (M1.aa).
- Supplier kits from `.fpz` archives:
  - rows only on some sizes, or counted by distance (M1.v);
  - choice groups, where an item picks the alternatives (M1.w);
  - optional fittings per position (M1.x);
  - kit groups, where an item swaps in another kit of its window's group (M1.ab);
  - optional kits that take one or none, or any (M1.ac).
- Kits are matched to their series by name and description (M1.y), and by the archive's kit–series
  links (M1.z). They are also matched where an older archive cut the series' code to eight
  characters (M1.ad).
- The hardware makers' selection tables (Roto, GU) become hardware sets, with a kit for each hand
  (M1.ae).
- Kit profiles cut to length, such as drive rods and tracks, go on the cutting list and the bar
  plan. A piece can be measured on:
  - the window's size (M1.af);
  - the handle's height (M1.ag);
  - the outer box (M1.ah);
  - the sash's outer size (M1.ai).

### Fixed

- A kit of a sash's transmission rods is no longer taken as the window's own kit (M1.ai).

## [0.1.0]

Not published. The workspace, the job model, the catalog with the Demo 70 series, and the bill of
materials, costs and bar optimisation. Also `.framecraft` job files, `.fpz` profile archive
import, elevation drawings and PDF printouts. The rest:

- the engine's commands with undo;
- the desktop app with its ribbon, control channel and CLI;
- Italian;
- the Database window with the catalog tables and price lists;
- prices, accessories, glass and colours, the series' defaults, glazing beads and kits, read from
  `.fpz` tables;
- one-leaf doors.

These came as milestones M1.0 to M1.u.
