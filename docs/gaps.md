# Where FrameCraft falls short of FP PRO

> **Last reviewed:** 2026-11-15 · **Last updated:** 2026-12-05 · **Change:** minor (M1.bl: roles from a drawing folder's use table; gap 18) · **Target:** FP PRO 9.7.1

Every known shortfall against the incumbent, one entry each, ranked by how much it stops a
fabricator from doing real work in FrameCraft. Agents: pick work from the top unless the owner
says otherwise. The numbers behind the ranking are in [`target-app-parity.md`](target-app-parity.md).
Hours are one agent working sequentially, tests included, calibrated as described there.
Everything is estimated unless marked measured.

## Ranked

Alpha blockers are marked. The alpha gate is in [`target-app-parity.md`](target-app-parity.md#alpha-gate).

| # | Gap | Kind | Hours | Doc |
|---|---|---|---|---|
| 1 | Supplier catalogs: `.fpz` import reads profile drawings, prices, accessories, glass, colours, profile roles, the series' defaults, glazing beads with what their glazing takes (glass gaskets round the glass, corner pieces), kits with their gaskets, the profiles they cut to length, sized rows and choice groups (an item picks a group's alternatives in Properties), kit groups (an item swaps in another kit of its window's group), optional kits (an item ticks a series' add-ons), colour prices, each series' door leaf, bottom rail, threshold and door kit, the hardware makers' selection tables as hardware sets (an item takes one by hand), each profile's face from its drawing's calculation lines, each sash's overlap, each profile's glass bite, each bead's seat for each glass and each mullion's and transom's reach into the frame from the node files, each frame's, sash's and bead's corner joint from the styles' preview drawings, and how two leaves meet with no mullion from the sash–sash nodes; not the meetings still off (Domal's rebated stiles, hidden sashes), the glazing accessories that are optional, on size ranges or with a length offset, the selection tables' two-sash types, the kit rows left out or the store-in-job wizard's pages (**alpha blocker**) | Supplier data | 1–3 | [architecture](architecture.md#files-and-data) |
| 2 | Compared side by side for the main window only, though the incumbent now runs in the dev VM and every screen can be; numbers checked against FP PRO's glass sizes in 169 saved supplier styles, against its demo job's estimate lines (profiles, glass, accessories) and the price cascade against its worked estimates, but no cutting list and no estimate of a supplier series compared with the incumbent's number for number (**alpha blocker**) | Fidelity | 4–8 | [target-app-parity](target-app-parity.md#what-was-measured-and-how) |
| 3 | Rectangles only: no arches, slopes, polygons or template shapes | Feature | 25–45 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 4 | No sliding, folding or pivot styles, no side panels and no double-action doors (hinged doors of one or two leaves with a threshold and bottom rail exist) | Feature | 20–42 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 5 | Members are one profile each: no multi-joints, couplings, compound profiles or georgian bars, and no corner rule of a light's own for its beads | Feature | 20–35 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 6 | No style library or job tools: save a style for reuse, templates, the style wizard, store in job, copy between jobs, labels, history | Feature | 10–20 | [feature-names](feature-names.md) |
| 7 | Estimate depth: revisions, alternatives, pricing a job from a price list; the offer's per-job texts and its alternative layouts; overheads and profit per kind of cost, price variations per kind, expenses listed apart from the total | Feature | 11–21 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 8 | Printouts: 6 of about 20; no preview or printer setup, the company header only on the customer offer, and page numbers restart in each printout | Feature | 13–22 | [cli](cli.md#export) |
| 9 | Calculation depth: fitting parameters, per-area quantities | Feature | 15–30 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 10 | Thermal: Uw only, no thermal printouts | Feature | 4–7 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 11 | CE marking: declarations of performance and labels; factory production control | Feature | 12–24 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 12 | Production: machining, CNC output, lots, carts, the schedule, an offcut store kept between jobs | Feature | 40–80 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 13 | Platforms and stability: Linux and macOS never run, one short run on Windows 11 | Stability/platforms | 6–12 | [target-app-parity](target-app-parity.md#verified-behaviour) |
| 14 | Two languages, English and Italian: no French, German or Spanish yet | Localization | 4–8 | [architecture](architecture.md#languages) |
| 15 | Millimetres only: no inches or feet and inches | Localization | 4–8 | [architecture](architecture.md#files-and-data) |
| 16 | No facade module | Feature | 60–120 | [target-app-parity](target-app-parity.md#by-feature-area) |
| 17 | Interaction fidelity: the canvas selects and offers a right-click menu but nothing is dragged; the Design ribbon overflows a 1440-wide window; the drawing, properties and status bar differ from the manuals' screenshots | UI/UX | 28–55 | [target-app-parity](target-app-parity.md#by-dimension-ready-for-real-work) |
| 18 | Profiles from DXF drawings (`catalog.importDxf`) read the incumbent's drawings and other CAD programs' (lines, arcs, circles, polylines, splines, ellipses, blocks, in the units the header gives), and a catalogue sheet of several sections as one profile each, named by their labels; not `.dwg` files | Supplier data | 0.5–1 | [target-app-parity](target-app-parity.md#by-dimension-ready-for-real-work) |
| 19 | The 3D view draws an item's profiles from their section drawings, its beads, glass and a handle, and exports STL; not gaskets, hinges or other hardware, the incumbent's STEP export, a job or a facade in one scene, or a side-by-side with the incumbent's preview | Feature | 2–5 | [target-app-parity](target-app-parity.md#by-feature-area) |

Total ~273–549 h. To alpha: gaps 1 and 2, ~5–11 h.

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
accessories by the piece and gaskets by the metre: a gasket measured on the window's height,
width, perimeter or three sides by the row's measure code (read off the archives) or by a formula
that adds its width and height. A row can hang on the window's size, the manual's range and
distance systems: up to eight conditions, each a size in a range, both ends included (the
window's width, height, perimeter, three sides, the first sash's width or a formula of the width
and height such as `L/2+45`), and a count of one per whole distance along such a size, kept
between the row's quantity and an optional most. A row of kind 10 is a profile cut to length
(a drive rod, a track, a sliding sash's interlock): its quantity is a number of pieces, each the
window's height, width or a formula of them (`(H-312)/2`, `L+43-238`) plus the row's length
offset (field 17, which also cuts each run of a gasket to the window's size and the offset). The
pieces go on the cutting list with square cuts and on the bar plan, and are weighed and priced
like the series' own profiles. The archives keep most of these profiles in a series common to a
range, the one the row names, so each is copied into the series whose kits cut it, with no role
of the window's; a row whose profile no series has is left out, and a kit profile the item's
series lacks is warned about at calculation. Rows on other conditions (a sash's weight, another
sash, a sliding window's tracks or profiles, other formula variables) are left out and counted.
A row can also be one of a choice group's alternatives (the 7.0 manual's optional kits
and fittings: a handle in one of two finishes, corner cleats or a welded corner). The groups are
listed in `.kgo` with how many to pick (exactly one, one or none, or any), and a window takes the
alternatives the archive picks by default; of a group of exactly one with none picked, the first
that fits the window's size. Each series gets a kit rule for its one-sash casement, tilt-turn and hopper window and its one-leaf
door, matched by the kits' names and checked against their descriptions (archives don't say which
kit a window takes): a sliding window's kit, one for a sash's sizing errors, a handle's and one
named after a longer series code are not taken, and one named like a casement's but described as a
door's is the door's. The older archives cut a series' code to eight characters (`AL_CONCE`,
`PNT75TTH`) while its kits keep the whole name (`AL-CONCEPT 1AR`, `PNT75TTHI 1AR`), so such a
series also takes the kits named by a longer name that starts with its code, when no other
series' code as long fits them; a kit named by the code itself comes first. The profile prices in other finishes (`.pro`) and per
colour group (`.CCP`, with the groups in `.cls`) give each finish a price per kg over the mill
finish, the median over the profiles priced both ways: a colour group becomes a surface treatment
its colours are made with, and a finish named like a colour prices it. Profiles without a weight
can't price a finish per kg, so some archives' finishes stay unpriced. A rate per kg only
approximates the archives' own price of each profile in each finish, so each profile also keeps
its listed prices (M1.bh, `catalog::Profile::finish_prices`), under the code of the colour or
surface treatment each prices, and the estimate takes them before the rate: 100,162 prices from
46 of the 90 archives at hand. Against them the rate was within 1% for 65% of the 63,673 on profiles with a
weight, 30% off at the 90th percentile and 88% at the 99th; the other 36,489 are on profiles
without a weight, whose finish the rate priced at nothing.
FP PRO's own estimate lines record the same two sources: each line's treatment cost comes from
the treatments table (`CostoEsternoFromTrattamenti`, per `KG` in its demo job) or from the
profile's price list in the colour. A DOMAL TOP65 window in a group C colour now costs, in its
profiles, exactly the sum of their metres at the archive's group C prices. An item picks a group's other
alternatives itself (`position.pickKit`, the Optional fittings section of Properties: a list for
a group of one, ticks for a group of any, and a way back to the kit's defaults); a pick the kit
no longer allows is warned about and the group takes its defaults. The incumbent asks for these
in the optional kits and fittings pages of the wizard that adds a style to a job, which
FrameCraft doesn't have. A kit can also be one of a kit group's (`.KNF`, the 6.0 manual's groups
of kits): a series' window kit in a group that takes exactly one gets the group's other kits for
the same window as alternatives, read from their names like the rule's own (a mounting variant
such as `SCOMPARSA` stays with its window; two-sash, sliding and other series' kits are left
out), and an item swaps one in for the series' kit (`position.swapKit`, the same Optional
fittings section). Over the 90 public archives 366 kit rules of 200 series, in 33 archives (Alsistem, Edilsider, Domal and Aluk), get 812 alternatives: 15 distinct sets, each checked by hand against the kits' names and descriptions (Alsistem's coplanar, TOPLINE and concealed-hinge variants of `PLANET 1ANTA FIN`, Domal's minimal mounting `MINIMALE 1ANTA FIN` for `TOP55`, Aluk's visible or concealed hinges for `C67K`); no series gained or lost a kit rule (818, 564 with a door kit). The groups that take one or
none, or any, are a series' optional kits (the 7.0 manual's optional kits pages; locks,
burglar-resistance kits, handles, gaskets on three or four sides, base fixings: not a window's
kit but chosen to go with it). A series is offered a group's kits named after it or linked to
it by `.KPS`, less its kit rules' kits and their alternatives; a group that takes exactly one
and holds no rule's kit is still left out. An item ticks them, or picks one or none, in the same
Optional fittings section (`position.pickOptionalKit`), and a picked kit's items are sized by
the window's outer size and the first sash, like a kit rule's; a kit the series no longer offers
is warned about and left out. Over the 90 public archives 390 series in 61 archives get 892
groups with 4896 kits (Domal 286 groups, Metra 406, Ponzio 168, Aluk 26); sampled groups were
read against their names (Domal's `DSLC160` handles and RC2 kits, Metra's locks and
three- or four-sided gaskets shared through `.KPS`). Still missing: the
0/1 flag in a row's 37th field (meaning unknown), the
kit rows left out (other conditions, and formulas with other variables: `AE` other than once on
each side, the other sashes' widths `O2`…`On`, `SX`; a piece as long as the first sash's width,
code `101`), gaskets measured on the
sash, glass or opening rather than the window's outer size (a sash's width is its outer width,
where the incumbent measures it at the hardware groove by default), the hardware makers'
two-sash tables (below), a form for sized and grouped kit items in the Database window (they are
edited as JSON), and the picked defaults compared with the supplier's own. The hardware makers'
selection tables (`Accessori/<maker>/*.roto` and `*.gu`, 93 files in 24 archives, 23 of them
Domal's, 10 distinct; the incumbent's *ferramenta* tables, which the manuals don't describe) list
for each window type Roto's or GU's fittings by the sash's height and width, the hand (`DX`,
`SX` or both), the handle height and options such as a strike plate or a handle's colour. Each
one-sash type becomes a hardware set (`DOMAL_POOLFILE F1-dk`) for a casement, tilt-turn or hopper
sash, with a kit for each hand: a row is a kit item with its sizes as conditions, an option is a
choice group of one or none (a value named *standard* picked by default) and a fitting in one of
several colours a group of exactly one. The tables name no series and no other table links them,
so an item takes a set by hand (`position.setHardware`, Properties ▸ Item ▸ Hardware set), with a
handle height or, by default, the highest its kit's fittings are made for. Each sash the set
fits takes its hand's kit, sized on the sash; a set that fits no sash of the item, a kit with
nothing for the handle height and a set with nothing for the sash's size are warned about. Over
the 90 public archives 395 sets with 709 kits import (52 rows left out: 42 of Askey's naming Domal
fittings its accessory table lacks, and two rows of Domal's TOP65 W GU table in five archives
whose code is a placeholder, `D61010xx`). A Domal TOP65 1000 × 1400 mm tilt-turn (sash
870 × 1270 mm) with `DOMAL_POOLFILE F1-dk` takes the left hand's ten fittings, 40.47 before
mark-up, read by hand against the table's rows (base kit, the espagnolette for a sash of 1101–1350
mm, the arm for 751–950 mm, the side lock, the white covers); unit price 434.58 → 508.40. Still
missing: the two-sash types (which sash a row is for is not read), field 160 (a position on the
sash, unread), Roto's per-hand types (`F1AntaSxDk`), which become a set used for both hands so the
item picks the set for its hand, and a handle height's range (the tables write points). Domal's
TOP65 W GU table types rows 261–288 `F1-dk-scf` amid its `F1-bt-scf` rows, so that tilt-turn set
takes them too, as the table says. A hopper table (`was-mar`, sashes up to 1200 mm high and from
900 mm wide) has nothing for a 1270 mm sash and says so. The count by distance rounds
down: the manual doesn't say, but over a thousand supplier formulas add one distance to the size
(`2*L+4*H+2000` every 2000 mm), which only rounds up on that reading. Doors import: a series' door leaf is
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
calculated from the archive's own profile and glass prices. On the 90 archives the import reads
today, 49,858 kits import (47,272 before sized rows were read) and 848 series get 2,171 kit rules
(596 by name alone, before the archive's kit–series links were read: 240 now take a kit only the
`.KPS` table ties to them, as Alsistem's series take its `PLANET` hardware lines; 585 of them a
door's). 30 of them, with 100 rules, came with the codes cut to eight characters: Ponzio's
`PNT75TTH` in 21 archives takes its `PNT75TTHI` casement, tilt-turn, hopper and door kits (a
1000 × 1400 mm tilt-turn's gaskets and fittings, 37.98 before mark-up, checked by hand against
the kit's rows), and Alsistem's and Edilsider's `AL_CONCE` in 9 its `AL-CONCEPT` casement and
tilt-turn kits, though it has no default frame or sash to calculate with.
Sliding, sizing-error, handle, lock, French-window and other series' kits are left out. 149,916 of their 499,156 items hang on the window's size: 138,543 on conditions (92,894 on
the height, 29,938 on the width, 11,763 on the first sash's width) and 11,377 counted by
distance. 12,028 kits have choice groups, 20,964 in all (5,639 of exactly one, 8,613 of one or
none, 6,712 of any) with 72,171 alternatives, 15,878 picked by default; before they were read
every alternative was counted, and the grouped rows no longer add to the plain ones (504,998
items). Domal's TOP55 casement kit, for one, takes two, three or four of its hinge item
(`D4240046`) on a window up to 1200, 1800 or 5000 mm wide; checked with the CLI on 1000, 1500
and 2000 mm windows.

Profiles cut to length came next. On the 90 archives, 41,830 kit items are a profile cut to
length and 2,942 gaskets take a length offset. 450 profiles are copied into a series from its
range's common series. Kits went from 50,567 to 51,709 and optional kits from 4,896 to 5,031:
these are kits that were empty before, since profiles and gaskets cut to length were all they
held. Among them are Metra's track covers for NCS150HS and NCS170HS (16 optional kits each, in four
archives) and Alumil's waterproofing profiles. Gastaldello's EL60 now takes its casement kit in
three archives.

A count of tracks in a kit's name (`1B`) now marks a sliding window's kit. That drops 23 rules
that had given Domal's SLTB65 drainage cover to casements, so 851 series get kits.

Checked with the CLI:
- Aluk's REV02 APR17 45N tilt-turn at 1300 × 1500 mm cuts its K1450 drive rod to 615.5, 551.5
  and 551 mm, square cut, which matches the kit's rows read by hand. At 1000 × 1400 mm it cuts
  only 251 mm, as the rows' size conditions say. In the VM's release build the three pieces show
  on the cutting list in both languages, and on the bar plan as one 6800 mm bar with 1.72 m
  used.
- Ponzio's PNT75TTH casement cuts its 50-5221 to the height, and two of them nest on one bar.
- Gastaldello's ECO68 tilt-turn cuts its 299003 to the height and the width.

No archive prices a kit's profile. The pieces add their weight (0.252 kg on the 1000 × 1400 mm
Ponzio window) and are priced only when the catalog has a price for them.

Rows on the handle's height. A kit formula may name the handle's height, `HMAN` or `HND`:
Aluk's drive rods above and below the handle (`H-HMAN-215`, `HMAN-123`), Metra's sliding
sash's (`HND-67`). The manuals list both as the variables for the handle's height, which the
incumbent asks for when a window goes into a job; the archives store no value for them. These
rows are now read (`KitDim::HANDLE`). The pieces are cut on the item's handle height
(Properties ▸ Item, `position.setHardware`'s `handle`), else on the highest handle height the
kit's own items are made for, as a hardware set's kit is sized. With neither, the pieces on the handle's height are left out and the window
is warned about, naming them (`kit 45N 1AR measures K1450 on the handle's height, and the
position gives none: left out`); a piece is named only when the window's other sizes would take
it. FrameCraft invents no default height. Over the 90 public archives 1,718 more kit items
import, all profile pieces (123–125 in each Aluk archive, 109–110 in Metra's, 20 in Ponzio's),
and 37 more profiles are copied into the series that take them. Diffed against the M1.af
library, no kit rule or item is lost, and every item gained is on the handle's height.

Checked with the CLI:
- Aluk REV02 APR17, 45N tilt-turn at 1300 × 1500 mm: with the handle at 1000 mm K1450 is cut to
  328 (`H-HMAN-215+43`) and 857 mm (`HMAN-143`, for widths 1257.1–1457), besides 615.5, 551.5
  and 551 mm; at 600 mm to 728 and 457 mm. `HMAN-123` is for widths up to 1257 and is not taken.
  With no height the three other pieces are cut and the window is warned about.
- Metra WIZARD UPG GIU19, NC65STH at 2400 × 2200 mm with its optional kit SK01-MHA-01 (a
  tilt-and-slide's fittings): NC6374 is cut to 983 mm (`HND-67`) with the handle at 1050 mm, and is left out with the
  warning without it.

Rows on the outer box. A kit formula may name the width and height of the window's outer box,
`LBOX` and `HBOX`: Domal's sliding tracks and drips (`LBOX-98`, `LBOX/2` with an offset of
−111), Alumil's frame gaskets (`2*LBOX+4*HBOX`, beside the sash's `4*L+4*H`). The manual lists
them as the width and height of the outer box (FP PRO USO 9.5, §6.6), which is the window's
outer size: what `L` and `H` already stand for in FrameCraft. These rows are now read as `L` and
`H` (an approximation already made for `L` and `H`, which the incumbent measures on the
opening). Over the 90 public archives 8,496 more profile pieces, 1,103 more gasket and 1,465
more piece items import, 41 more profiles are copied into the series that take them, 710 more
kits are kept and 44 more optional kits are offered (Domal's TOP65 drips, Gastaldello's NT65
cover profile, Ponzio's PON_100 RC3 kit). Diffed against the M1.ag library, no kit rule is lost.
Fourteen items change: Alumil's M11000 and SD95 gaskets, where a box row now adds to the plain
row of the same gasket (M11000 P2AI_SR's 220-11-002-01: `L+2*H+H` once and `LBOX+2*HBOX`
twice, 3 widths and 7 heights), as rows with no condition add up by accessory.

Checked with the CLI:
- Domal TECNICI MAR19, TOP65 casement at 1200 × 1400 mm with its optional kit
  `TOP65 WOOD GOCCIOLATOIO F1A`: the drip D3091045 is cut to 1058 mm (`LBOX`, offset −142). The
  two-sash kit F2A cuts 556 and 489 mm (`LBOX/2`, offsets −44 and −111). Before, neither kit was
  offered.

Rows on the sash. A kit formula may name the sash's size: the opening's height or width, or
the first sash's width `O1`, with `AE` added once for each side, `H+AE+AE`, `L+AE+AE`,
`O1+AE+AE`, halved, with an offset or less the handle's height (`H+AE+AE-HND`). Few cuts are
measured so (Metra's NC6374 sliding rod, `(O1+AE+AE)/2` 1,245 rows), but most size conditions
are: 12,773 rows on `H+AE+AE` and 15,912 on `O1+AE+AE`, Metra's track sets and scissor stays by
the sash's width among them. The manual lists `AE` as the AE value of one of the opening's
profiles and `O1`… as the casement sashes' widths (FP PRO USO 9.5, §6.6). Added on both sides
of the opening it is the profiles' overlap, and the formula is the outer size of the sash the
kit is fitted to: what FrameCraft measures for each sash (`KitDim::SASH`, `SASH_HEIGHT`). These
rows are now read when `AE` comes twice for each side the formula names. A kit on the frame or a
fixed light reads the first sash's size, as the rows by the sash's width already did. Over the
90 public archives 5,135 more profile pieces (2,109 of them on the handle's height too) and
24,307 more piece items import, 3 more profiles are copied in, 365 more kits are kept and 2
more optional kits are offered. Diffed against the M1.ah library, no kit item is lost.

One of the kits now kept holds only a sash's transmission rods (Ponzio's `PSCUDO 1A - ASTE`,
*aste di trasmissione*, rods picked by `O1+AE+AE-200`). By its shorter name it took PSCUDO's
casement from the window's own kit `PSCUDO 1ANTA PERSIANA` in 16 archives. A kit named for its
rods (`ASTE`) is now that part's, as a handle's or lock's kit is, and no window's; a window's kit
with a lever rod says `ASTA` (`AL-WOOD A-B 2 A ASTA A LEVA`).

Checked with the CLI:
- Metra WIZARD UPG GIU19 (clienti, Italian), NC65STH casement left at 1400 × 1600 mm with its
  optional kit SK01-MHA-01 and the handle at 1050 mm: the sash is 1220 × 1420 mm, and NC6374 is
  cut to 650 (`(H+AE+AE)/2`, −60), 199.5 (`H+AE+AE-HND`, −170.5), 983 (`HND`, −67), 593
  (`O1+AE+AE`, −627) and 1012.5 mm (−207.5, for sash widths up to 1280), as the kit's rows read
  by hand. The track set MA7102 and the scissor stay MA7127 (1081–1280 mm) are taken. Against
  the M1.ah library only the 983 mm piece is cut, and no track set or stay is taken.
- At 700 mm wide the sash is 520 mm: the narrow MA7100 and MA7126 are taken, the −627 piece
  comes out negative and is dropped, and the archive's own marker `_ERRORELMIN` (*L inferiore
  ai limiti minimi*) shows on the accessory list, as the supplier flags a sash too narrow.

Still read as unknown, so the row is left out: `AE` once (Ponzio's rods measured from the sash's
edge, `HND+AE-125`, `H-HND+AE-150`; Metra's `H+AE`), `O2`…`On` (the other sashes' widths), `O1`
alone, `AE` with the outer box, doubled signs (`H++AE+AE`), `SX`, `HSX`, `AM`, and the other
standard variables. Gaskets measured on the sash (`L+AE+AE`, `O1+AE+AE` with an offset, about
84 rows) are left out too: a gasket's length is still measured on the window. A two-sash kit's
row on `L+AE+AE` reads the first sash's width, which may not be what its archive means.

Faces and overlaps (M1.ak). The cuts depend on each profile's face, the width it takes from the
light, and each sash's overlap, how far it reaches past the light behind its frame. Until M1.ak an
imported face was the drawing's whole extent, outer edge to inner edge, and every overlap 0, so a
frame took its full width from the light and a sash was cut to the light: on Aluk's 45N casement
at 1200 × 1400 mm the sash was cut to 1110 × 1310 mm. The drawings mark where the calculation runs
as attribute definitions on the elevation axis (`VC_START`, `VC_END`, or `HC_START`, `HC_END` on a
drawing turned a quarter, about one in six of them). From the profile's outer edge, a frame's or
sash's start is where its light or glass begins, its bead seat or rebate floor, and a mullion's
two lines are where the lights on its two sides begin (610 of 702 public mullions are symmetric
about their centre). A frame, threshold, sash, door leaf or bottom rail now takes its face from
its start, and a mullion or transom from the distance between its lines; beads and other profiles,
and drawings without the lines, keep their extent. The node files
(`Profili/<maker>/<system>/Nod/*.nod`, binary: a 17-byte header, then records of 343 bytes plus
400 per extra block, three profile slots of a 41-byte name and a use code, and places as 80-bit
floats) draw profiles together: for a frame (8050) or threshold (8130) with a sash (8090) or
bottom rail (8120), the sash's outer edge sits at a place along the elevation from the frame's
outer edge, and the frame's start minus that place is the sash's overlap. A node with the frame
itself moved is not read. Of the 8,047 nodes of a frame and a sash (8050, 8090) in 20 public
archives, 1,826 have the frame moved and 719 a frame without the lines; of the rest 4,701 give 0
to 30 mm, 786 less than 0 and 15 more. The negatives are mostly odd pairs (a frame listed as a
sash, sliding and folding tracks, door linings), but some are flush door leaves (Schüco's 362080
with 362170, −5 mm). So a sash takes the most common overlap of its nodes on the series' default
frame (a bottom rail: on the default threshold, else the frame), else of all its nodes, keeping
−20 to 30 mm and less than the sash's face; the catalog now takes a negative overlap, a sash that
much inside its light. Over those 20 archives 29,098 of 30,560 profiles have the lines (4,599
drawn turned), 14,881 take their face from them, and 1,304 sashes and bottom rails get an overlap
from 6,863 nodes in 413 files (431 of them on the default frame or threshold); the casements
mostly come out at 6 mm (Aluk, Alsistem, Domal), the flush leaves and rails at −3.8 to −4.1 mm.
The 45N casement is now cut to 1156 × 1356 mm (frame face 28, overlap 6 on a 1144 × 1344 mm
light), its beads to 1054 × 1254 mm.

Glass bites and engagements (M1.al). Until M1.al an imported profile's glass ran to the line its
face ends at, bite 0, and a mullion or transom stopped at the frame's line, engagement 0. The node
files draw those too. A node of a profile and its glazing bead (8180, 8270), and one of a bead and
the glass (8510) or panel (8500) it holds, each place the second profile's end line from the first
one's start line (an 80-bit float at byte 221). So the glass's edge is the profile's start, plus
that place to the bead's end, plus across the bead (its start minus its end), plus the bead's
place to the glass, the most common over the bead's glass nodes. On the public series it is 5 to
9.5 mm in front of the line, the glass on its setting blocks clear of the rebate floor or bead
seat the face is measured to. A frame, threshold, sash, bottom rail, mullion or transom takes the
most common place over its beads, kept from −5 to 20 mm, as a negative glass bite; the catalog
now takes −200 to 200 mm, and a light too small for its glass is an error. A node of a frame or
threshold and a mullion (8060) or transom (8070) places the bar's end on the frame, and the
frame's start minus that place is how far it reaches into the frame (−10 to 20 mm kept), the most
common on the series' default frame or threshold, else of all its nodes. Over the same 20
archives 2,831 profiles take a glass bite from 70,623 bead and glass nodes (1,327 sashes, 808
frames, 367 bottom rails, 308 mullions), most often −5, −7 or −8 mm, and 343 mullions and
transoms an engagement from 2,755 nodes, 148 on the default frame or threshold, most often 4.5 or
5 mm. The few outside 0 to 10 mm are Rabel's wall covers and glass joint covers and its curtain
wall's assembled mullions, which its archive files under the mullion code. Aluk's 45N casement at
1200 × 1400 mm now cuts its glass to 1040 × 1240 mm, 7 mm short of the sash's 1054 × 1254 mm line
on each side, and a fixed window of the same size split by a mullion cuts
the mullion to 1353 mm (1400 − 2 × 28 + 2 × 4.5) and each glass to 543 × 1330 mm, worked out by
hand from the nodes.

Corner joints (M1.am). Until M1.am every imported frame, sash and bead was cut mitred. A style
file (`Profili/<maker>/<system>/str/…/*.STR`) draws each piece of its window in a preview, a
bar by its four corners (outer start, outer end, inner end, inner start), before its tree lists
the pieces, in the same order, with their profile drawings and use codes; the glass and panels
the tree lists without a preview are dropped when the counts differ, and a style whose counts
still differ is not read. A level bar whose inner corners are set in from its outer ones is
mitred. One with both ends square either runs past the bar it meets or stops on it: the
horizontals running through is a long joint, the verticals a short one. A frame, sash or bead
takes the most common over the styles of its own series, else over every style that names a
profile of its code (a range's styles often draw their beads from a folder of common profiles,
of which each series has its own copy). Only a style's first part, up to its section drawings,
is read, up to 256 MiB of styles an archive; the rest are counted unread. Over the same 20
archives 9,132 of 9,223 styles match their pieces and give 3,394 profiles a joint: 2,357
mitred, 673 long (573 beads, 91 frames, 9 sashes) and 364 short (289 frames, 74 sashes, 1
bead). Aluk's 45N bead K1606 is now cut 1144 mm across and 1291.2 mm up, square, on the 1144 ×
1344 mm light of a fixed window (the bead's face 26.4 mm), worked out by hand. Still not read:
a joint per corner (a profile takes one joint at all its corners).

Until M1.an a series without a default sash, mullion or transom calculated nothing, not even a
fixed window: 191 of the 342 series with a default frame over the same 20 archives. Now only a
window that opens or is split needs them. Aluk's PL80 fixed window (frame cut long) and Rabel's
R3600 49 Step casement (frame cut short) at 1200 × 1400 mm cut as worked out by hand: frame
1200 and 1244 mm (with M1.ao's face, 78 mm), and 1400 and 1158 mm, square; the casement's sash
1142 × 1342 mm, mitred.

The drawing's local frame (M1.ao). Until M1.ao the calculation lines were measured from the
drawing's lower edge (its left edge turned), and the section drawn from there. Three more
attribute definitions place the drawing's local frame: `FP_LCS_ORIG` at the profile's outer
corner, `FP_LCS_INTERN` 10 mm from it towards the light and `FP_LCS_HOT` towards the inside of
the building. Most drawings have the origin at the extent's minimum, but 2,047 of the 29,098
with calculation lines over the same 20 archives (1,193 of them turned) have it at the maximum,
and the node files place their profiles from that corner: Aluk's PL80 node of frame K168 and
sash K155 on frame K154 places K168 at 78 mm, where K154's line is when read from its origin.
So a face is now measured from the side the origin is on when `FP_LCS_INTERN` runs along the
elevation axis from it (the origin within 0.05 mm of that side), and the depth from the side
`FP_LCS_HOT` points away from; a diagonal, off-axis or incomplete frame keeps the minimum. The
frame–sash nodes now agree with the bead–glass relation in 5,262 of 5,313 cases, 4,983 before.
15,006 profiles take their face from the lines (14,881 before), 1,309 sashes and rails an
overlap (434 on the default frame) and 2,832 profiles a glass bite; 198 frames, 170 sashes and
11 bottom rails change face, 36 of them a series' default (Aluk's 45N bottom rail K1318A 22 → 138
mm, PL80's frame K154 36 → 78, Domal TOP65's sash D1001000 22 → 65). A few shrink to their end
line at the outer edge, as a frame's does: Ponzio's U-shaped counter-frame 365700 and Sistemas'
sliding heads. Gastaldello's ECO68 sash 560511 takes 53 mm, not 22, so its casement at 1200 ×
1400 mm cuts its glass 1034 × 1234 mm (the sash's 1156 × 1356 mm less 2 × 53 and 2 × 8), not
1096 × 1296, and its beads, cut long, 1050 and 1196.6 mm, worked out by hand.

Outward-opening sashes (M1.ap). The node files draw an outward-opening sash with the frame moved
through the depth (by about its own depth), and some series move both profiles; their place
along the elevation axis still gives the overlap. Until M1.ap those nodes were skipped, so the
sash overlapped by 0. They now count for a sash without a usable node as drawn: where both
exist, the nodes as drawn win, since some moved ones are drawn loosely (Twin's RX600 sash
RX60201 has one at 26.8 mm against 20 as drawn). 9,367 frame–sash nodes are read over the 20
archives (6,863 before) and 1,785 sashes and bottom rails take an overlap (1,309), none of the
earlier ones changing. Checked against the glass sizes FP Pro saved in its styles (`RealL`,
`RealH` on the glass pieces): of 56 one-light styles, 6 match exactly and 8 within 1 mm (4 and 6
before). Gastaldello's ECO68 outward casement (sash 560589, overlap 6) at 1200 × 1500 mm cuts its
glass 1010 × 1310 mm, as FP Pro does. Still apart: a profile listed under two uses takes one role
(Vitale's outward sash ER670645 is a frame in the catalog, so its style's glass comes out 60 mm
off), the bead a light takes when a profile has several (Alumil's S67, 5.6 mm), and some series
whose saved sizes disagree with their own section drawings (Vitale's inward VER series: the
section's dimension puts the glass 98 mm from the outer edge, as FrameCraft does, the saved
size 76).

Two leaves side by side meet with no mullion (M1.aq), as FP Pro's two-sash styles draw them
(`ZT`, a rebated stile on the secondary leaf closing over the main one, and `STULP`, a cover
fixed on the secondary leaf): `style.setMeeting` makes a vertical split's divider a meeting and
names the main leaf, and the series' meeting rules give the stile or cover, the gap between the
leaves' meeting edges and the cover's trim. They are read from the node files' sash–sash nodes
(two sashes, one drawn mirrored: byte 147 or 173 of the record, their places along the axis at
159 and 185) and the styles' cover pieces: over the 20 public archives 1,979 nodes give 1,188 rules in 170 series (260 rebated, 928
with a cover), 492 of the covers with a trim. Checked against the glass sizes FP Pro saved in 66
two-sash windows: 31 are right at the meeting side (within 0.6 mm), among them Gastaldello's
ECO68 at 1400 × 1500 mm, 567.5 × 1348 mm with a cover and 579 × 1348 rebated, as FP Pro cuts
them, Gastaldello's ECO68LL, EL50N, EL65P, EL72P and EL76E, Ponzio's PNT65TT and PNT75TTH,
Twin's CX600, CX850, RX450, RX600 and RX700 and Vitale's VER series; 16 are off by the same
amount on every side, their series' one-sash error (the meeting side measured as the width's
difference less half the height's). Still off at the meeting side: Domal's TOP55 and TOP65 rebated (−1.5 mm, 8
styles), Alexia's hidden sash (74MAGNUM
`SCOMPARSA`, +20), Alumil's S77 with a dummy mullion (+11.9), Twin's WX710 (+5.5, −1.1),
Alexia's 74MAGNUM with a cover (+2) and Twin's CX700 F2A (+1.5); two styles' sashes have no rule (Alumil S77918,
Rabel's C8204-1), because no node pairs them. The cover's trim is read from the styles'
formula and not yet checked against a saved cut. Two leaves take each leaf's one-sash kit and
hardware set. Import the archives again to
get the rules (import version 26).

A window is measured at its frame's end line (M1.as): a Z frame's wing lies outside the window's
size, and the frame is cut that much longer at each end. Over the 20 public archives 2,944 frames
and thresholds take a wing. Checked against FP Pro's glass sizes in 169 styles, with each piece
defined as drawn, 58 match and 7 more are within 1 mm; with the series' defaults 44 and 4. Still
off, and further off than before because the frame's error had hidden theirs: Alexia's 74MAGNUM
doors (+32 mm wide, +10 high, the leaf or its threshold), Alexia's hidden sash `SCOMPARSA` and
Edilsider's AL_NAT70 door. Four of the 149 Z-frame styles checked (two
Gastaldello, one Schuco, one Twin) are measured at the frame's outer edge in spite of its end
line, which no rule here tells apart.
Import the archives again to get the wings (import version 27).

A profile that holds its glass with no bead, a slide-in sash (`vetro infilare`) or a
structural-glazing vent, takes its glass bite from its own glass nodes (M1.at): where the
glass's edge is from its start line, which may be its sightline, so the glass may run into it as
far as its outer edge. Over the 20 public archives 3,441 profiles take a glass bite from the
nodes (2,832 before). Against FP Pro's glass sizes in the same 169 styles, with each piece
defined as drawn, 76 match (58 before) and 8 more are within 1 mm; 19 are closer and none
further off. Twin's slide-in glass styles (`VI`) and its CX700 styles now cut as FP Pro does,
the two-sash ones at the meeting side too. Twin's CX450 F2A_VI, 9.5 mm off each way, came right
with M1.az below. Import the archives again to get them (import version 28).

A light takes the bead for its holder's glazing rebate (M1.au): every imported profile keeps its
rebate (`Sede vetro`), the bead rules come from the glazing rows of every rebate, each with its
own, and the bead of a sash's light is the one for the sash's rebate, of a fixed light the one for
the rebate of the profile at its top. Before, only the sash's rebate's rows came in, so a frame
with another rebate took the sash's bead, or none. In the same 169 styles 72 take the bead FP Pro
saved (47 before), none of the others losing it, and the glass sizes are as before in every style.
Still different in 97: styles with no bead (Twin's CX700 `AS*` structural glazing, 11), Domal's
TOP55 and TOP65 styles saved with older beads (16), and series whose style takes another bead than
the table's first for the glass (Ponzio PNT75TTH, Sistemas Alumina KONCPT40, Alumil S77). A glass
bite per bead, from the nodes of a profile with each bead, was tried and left out: it put 9 styles
closer and 11 further off, a bead's few nodes often having no measured place. Import the archives
again to get the rebates (import version 29).

The glass sits where its bead seats that glass (M1.ay). A bead's nodes with the glass are drawn
glass by glass, and the seat changes with the glass: Alumil's S60431 holds a 6_12_6 unit 14.8 mm
in front of its start line, a 6_20_6 one 13.2, a 48 mm one 12. FrameCraft kept one place per
profile, the most common, so Alumil's sashes cut their glass about 3 mm a side off. Each bead now
keeps its seat for every glass its nodes name (the first node of a glass that gives one), and
each profile holding glass where each of its beads starts on it (the first node of the pair, a
bead drawn under half a millimetre off the start line being on it). A light's glass is placed
by the bead it takes and that bead's seat for the glass: the glass's own code first, as an
imported catalog's glass table names its glass as the nodes do, else the nearest thickness within
a millimetre, a code giving the panes (`6_12_6`) before one giving the thickness alone (`24MM`),
as three in four of the glass pieces in FP Pro's saved styles are coded by their panes. Without
both, the profile's glass bite serves as before. Over the 20 public archives 2,062 beads seat
26,433 glasses and 2,921 profiles place 11,193 beads. Against FP Pro's glass sizes in the same
169 styles, with each piece defined as drawn, 92 match (76 before), 5 more are within 1 mm (8)
and 70 are off (83), whether a light's glass is named as in the archive or known by its thickness
alone; with the series' defaults 46 (44). 19 styles are closer, among them Alumil's S67, S77 and
S91 casements and fixed lights, Rabel's 720 and 820, Twin's CX450 `GA` and Gastaldello's
ECO68LL two-sash and EL77W windows, and 17 further off: seven Vitale VER styles by 0.1 mm (a bead
drawn 22.04 mm across), six already far off (Alexia's 74MAGNUM doors, Alumil's S77 with a dummy
mullion or low sill, Rabel's 7200, Sistemas Alumina's KONCPT40 `PISADOR`), and four from right
or nearly to off: Alumil's S77 single fixed window (2.3 mm, its frame's nodes giving 4.8 mm where
FP Pro cuts 9.8), Gastaldello's EL50N and EL76E two-sash windows (1.6 and 1.3) and Rabel's 720-F
(9, its bead's nodes giving 11.5 mm where FP Pro cuts 7). Import the archives again to get the
seats (import version 31).

A profile holding its glass with no bead keeps where it holds each glass the same way (M1.az):
a slide-in sash's own nodes with the glass place each glass separately (Twin's CX45203 a 33_9_33
unit 5.25 mm short of its start line, a 20 mm panel 10; its WX7123F a 28 mm unit 4, a 6_12_6 one
5), where it kept the most common. The light's glass is placed by its bead's seat when the
profile places that bead, else by the profile's own place for the glass (by code, else
thickness, as for beads), else by its one bite. Against FP Pro's glass sizes in the same 169
styles, with each piece defined as drawn, 98 match (92 before) and 64 are off (70) with the
archive's glass codes, 7 styles closer and none further: Twin's WX710 slide-in casements and
two-sash windows (2.1 mm → 0) and CX450 F2A_VI (9.5 → 0). With a glass known by its thickness
alone 95 match, Twin's RX600 `VI` styles moving 1.4 mm off, their sash holding two glasses of a
thickness differently. Import the archives again (import version 32).

Bead families (M1.bb): a series' glazing table names a bead family on each row (Domal's TOP65 has
eight: rounded or square, snap-in or clipped, with corners, a 3+1 with a clipped bottom bead under
three snap-in ones), and FP Pro's styles pick the family's beads, a style's light keeping its
own per side. The import keeps each family's rules with its name and, for a 3+1 row, its bottom
bead; a light picks its family (`style.glazingBead`, the incumbent's Glazing bead command) and
Define profiles may set each side's bead. Each side's glass is placed by that side's bead. The
seat of a bead for a glass is the first record of the pair in the node files read in the order of
their paths, as FP Pro meets them listing its series folders (Domal's DOMA_COM.nod seating 6_15_44
at −12.0 before GLASSES.nod's −10.696; Ponzio's GLASSES.nod seating 6_15_5 at −12.5 before
PNT_COM.nod's −15.0); the importer had read them in the archive's order. Against FP Pro's glass
sizes in the same 169 styles, each piece (beads now included) defined as drawn, 112 match (98
before), 2 within a millimetre (5) and 53 off (64), 13 styles closer and none further: Domal's
TOP65 one- and two-sash windows (3.0 mm → 0.1), Gastaldello's EL50N, EL65P and EL76E two-sash
windows (1.6, 0.6 and 1.3 → 0), Alexia's 74MAGNUM two-sash window (4.0 → 0.6) and its doors and
hidden-sash window, Alumil's S77 narrow tilt-and-turn and Ponzio's PNT52TT closer. Import the
archives again (import version 33).

Glazing accessories (M1.bd): the archive's `.PNF` table is FP Pro's glazing-table accessories
(`AccessoriRiempimenti` in its database, the same columns: family, glass thickness, usable space,
kind, code, quantity, optional, measure, formulas, length offset, reference dimension, step,
range, size system), what each glazing row makes a light take with its glass: the glass gaskets
inside and out, measured round the glass (measure 3, the perimeter, in 47,150 of its 51,048
gasket rows), and pieces such as the beads' corners. FP Pro's saved styles keep them as fittings
on each glass node: of the 15,600 glass nodes with fittings in the 20 archives, 7,800 match a
`.PNF` row of the node's series, glass and beads exactly, 3,800 differ and the rest have no
glazing row for their series and glass. The import gives each bead rule its row's gaskets and
pieces (a change of gaskets splitting a thickness range into rules), and a light takes its
rule's, the gaskets on its glass's width and height, the pieces counted per light.
FP Pro's style keeps the glazing family it was drawn with on each glass node (`PaneTableCode`,
the `.PNS` family id); families share beads but not gaskets (Ponzio's NT75TTH beads 50-5106 in
families with different glass gaskets), so the family is the light's (`style.glazingBead`), not
guessed from its beads, and a light of no family takes the series' first.
Taken: 53,516 of the 81,850 rows; left out: optional rows (13,327, the incumbent's pick at the
glazing), rows on size ranges or counted by distance (14,031), rows with a length offset (546),
profiles cut to length (593) and pieces on a formula. Against the fittings FP Pro saved on the
glass of the 138 styles that calculate, each piece and (in 89 of them) the light's family defined
as saved, every one is in the estimate for 101 (none before; 97 with the series' first family),
some for 18 and none for 19. Of those 37, 14 are calculated on a glass or rebate other than the
glazing row's (Twin's `VI` and `AS` glass codes), 12 keep a family with no `.PNF` rows (Twin's
CX700 structural glazing), 4 an optional gasket picked (Ponzio's NT75TTH, G082D or G083D) and 3
no family. The glass sizes are unchanged (112 match). Next: optional glazing accessories as picks
(13,327 rows), then the rows on size ranges. Import the archives again (import version 34).

### 2. Comparison with the incumbent and its manuals

The incumbent can be used: FP PRO 9.7.1 runs in the dev VM to its main window, and its commands,
dialogs and screens can be compared with FrameCraft's side by side. Its licence agreement
restricts using it to develop or test similar software; it is used at the owner's decision. No
supplier series is installed in it yet, so its numbers come from the results saved in the
supplier archives' styles (the glass sizes FP PRO worked out, gap 1) and the manuals' worked
examples. Where the VM can't show something (a module not installed, a supplier series), the
published manuals and their screenshots remain the reference.

Checked in the VM so far: Macro Panes (`style.panes`, not yet in FrameCraft) asks the kind of
filling (glazing bead and glass, panel bead and panel, glass, panel), then the beads' insertion
rule (mitred, the horizontals long, the verticals long), then the lights to fill, the glass and
bead combination coming from the series' glazing table; Glazing bead and Define profiles set a
light's beads, which FrameCraft now does with `style.glazingBead` and the `bead` piece (M1.bb).
FP Pro's database (read in the VM) keeps the glazing-table accessories in `AccessoriRiempimenti`
with the `.PNF` table's columns in its order, and its DEMO series' rows give an inner and an outer
glass gasket measured on the perimeter; FrameCraft now imports them with each bead rule (M1.bd).
The DEMO series has no drawings, so FP Pro can't draw a window of it to show the amounts.

FP PRO's database also keeps the estimate of its demo job (`DEMOJOB`, four items of the DEMO
series): a line per profile, glass and accessory with the quantities, prices and costs FP PRO
worked out, and the job's estimate settings. Recomputed with FrameCraft's formulas (M1.bg), all of
them agree.
- Profiles: 176 values agree to the rounding of the stored values (weight = metres × kg per
  metre; raw = weight × price per kg + metres × price per metre; treated = weight × the outside
  treatment's rate, plus the inside's when it differs).
- Glass: 24 values agree exactly (area = width × height; cost = count × area × price per m²).
- Accessories: 31 lines agree exactly. FP PRO keeps the price per sale unit (a pack of 250
  pieces, a 200 m roll) and divides it by the unit. The supplier archives' `.fit` rows already give
  the price per piece or metre, the pack being a separate field, so FrameCraft is right not to
  divide.

FP PRO optimises a profile's bars across the job as FrameCraft does: the same profile and colour
shares bars between items. Its whole bars are then handed to items, so one item can carry more
bars than it uses and another fewer. FrameCraft shares each bar's cost by the pieces' net length
instead. FP PRO's totals are within one bar of the net length's lower bound (3231: 11 bars of
6500 mm for 62.4 m; 3266: 17 of 6000 mm for 91.7 m), but the database keeps no cutting list, so
its plans can't be compared bar for bar.

The estimate's totals aren't stored either (the `Commesse` table is empty), and the job's item
files aren't in the VM, so FP PRO's job window can't open the demo job's estimate (it first stops
at a database error, `dalGetJobList_first`: its SQL reads a column this older database lacks).
A new job can't be made either: FP PRO draws a frame of the DEMO series but asks for each bar's
section drawing, and the series has none. The price cascade was checked instead against FP PRO's
own estimates in the manuals' screenshots, and against what its data layer (`fpdal_m.dll`, .NET)
does with them (M1.bi):
- 9.5's demo door: net cost 758.63, overheads 15 % → industrial cost 872.42, profit 30 % → total
  cost 1134.15, misc. expenses 226.83 (the demo job's four lines of 5 % on the total cost) →
  taxable 1360.98, VAT 20 % → 1633.18. FrameCraft gives the same to the cent.
- 8.0's: 759.88 → 873.86 → 1136.02 → 1363.22, also to the cent.
- The data layer's taxable base (`GetImponibile`) adds up the industrial cost, the profit amount
  and the commission amount, and each misc. expense (`SetPrezzoSpeseVarie`) is a fixed price or a
  percentage of that total cost, added to the taxable amount or listed apart. FrameCraft took the
  commission on the selling price, dividing by 1 − commission, and counted the catalog's expenses
  in the net cost, so overheads, profit and commission were charged on them. Both now follow FP
  PRO: commission on the industrial cost, like profit, as the manuals put it ("Industrial Cost +
  Profit percentage + Commission percentage gives the Total Cost"), and the expenses after the
  total cost, as they are.

Not checked against a number: the commission's base and the discount, which are nil in both
examples. FP PRO's estimate module (`preventivo.dll`) is VB6 P-code. Not followed yet (gap 7):
the estimate configuration's switches for overheads and profit per kind of cost
(`SpeseUtileAccessori`, `…Pannelli`, `…Vetri`, `…Profili`, `…Mano`, all on in the demo), its
price variations per kind (`VarProf`, `VarAcc`, `VarVetri`, `VarPan`), expenses listed apart
from the total (`IsAddTot`) and its rounding (`Arrotondamento`).

Done: FrameCraft's main window at 1440 × 900 against the manual's main window, Home ribbon and
Design tab. The Home tab has the same groups and items in the same order. The differences found
are listed under gap 17, and the defects fixed (window placement, a missing glyph, wrong and
placeholder icons, cut-off labels).

Next: the same side-by-side, now in the running incumbent, for every screen (the style designer's
sections, the job and estimate dialogs, the database tables, the printouts), each feature's
behaviour checked there before it is built; one supplier series installed in the VM's FP PRO so
that a cutting list, glass list and estimate can be compared with FrameCraft's number for number;
and the manuals' worked numbers (the sliding-door kit counts, the facade static check) as tests
once those features exist. Screenshots stay in the local notebook and are never committed.

### 3. Non-rectangular shapes

Styles are a rectangular frame. Arches (round, segmental, Gothic), raked heads, trapezoids and
free polygons need curved and angled members in `geom`, bending allowances in `calc`, and the
split tree working inside a shape.

### 4. Sliding, folding, pivot and doors

Fixed lights, hinged sashes and one-leaf hinged doors exist. A door opening (hinges left or
right, inward or outward) takes the series' door leaf and door kit, a bottom rail across the
leaf, and a threshold in place of the bottom frame member; `style.threshold` sets the threshold
under a door (the default), always or never. Two door leaves meet with no mullion, rebated or
with a cover cut short at the top only (M1.aq), unchecked against a saved style. Missing: the
fixed leaf's bolts and two-leaf door kits, side panels, double-action doors, and the sliding,
lift-and-slide, folding and pivot styles, which each need their own overlaps, tracks and
hardware rules.

### 5. Joints and compound members

Each member is one profile, mitred or butted; Define profiles (`style.defineProfiles`, M1.ar)
picks it per piece: each side of the frame, of each sash and of each light's glazing beads
(M1.bb), and each mullion or transom. A light's beads come from a bead family of the series'
glazing table (`style.glazingBead`, M1.bb), whose bottom bead may differ from the other three.
Missing: picking the pieces on the drawing as the incumbent does (Ctrl+click), a joint choice per corner and per
mullion end (the incumbent's multi-joints), the corner rule a light's beads are inserted with (the
incumbent's insertion rules: mitred, the horizontals long or the verticals long; FrameCraft cuts
them as the bead profile's joint says), couplings between frames, reinforcements and compound
profiles, and georgian bars.

### 6. Style library and job tools

A style lives only inside its item. Missing: saving a style to a library and reusing it, templates
and the wizard that builds a style from a few questions, storing an item into another job,
copying between jobs, labels and the job history. FrameCraft's left panel shows open jobs where
the incumbent shows the series' styles ([`feature-names.md`](feature-names.md)).

### 7. Estimate depth

The cost cascade and its printout exist. Labour rates, per-job expenses, kits, panels and
surface treatments come from the catalog's tables, and an estimate preset fills the job's pricing
in one step (`job.applyEstimateConfig`). Price lists hold what one window style sells for across a grid of sizes,
per customer if wanted (`catalog.createPriceList`). The offer to the customer prints the
positions and totals in one of six theme colours (or any colour), with a logo, a cover with a
title and photo, a covering letter, a page about the company, a closing text, the terms of sale
and a back cover, each one optional (`offer.setup`, `print.offer`). Missing: pricing a job's
positions from a price list instead of the cascade, the offer's texts per job (they are set once
per user), its other layouts, revisions and alternatives inside one job, zero-cost items, and from
FP PRO's estimate configuration (gap 2): overheads and profit switched off for a kind of cost
(accessories, panels, glass, profiles, labour), price variations per kind, expenses listed apart
from the total, and rounding.

### 8. Printouts

Six printouts: style sheets, materials, cutting list, bar plan, estimate and the offer to the
customer. The incumbent has about twenty, a print preview, printer setup and a company header on
each; FrameCraft's header with the logo and the company's details is only on the offer. FrameCraft's page numbers
restart in each printout; a print run should number its pages through.

### 9. Calculation depth

Accessories come from kit rules on opening kind and size, the choice-group alternatives and
optional kits an item picks. Missing: fitting parameters asked at calculation time, and
quantities by area.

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
the next step. Check for updates installs the latest release's Windows executable
([updates](updates.md)); Linux and macOS releases carry none yet, so there it only points to the
release page. No release has been published yet.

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

### 18. Profiles from DXF drawings

Database ▸ Catalogs ▸ Import profiles from DXF… (`catalog.importDxf`) reads a folder of profile
section drawings, its subfolders' included, or single drawings, into a series of the job's catalog
or a new one. It reads the incumbent's own drawings fully (role from the use codes in the folder's
`SHAPES.DAT`, else from the description; face and a frame's wing from the calculation lines;
weight and bar length from the attributes; an additional drawing with an `.ADD` record beside it
is left out) and other drawings by their extent: lines,
arcs, circles, polylines, splines and ellipses, blocks inserted (scaled, turned, mirrored,
repeated, nested), in the units the header's `$INSUNITS` gives when that makes a plausible
section (drawings made in millimetres on an inch template are read as millimetres). The job
draws with the profiles at once: an import into its catalog, or into a new catalog while it has
nothing drawn, is the copy it uses from then on (M1.ba); other open jobs keep theirs until
`catalog.use`. The status bar names the series and counts the profiles read and the drawings
left out. Checked on a real 79-drawing folder from a USB stick (74 profiles, 5 additional
drawings left out), on Windows too: the folder picked in the native folder dialog, then a
window drawn and calculated with the new series. Still to do:

- A catalogue sheet of several sections reads as one profile per section (M1.be), named by the
  code in the label beside each and described by the rest of it; a section without a label is
  named after the file and its place on the sheet. Dimension lines and arrows (groups of lines
  with no closed outline and few lines) and a border round the sheet are left out; an outline
  drawn in open pieces and what lies loose inside it stay together. A drawing splits by default
  only when labels name at least two of its sections: one without labels is one profile drawn
  in pieces (an aluminium-wood profile with its wooden cover beside it), split only when asked.
  Checked on a sheet made of 12 of the stick's sections (all 12 read as their own drawings, with
  labels above or below them) and on 17,000 drawings of nine supplier archives (none split).
  Not checked on a real supplier's sheet: none is at hand.
- `.dwg` files (AutoCAD's own binary format) are not read: save them as DXF.
- A drawing folder's use table (`SHAPES.DAT`) gives each profile its role (M1.bl), checked on the
  stick's folder (41 of 74 profiles take their role from it, four roles change) and on the 2,655
  tables of 89 supplier archives (99.6% of 198,028 profiles get the role the archive's own use
  tables give). A profile has one role where the incumbent lists several uses: a profile listed
  as mullion and transom is a mullion. Uses with no role in FrameCraft keep the description's:
  sliding sash (8100), band (8110), add-ons (8150, 8160), pivot add-ons (8240, 8250), reveal
  (8540, 8550) and the multi-purpose profile (8170), which the incumbent offers in any place.
- What else the incumbent's drawings carry is not read: the bar optimisation settings of each
  profile (`OPTI`: reusable offcut, the bar lengths to try), its usable glazing space
  (`PANE_WIDTH`, filled for about 40% of the profiles in two archives looked at), inertia
  (`JX`, `JY`, `WX`, `WY`), glass thickness range and developed perimeter (zero nearly
  everywhere), and the pairing an `.ADD` record names (the profile and the other series' part
  drawn on it).

### 19. The 3D view

Design ▸ Section ▸ 3D view (`view.3d`) draws the selected item's window in 3D in the canvas, in
place of its elevation, as the incumbent's 3D preview shows a style in a program of its own. Each
member's profile section (from its drawing, simplified to a tenth of a millimetre) is drawn
between the member's outer and inner edges, so its ends follow the piece's joints; sashes stand
proud of the frame on the inside, beads sit on the inner face of what holds them, the glass
against its bead (a double-glazed unit as two panes and a spacer), and a sash's handle on the
side away from its hinges at the handle height. A profile without a drawing is a block of its
face and depth. The picture is drawn by FrameCraft's own software renderer, the same one
`export.png` uses with `view: 3d`; dragging turns the camera, a right or middle drag moves it,
the wheel zooms. `export.stl` writes the model in millimetres. Checked on Windows 11 with a real
series' drawings. Still to do:

- Gaskets, hinges and the rest of the hardware, which the incumbent's preview draws from its
  fittings' drawings; FrameCraft has a handle only.
- The incumbent exports STEP as well as STL, the glass and panels in files of their own.
- A whole job, a block or a facade in one scene.
- A side-by-side with the incumbent's preview: its installation in the dev VM has no series with
  section drawings, so its preview has nothing to draw.
