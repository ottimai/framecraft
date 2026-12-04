# Architecture

FrameCraft is a Cargo workspace of small crates in layers. A crate depends only on crates in
lower layers. `cargo xtask layers` enforces this and fails on any edge that breaks it. It also
fails when a crate below the UI depends on egui, eframe, rfd, winit or craft-ui, and when any crate
depends on a networking crate. That keeps the core usable headless, from the CLI, in tests and in
wasm, and lets the egui frontend be replaced without touching the engine.

| Layer | Crate | What it does |
|---|---|---|
| L0 | `geom` | Millimetre units and the size caps in `limits`, elevation rectangles, member outlines with mitred or butt ends |
| L0 | `i18n` | The interface languages (English, Italian): `tr`/`trf` lookups baked from `locales/*.toml` at build time, the current language (per process, or per thread with `scoped`), and number, money and date formats that follow it |
| L1 | `doc` | The job model: a job with its customer, site and settings, and items (positions) with sizes, quantities and a style. A style is a rectangular frame whose split tree of mullions and transoms ends in openings with their infill; a vertical split's divider may be a meeting of two leaves instead of a mullion (`Split::meeting`, `style.setMeeting`). Each piece may name its own profile (`Style::frame` and `Light::sash` per side, `Split::profiles` per divider, addressed by `PieceRef`; `style.defineProfiles`), empty for the series' default |
| L1 | `catalog` | Profile catalogs: series with their profiles (role, face, depth, bar length, price, weight, section), glass, colours, accessories, the kit rules that put hardware on an opening and the meeting rules of two leaves with no mullion |
| L2 | `optimize` | One-dimensional cutting stock: pieces nested into stock bars with kerf, head and end trim and a minimum offcut. It depends on nothing internal |
| L2 | `calc` | The calculation: members and their cut lengths and angles, glass sizes, accessories by kit rule, weights, Uw and the cost cascade for a job. It uses `optimize` (same layer, allowed explicitly) for the bar plan |
| L3 | `render` | Elevation drawings as a vector scene (profiles at their real faces, glass, opening symbols, dimension lines) with a built-in stroke font, rasterised on tiny-skia. Every pixel and printed line comes from here |
| L3 | `format` | `.framecraft` job files (a zip of `job.json` and a catalog snapshot, written atomically), catalog TOML, and the `.fpz` profile archive import with its small DXF reader |
| L4 | `pdf` | A4 printouts written with krilla: style sheets, materials, cutting list, bar plan and estimate |
| L5 | `engine` | Sessions of open jobs and catalogs, the undo journal, the command registry and the menu mirror of the incumbent (the parity metric), the automation file-access roots |
| L5 | `update` | Self-update: the latest release of an update source (a GitHub repository, by default FrameCraft's own), semantic-version comparison, the download through the system's `curl` (no networking crate is linked), its SHA-256 and size checks, and the swap that puts it in the place of the running executable ([updates](updates.md)) |
| L5 | `assistant` | The AI assistant's client: the conversation, the chat completions request with its tools and the reply read back, in the shape OpenAI's API gives them (OpenRouter by default), sent through the system's `curl` on a worker thread ([assistant](assistant.md)). It knows nothing of the commands |
| L6 | `ui-egui` | The egui frontend: ribbon, job tree, the style designer canvas, properties, the tables below, forms, the update window, the assistant panel (which offers the model every command and runs its calls), theme tokens, icons drawn in code, and the control channel's UI side |
| apps | `framecraft` | The desktop shell: arguments, the saved settings (language, theme, update source, the assistant's endpoint, model and key), the window, the updater behind Check for updates, the assistant's curl transport, and the localhost control server |
| apps | `framecraft-cli` | The command line: `info`, `export`, `run`, `commands` |
| tools | `xtask` | `ci`, `layers`, `assets`, `docs`, `locales`, `parity`, `wasm`, `version` |

## Everything is a command

User-visible behaviour is a command in `crates/engine/src/cmd/*`, declared with `spec!(id, label,
params doc, undoable, run)`. The ribbon, menus, keyboard shortcuts, forms, the CLI's `run`, the
control channel's `engine.execute` and the tests all dispatch the same ids through
`Session::execute`. A command:

- checks its parameters and refuses any it doesn't know (`refuse_unknown_params`)
- checks every number it reads for finiteness and against `framecraft_geom::limits`
- changes the session or returns an error. It never panics: `framecraft_engine::guard` catches a
  panic, turns it into `EngineError::Internal` and rolls the job back, as a safety net
- records an undo snapshot when it is undoable (the journal is capped)
- can only *request* UI (`Session::request_ui`). The desktop app shows these requests. The control
  channel and the CLI drop them, so automation never opens a dialog

`edit.repeat` runs the last command again, and `command.batch` runs several as one undo step.

The engine's tests sweep junk parameters (wrong types, huge, negative and non-finite numbers,
unknown keys) over every registered command. A new command or parser is covered by extending
that sweep.

## The menu mirror and parity

`crates/engine/src/catalog.rs` lists the incumbent's application menu, ribbon tabs and panels, job
control panel and Database program, as the published manuals show them. Each item gets a stable
FrameCraft command id. A registered command under that id makes the item live. `cargo xtask
parity` counts the live items and writes [`parity-checklist.md`](parity-checklist.md). FrameCraft's
own items (Save job as, Undo, Split, and others) are listed in `OWN` and left out of the count.
Where FrameCraft names a feature differently, the item's `shown()` name is what the UI displays.
The renames are logged in [`feature-names.md`](feature-names.md).

## The UI

The UI is thin. Panels read engine state each frame and act only through `app.run(id, params)`.
Colours come from `theme::Tokens` (light and dark). Text goes through `tr()`, with English as the
key and the translations baked from `crates/i18n/locales/*.toml` at build time. Icons are drawn in
code in `icons.rs`. The layout follows the incumbent's arrangement: ribbon on top, job tree on
the left, the drawing in the middle, properties on the right, tables below and a status bar. A
frame that panics is caught and becomes an error in the status bar.

## Languages

The interface is in English or Italian. The desktop app starts in the language `--lang` names,
else `FRAMECRAFT_LANG`, else the one last chosen in View → Language (saved in `settings.toml` in
the user's config folder with the theme), else the operating system's, else English. Switching is
live (`app.setLanguage`). Menus, forms, tables, the status bar, errors shown in the window and the
printouts follow it, and so do numbers (`1.234,56`), money (`213,93 €`) and dates (`15/11/2026`).
Number fields accept a comma or a point as the decimal separator. What stays English: the job and
catalog files, JSON, the CLI's output and the control channel's messages, so scripts read the same
whatever the language. Catalog text (descriptions, colour names) shows as the supplier wrote it.
The Italian labels are written fresh, not taken from the incumbent's translations.
`cargo xtask locales` fails when a literal `tr("…")` key has no Italian entry, and a ui-egui test
does the same for every label the window builds from the engine's tables.

## Files and data

- A job is one `.framecraft` file holding `job.json` (`{"format": "framecraft", "version": 1,
  "job": …}`) and the catalog snapshot it was priced with, so it opens and calculates where that
  catalog is not installed. Reading is strict about the job and lenient about the snapshot.
- Catalogs are FrameCraft TOML. The bundled Demo 70 series (`data/catalogs/demo70.toml`) is
  invented.
- `.fpz` archives are supplier profile catalogs: zips of DXF section drawings with data in their
  attribute tags, plus semicolon-separated tables in `Accessori/<maker>/` (profile prices,
  accessories, glass, colours, colour groups, profile uses, rebates, glazing beads and kits). From the use and glazing
  tables `format::fpz_setup` picks each series' roles, defaults (door leaf, bottom rail and
  threshold included) and bead rules (each glazing rebate's, the sash's first, each rule with its
  rebate, and each profile's rebate, so `calc` gives a light the bead for its holder's rebate);
  `format::fpz_kits`
  keeps the kits' piece rows, gaskets by the metre and profiles cut to length (measured on the
  window by a code or a formula of its width, height (also named `LBOX`, `HBOX`, the outer box),
  the sash's outer size (`H+AE+AE`, `O1+AE+AE`: the opening or the first sash's width with the
  profiles' overlap on both sides) and handle height, plus the row's length
  offset; a piece on the handle's height takes the item's or the kit's own, else it is left out
  with a warning; a kit's
  profile missing from the series is copied from its range's common series), with their size
  conditions, counts by distance and choice
  groups (`.kgo`), and attaches kits to series by name (the series' code, or the longer name an
  older archive cut a code of eight characters from) or by the archive's kit–series links
  (`.KPS`), checked against the kit's description (one-sash windows and one-leaf doors), each
  rule with the other kits of its kit group (`.KNF`) for the same window as alternatives, and the
  groups that take one or none, or any, as the series' optional kits; `format::fpz_hardware`
  makes the hardware makers' selection tables (`.roto`, `.gu`) into hardware sets
  (`catalog::HardwareSet`), one per one-sash window type with a kit for each hand, whose rows are
  sized on the sash's height and width and the handle height (`KitDim::SASH_HEIGHT`, `HANDLE`)
  and whose options are choice groups keyed by the option's name; an item takes a set by hand
  (`Position::hardware`, `handle`) and `calc::bom` gives each sash it fits its hand's kit;
  a kit's profiles cut to length go on the cutting list as square-cut pieces (`Role::Other`)
  and on the bar plan, weighed and priced from the series' profile;
  `format::fpz_colours` prices
  each finish and colour group per kg over the mill finish from the profiles priced both ways;
  `format::fpz_calc_lines` sets each profile's face from its drawing's calculation lines
  (`VC_START`/`VC_END`, `HC_*` on a drawing turned a quarter: a frame, sash, threshold or bottom
  rail up to where its light or glass starts, a mullion or transom between its two lines),
  measured from the side the drawing's local frame (`FP_LCS_*`) puts the outer edge on, each
  frame's and threshold's wing from its end line (where the window is measured: a Z frame's wing
  lies outside the window's size, and `calc` cuts the frame round the size grown by the wings), and
  each sash's and bottom rail's overlap from the node files (`Nod/*.nod`, binary records placing
  a sash on its frame), the most common on the series' default frame, negative for a flush leaf,
  from the nodes drawn with the frame moved through the depth (an outward-opening sash) only for
  a sash without a usable node as drawn,
  each profile's glass bite from the nodes of its beads and their glass, or of the profile and
  the glass it holds where no bead holds it (a slide-in sash): where the glass's edge is from the
  line the face ends at, negative where it stops short of it, each bead's seat for each glass its
  nodes name and each holder's place for each of its beads (`catalog::Profile::glass_seats`,
  `bead_places`: `calc` places a light's glass by its bead's seat for that glass, by code or
  thickness, the glass bite serving without them), each mullion's and transom's engagement from
  the frame–mullion nodes, and each sash's meeting rules (`catalog::MeetingRule`: how two leaves
  of it meet with no mullion, rebated or with a cover, and the gap between their meeting edges)
  from the sash–sash nodes, one sash drawn mirrored (byte 147 or 173) and their places along
  the axis at 159 and 185; `format::fpz_styles` sets each frame's, sash's and bead's joint from
  its series' styles (the bars of each style's preview, before its section drawings: mitred, or
  cut square with the horizontals or the verticals running through), and each meeting cover's
  trim from the length formula of the styles' covers (`Type="8150"`, `CFormula`; a door's is
  half a window's, at the top only). FrameCraft reads the drawings, those values and those tables,
  counts the rest, and never runs anything an archive contains. The library digest of an
  imported file includes the importer's version (`format::IMPORT_VERSION`), so a better importer
  reads it again.
- The **catalog library** (`engine::library`) keeps the catalogs a user imported or duplicated
  between sessions: `index.json` (id, name, maker, series and profile counts, source file and a
  digest of it) plus one `<id>.toml` per catalog, in `%APPDATA%\FrameCraft\catalogs`,
  `~/Library/Application Support/FrameCraft/catalogs` or `$XDG_DATA_HOME/framecraft/catalogs`
  (`FRAMECRAFT_LIBRARY` overrides). Only the index is read at start. A catalog is parsed the
  first time a command names it (`Session::catalog`), so the 64 loaded catalogs are a working set
  and the library can list up to 2,000. Loading is not an edit: the catalog joins the undo
  snapshots as if it had always been loaded. After each command that succeeds, the library's
  catalogs that changed (an edit, or an edit undone) are written back. Importing the same file
  under the same id again is skipped by digest. Files are never deleted automatically: undoing a
  duplicate unloads it, and its file stays in the library. Library ids are file names: letters,
  digits, `-`, `_` and `.`. Options (`app.options`) picks the catalog new jobs start on; the
  desktop app saves it in `settings.toml`, and the first job of a session starts on it too (on
  the demo catalog when it is no longer in the library).
- Every file read is capped (512 MiB per file, 256 MiB per zip member). DXF entities, segments
  and coordinates are capped too.

## Automation and confinement

The CLI and the desktop app take `--automation-read-root DIR` and `--automation-write-root DIR`
(repeatable). With neither, they act as the user who started them. With either, every file a
command touches must be inside a read root (or a write root, for reading) and every write inside
a write root. Network shares and device paths are refused. The engine's own `clippy.toml` bans
`std::fs`, so engine file access goes through `automation::file_access`.

The control channel is a localhost JSON-lines server. It is described in
[`control-protocol.md`](control-protocol.md).
