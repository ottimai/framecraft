# framecraft-cli

FrameCraft without a window. It reads and writes the same `.framecraft` job files as the desktop
app, and everything it does goes through the same engine commands.

```text
framecraft-cli info     JOB.framecraft [--json]
framecraft-cli export   JOB.framecraft --pdf OUT.pdf [--printout ID]… [--lang en|it]
framecraft-cli export   JOB.framecraft --png OUT.png [--position ID] [--width PX] [--height PX] [--scale N] [--no-dimensions]
framecraft-cli run      SCRIPT.json|SCRIPT.jsonl [--in JOB.framecraft] [--out JOB.framecraft]
framecraft-cli commands [--json] [--filter TEXT]
framecraft-cli catalog import FILE.fpz… [--library DIR]
framecraft-cli catalog list [--library DIR] [--json]
```

Every subcommand that touches files also takes `--automation-read-root DIR` and
`--automation-write-root DIR` (see [Confinement](#confinement)).

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Done |
| 1 | The operation failed: a file that can't be opened, a command that refused, a write outside the roots. The reason goes to stderr |
| 2 | Bad arguments: an unknown or repeated flag, a value that doesn't parse, a missing required flag. Nothing was done |

`--help` works on every subcommand, and `--version` prints the version.

## info

The job's code, customer, status and catalog, then its items with their ids, codes, series,
sizes (`1200 × 1400 mm`) and quantities. Text from the job is escaped, so control characters
in a name can't mess up the terminal. `--json` prints the result of `job.info` and the item list
as JSON instead.

## export

`--pdf OUT.pdf` writes the job's printouts to one A4 PDF. `--printout` picks which, in that
order. It is repeatable or comma-separated:

| ID | Printout |
|---|---|
| `style-sheets` | Each item's drawing with its dimensions, sizes and openings |
| `materials` | Profiles, glass and accessories with quantities, weights and costs |
| `cutting-list` | Every piece: profile, length, angles, quantity |
| `bar-plan` | The stock bars with the pieces nested on each, offcuts and waste |
| `estimate` | The cost cascade up to the selling price |

With no `--printout`, all five are written. The printouts are worked out from the job and
the catalog it carries, so the job doesn't need to have been calculated first.

`--lang it` prints in Italian: the labels, and numbers, money and dates written the Italian way
(`1.234,56 €`, `15/11/2026`). The default is English. Catalog text prints as the supplier wrote it.
What the CLI writes to the terminal stays English.

`--png OUT.png` draws one item's elevation: `--position ID` picks the item (the first by default),
`--width` and `--height` the picture size in pixels (from 16, default 800), and `--scale` a scale
from 0.1 to 8 (`2` or `2x`). `--no-dimensions` leaves the dimension lines out. `--pdf` and `--png`
can be given together.

```sh
framecraft-cli export job.framecraft --pdf job.pdf --printout cutting-list,bar-plan
framecraft-cli export job.framecraft --pdf preventivo.pdf --printout estimate --lang it
framecraft-cli export job.framecraft --png w.png --scale 2x
```

## run

Runs a script of commands in a headless session, as one all-or-nothing undo step: if a step
fails, the whole script is taken back and the job is left as it was. The script is one of:

- a JSON array of steps
- `{"commands": [steps]}`
- one step on its own
- JSON lines, one step per line (blank lines and `//` comments are skipped)

A step is `{"command": ID, "params": {…}, "as": NAME}`, where `params` and `as` are optional. In
a step's params, `{"$step": N}` stands for the `id` that step N returned (counting from 0), and
`{"$ref": NAME}` for the `id` that the step named NAME returned. Either takes a `field` to pick
another value: a key of that result or a slash path into it (`ids/0`). This works the same way as
the engine's `command.batch`. Each step prints one JSON result line, and
the lines are printed only once the whole script has run, so none reports work that was rolled
back. Scripts are capped at 64 MiB. A device or a pipe is refused.

`--in JOB.framecraft` opens a job first; otherwise the script starts from a new job. `--out
JOB.framecraft` saves the result.

```jsonl
// a two-light window
{"command": "job.setCustomer", "params": {"name": "Synthetic Customer", "city": "Testville"}}
{"command": "position.add", "params": {"width": 1200, "height": 1400}, "as": "window"}
{"command": "style.split", "params": {"direction": "vertical"}}
{"command": "style.setOpening", "params": {"cell": "1", "opening": "casement_left"}}
{"command": "calc.calculate"}
```

```sh
framecraft-cli run window.jsonl --out window.framecraft
```

### Editing a catalog

The Database window's edits are commands too, so a script can change a catalog. The bundled demo
is read-only: duplicate it first. Catalog edits have their own undo (`catalog.undo`), separate
from the job's, and a script that fails is rolled back as a whole.

```jsonl
{"command": "catalog.duplicate", "params": {"new_id": "shop", "name": "Shop price list"}}
{"command": "catalog.setRecord", "params": {"catalog": "shop", "table": "glass", "code": "G24", "fields": {"price_m2": 52.8}}}
{"command": "catalog.addRecord", "params": {"catalog": "shop", "table": "labour", "record": {"code": "L-GLZ", "description": "Glazing", "phase": "assembly", "rate_h": 34}}}
{"command": "catalog.use", "params": {"id": "shop"}}
{"command": "position.add", "params": {"width": 1200, "height": 1400}}
{"command": "catalog.createPriceList", "params": {"code": "PL-STD", "widths": "600-1800/200", "heights": "800-2200/200"}}
{"command": "catalog.createPriceList", "params": {"code": "PL-CUST", "widths": [1000, 1200], "heights": [1400], "customer": "A customer", "discount_pct": 8}}
```

A price list prices the selected position at every width and height given, as an estimate of
that one window would, and keeps the grid in the catalog (`price_lists`); the same code prices
it again.

## catalog

`catalog import` reads supplier archives (`.fpz`) or catalog TOML into the catalog library the
desktop app lists after the bundled demo (see [architecture](architecture.md#files-and-data)). The
library is `--library DIR`, else `FRAMECRAFT_LIBRARY`, else the user's data folder. Each file
becomes catalog `id` = its file name in lower case with runs of other characters turned into `-`
(`SUPPLIER_2024.fpz` → `supplier-2024`). Each file runs in a session of its own and prints one JSON line:
the `catalog.import` result with `file` and `ok`, or `{"file", "id", "ok": false, "error"}`. The result counts the archive's
`accessories`, `glass`, `colours`, `priced_profiles`, `series_with_defaults`, `series_with_beads`, `kits`, `series_with_kits`, `series_with_linked_kits` (of those, the series that take a kit by the archive's kit–series links), `kit_rules_with_alternatives` and `kit_alternatives` (the series' kit rules the archive's kit groups give other kits for the same window, and those kits), `series_with_optional_kits`, `optional_kit_groups` and `optional_kits` (the series offered add-on kits by the groups that take one or none, or any, their groups and kits), `kit_profile_items`, `kit_offset_items`, `kit_handle_items` and `kit_profiles_copied` (the kit items that are a profile cut to length, the gaskets cut to the window's size and an offset, the kit items measured on the handle's height, and the kits' profiles copied into the series that take them from the series that has them), `treatments` (colour groups priced per kg), `priced_finishes`, `finish_prices` (profiles' own prices in a finish kept, each pricing that finish on its profile in place of the rate per kg), `hardware_sets`, `hardware_kits` and `hardware_rows_left_out` (the hardware makers' selection tables made into hardware sets, the kits they make, one for each hand, and the table rows read but left out), and `calc_line_drawings`, `turned_drawings`, `drawings_from_far_side`, `faces_from_calc_lines`, `wings_from_calc_lines`, `node_files`, `frame_sash_nodes`, `overlaps_from_nodes` and `overlaps_on_default_frame` (the section drawings with calculation lines, of those the ones drawn turned a quarter and the ones measured from the extent's far side because their local frame puts the profile's outer edge there, the profiles that take their face from them, the frames and thresholds whose end line, where the window is measured, is off their outer edge (a Z frame's wing), the node files read and the frame–sash nodes in them, and the sashes and bottom rails given their overlap by the nodes and of those the ones on the series' default frame or threshold), `glass_nodes` and `glass_bites_from_nodes` (the nodes of a profile and its glazing bead, of a bead and its glass or panel, or of a profile and the glass it holds with no bead, and the profiles given a glass bite by them: how far the glass runs past the line the face ends at, negative where it stops short of it), `glass_seats_from_nodes` (the beads given where they seat each glass by their nodes, their copies in other series included), and `frame_divider_nodes`, `engagements_from_nodes` and `engagements_on_default_frame` (the nodes of a frame or threshold and a mullion or transom, the mullions and transoms given how far they reach into the frame by them, and of those the ones on the series' default frame or threshold), and `styles_read`, `styles_matched`, `styles_unread`, `mitred_from_styles`, `long_from_styles` and `short_from_styles` (the styles read up to their section drawings, those whose preview matched their pieces and those left unread past the budget for them, and the frame, sash and bead profiles they show mitred at their corners, cut square with the horizontals running through, or with the verticals). A
file imported before under that id, unchanged since and by the same importer version prints `"unchanged": true` and is not
parsed again. A last line sums up `{library, files, failed, catalogs}`. The exit code is 1 when
any file failed; the others are imported anyway.

```sh
framecraft-cli catalog import suppliers/*.fpz --library ~/catalogs
framecraft-cli catalog list --library ~/catalogs
```

`catalog list` prints the library's catalogs (id, name, series and profile counts), or the index
entries as JSON with `--json`.

## commands

Lists every command with its label, default shortcut, parameters and an `*` for the undoable ones.
`--filter TEXT` keeps the commands whose id, label or parameters contain TEXT, ignoring case.
`--json` prints the list as JSON, the same list as the control channel's `engine.commands`.

## Confinement

Without the root flags, the CLI reads and writes as the user who started it. With either flag,
every file the subcommand touches is checked:

- reads are allowed only inside a read root or a write root
- writes are allowed only inside a write root, so a read root alone denies writing
- network shares and device paths are refused

Each root must exist, and both flags repeat.

```sh
framecraft-cli export in/job.framecraft --pdf out/job.pdf --automation-read-root in --automation-write-root out
```
