# Feature names

What FrameCraft calls each feature of the incumbent, and why when the names differ. FrameCraft
uses plain fabrication terms and never shows the incumbent's or its maker's product names in its
interface. Short English menu labels of the incumbent are kept in the menu mirror
(`crates/engine/src/catalog.rs`) for the parity count. Where FrameCraft shows something else,
the mirror's `RENAMED` table maps the label to FrameCraft's name, and this log says why.

## Interface renames

| Incumbent | FrameCraft | Command | Why |
|---|---|---|---|
| Start FP_PRO Database (Home ▸ Tools) | Profile database | `database.profiles` | The label names the incumbent's product. FrameCraft's interface shows no third-party product names. The incumbent starts its separate archive program; FrameCraft opens its Database window on the profiles |
| The Database program (a separate window) | Database (ribbon tab) | `catalog.*`, `database.*` | FrameCraft keeps the catalogs and tables a job is priced from in the main window |
| Job / Lot control panel | Job (ribbon tab) | `job.*`, `calc.*`, `print.*` | The job's actions sit on a ribbon tab instead of a separate panel |
| Estimate window (opened from the job) | Estimate (ribbon tab) | `calc.estimate`, `job.setPricing` | Same name, on its own tab |
| Shortcut structure (left panel: the series' styles and blocks) | Jobs (left panel: open jobs and their items) | — | Different content, since FrameCraft has no style library yet (gap 7) |
| Properties (right panel) | Properties | — | Same |
| 3D preview (the separate View3D program, opened when the installation switches it on) | 3D view (Design ▸ Section) and Export 3D model… | `view.3d`, `export.stl` | Drawn in the canvas in place of the elevation; the model exports as STL (the incumbent's as STEP and STL) |
| C-Lines and Archives (ribbon tabs) | Not mirrored | — | The manuals show the tabs but not what is on them, and the incumbent stops at its hardware-key check without a licence. Mirrored if a manual describes them (gap 3) |

## Concepts

Menus and the ribbon show the mirror's label unless it is renamed above. This table is about the
words FrameCraft uses elsewhere: in panels, printouts, code and docs.

| Incumbent term | FrameCraft term | In code | Notes |
|---|---|---|---|
| Style (door/window design) | Style | `doc::Style` | A frame and its split tree. A style lives in a job's item; there is no style library yet (`style.saveAs`, gap 7) |
| Job item (a style in a job, with quantity and sizes) | Item | `doc::Position`, `position.*` | The UI says *item*. Command ids keep *position*, the trade's usual word for a line of a job |
| Job | Job | `doc::Job`, `job.*` | One `.framecraft` file |
| Estimate (a job at the quote stage) | Job with status *estimate* | `job.setStatus` | Statuses: new, estimate, order, in production, produced |
| Site | Site | `job.setSite` | |
| Series | Series | `catalog::Series` | A supplier's profile system |
| Profile | Profile | `catalog::Profile` | With a role: frame, sash, mullion, transom, bead, threshold, bottom rail or other |
| Glazing bead (Item ▸ Other; *Fermavetro*) | Glazing bead | `style.glazingBead`, `catalog::BeadRule::family` | Picks a light's bead family, one the series' glazing table names (`.PNS` rows' description); the family's rule for the glass gives the beads, a 3+1 family another bead at the bottom (`catalog::BeadRule::bottom`) |
| Glazing accessories (Database ▸ Glazing; *Accessori riempimenti*) | Bead rule items | `catalog::BeadRule::items` | What a glazing row takes for each light (the archive's `.PNF` table): gaskets by the metre round the light's glass and accessories by the piece, added to the light's accessories by the rule that gives its beads |
| Define profiles (Design ▸ Piece; *Definizione Profili*) | Define profiles | `style.defineProfiles` | Picks a piece's profile from the series' profiles: one side or every side of the frame, of a sash or of a light's glazing beads, or a split's mullions and transoms. The incumbent selects the pieces on the drawing (Ctrl+click); FrameCraft names the piece and side in a form. An empty choice takes the series' default |
| Opening / light | Light | `doc::Opening` | The area a split leaves, filled with glass or a sash |
| Mullion, transom | Mullion, transom | `style.addMullion`, `style.addTransom` | Cases of FrameCraft's general `style.split` |
| Swing casement | Casement (side-hung), tilt-turn, hopper, awning | `style.setOpening` | One command sets any opening kind |
| Fitting, kit | Accessory, kit rule | `catalog::Accessory`, `catalog::KitRule` | A kit rule decides which accessories an opening takes, and which profiles it cuts to length (drive rods, tracks), which go on the cutting list; a piece on the handle's height (`HMAN`, `HND`) is cut on the item's handle height, one on the outer box (`LBOX`, `HBOX`) on the window's outer size, and one on the sash (`H+AE+AE`, `O1+AE+AE`) on the outer size of the sash it is fitted to |
| Optional kits/fittings | Optional fittings | `catalog::KitChoice`, `position.pickKit`, `position.kitChoices` | A kit item's choice group; an item picks in Properties ▸ Optional fittings instead of the store-in-job wizard's pages |
| Groups of kits (optional kits/fittings groups), single selection | Kit group | `catalog::KitAlternatives`, `position.swapKit` | A series' kit rule and the other kits of its group for the same window; the Italian interface says *Gruppo kit* |
| Optional kits, no selection or single selection / no selection or multiple selection | Optional kits | `catalog::OptionalKits`, `position.pickOptionalKit` | A series' add-on kits from the groups that take one or none, or any; an item ticks them in Properties ▸ Optional fittings; the Italian interface says *Kit opzionali* |
| Hardware makers' tables (*ferramenta* Roto, GU) | Hardware set | `catalog::HardwareSet`, `position.setHardware` | A hardware maker's fittings for one window type, a kit for each hand, sized on the sash and the handle height; an item takes one by hand in Properties ▸ Item; the Italian interface says *Ferramenta* |
| Calculation lines (`VC_START`, `VC_END`, `HC_*` in a section drawing) | A profile's face | `catalog::Profile::face` | Where a frame's or sash's light or glass starts, from its outer edge, and the distance between a mullion's two lines: what the cuts are calculated with. The drawing's full extent is only the fallback |
| A frame's end calculation line (`VC_END` of a frame or threshold), the wing of a Z frame (*telaio a Z*, *aletta*) | Wing | `catalog::Profile::wing` | Where the window is measured, from the frame's outer edge: a Z frame's wing lapping the wall lies outside the window's size, so the frame is cut that much longer at each end and takes its face less its wing from the size |
| A profile's uses (*utilizzo*: *telaio*, *montante*, *traverso*, *anta*, *zoccolo*, *soglia*, *fermavetro*, *profilo multiuso*…) and shape (*forma*: Z, T, L): an archive's `.PRU`/`.PRI` tables, a drawing folder's `SHAPES.DAT` | Role | `catalog::Profile::role`, `format::role_of_uses`, `format::fp_shapes` | The one place a profile is used in: the first of its uses FrameCraft has a role for (a bead, a threshold, a frame, a sash, a bottom rail, a mullion, a transom, in that order); the other uses and the shape are not kept |
| Local coordinate system (`FP_LCS_ORIG`, `FP_LCS_INTERN`, `FP_LCS_HOT` in a section drawing) | The drawing's local frame | `format::fpz_calc_lines` (`Calc::face_from_max`, `Calc::depth_from_max`) | Which side of the drawing is the profile's outer edge and which way is inside: the face and the section are measured from it |
| Node (*nodo*: profiles drawn together, `.nod`) | Overlap | `catalog::Profile::overlap` | How far a sash reaches past the light on its frame, read from the frame–sash nodes; negative for a flush leaf |
| Node of a profile, its glazing bead and the glass | Glass bite | `catalog::Profile::glass_bite` | How far the glass runs past the line a profile's face ends at; negative when it stops short of it, as the bead and glass nodes give for a face measured to the rebate floor; where no bead holds the glass (a slide-in sash), from the profile's own glass nodes |
| Node of a glazing bead, or of a profile holding its glass, and one glass of the glass archive | Glass seat | `catalog::Profile::glass_seats`, `catalog::Profile::bead_places` | Where a bead, or a profile holding its glass with no bead, holds each glass (the glass's edge from its start line), and on a profile holding glass where each of its beads starts: the light's glass is placed by its bead's seat for that glass, by the glass's code or else its thickness |
| Glazing rebate (`Sede vetro`, the `.prt` row's rebate in tenths of a mm) | Glazing rebate | `catalog::Profile::rebate`, `catalog::BeadRule::rebate` | The rebate a profile holds its glass in; a bead rule with one is the bead for that rebate and that glass thickness, and a light takes the bead for its holder's rebate (a sash's, or the top edge's holder for a fixed light) |
| A style's profile joints (45° or 90° cuts at a frame's, sash's or bead's corners) | Joint: mitre, long, short | `catalog::Profile::joint`, `geom::Joint` | Read from the styles' preview drawings; long runs the horizontals through, short the verticals |
| Node of a frame and a mullion or transom | Engagement | `catalog::Profile::engagement` | How far a mullion or transom reaches into the frame past its line, read from the frame–mullion nodes |
| Colour | Colour | `catalog::Colour` | A colour may name the surface treatment it takes |
| A profile's price in a finish (the `.pro` rows in other finishes, `.CCP` per colour group) | Finish price | `catalog::Profile::finish_prices` | The profile's own price per metre in a colour or surface treatment, the mill price included; the calculation takes it before the finish's rate per kg |
| Surface treatment | Surface treatment | `catalog::Treatment`, `database.treatments` | Priced per kilogram or square metre |
| Database tables (Profiles, Fittings, Glasses, Panels, Colours, Kits, Labour costs, Misc. expenses, Estimate configurations, Profile and Glass thermal transmittance, CE Certificates) | The same names, as tables of the Database window | `database.*`, `catalog.addRecord`, `catalog.setRecord`, `catalog.deleteRecord` | The Italian interface calls the window *Archivi tecnici*. Fittings are stored as `accessories`, estimate configurations as `estimate_configs` |
| Price list, Create price list | Price list | `catalog.priceLists`, `catalog.createPriceList` | A window priced across a grid of widths and heights, kept in the catalog as `price_lists`, optionally for one customer with a discount |
| Estimate configuration | Estimate preset | `job.applyEstimateConfig` | Copies scrap, overheads, margin, commission, discount, VAT, labour and expenses into the job's pricing |
| CE marking setup | CE setup | `ce.setup` | Saved per user, not in the catalog |
| Calculate (F9) | Calculate (F9) | `calc.calculate` | Same shortcut |
| Optimize | Optimize (the bar plan) | `calc.optimize` | |
| Thermal transmittance (Thermal T.) | Thermal transmittance, Uw | `calc.thermal` | By the area method |
| Sheet (style printout) | Style sheet | `print.styleSheets` | The printout id is `style-sheets` |
| Cutting list, bar plan | Cutting list, bar plan | `print.cuttingList`, `print.barPlan` | |
| Detailed estimate | Estimate printout | `print.estimate` | |
| Offer to customer (the separate offer program) | Offer to customer | `print.offer` | A PDF with the job's positions and totals, dressed in a theme colour with a cover, letter, page about the company, closing text, terms of sale and back cover. The incumbent sets these up in its offer program's own windows; FrameCraft keeps them in one form, Customer offer setup (`offer.setup`), saved per user with the CE setup |
| Production times | Production times | `position.setTimes` | Stored per item. Not yet scheduled |

## FrameCraft's own

These are not in the incumbent's menus, and `OWN` in the catalog leaves them out of the parity
count: Save job as (`file.saveAs`), Undo, Redo and Repeat (`edit.*`), Split, Merge and Part size
(`style.split`, `style.merge`, `style.setPartSize`), the list of open jobs (`file.list`,
`file.activate`), the item and style details (`position.info`, `style.info`), Calculate item
(`calc.position`), the batch command (`command.batch`), and the Database window's own actions: duplicate a catalog and undo or redo a catalog edit (`catalog.duplicate`, `catalog.undo`, `catalog.redo`), and Application ▸ Check for updates… (`app.checkForUpdates`), which installs FrameCraft's latest release ([updates](updates.md)). The incumbent is updated by its own installer, outside the program.
