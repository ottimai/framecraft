//! The incumbent's menus (the application menu, the ribbon tabs and panels, the job control panel
//! and the Database program) with stable FrameCraft command ids. A command registered under an id
//! lights up its item, and `cargo xtask parity` measures coverage against the list.
//!
//! Entries: (menu path, label, command id). `/` separates a tab from its panel or a submenu; a
//! label of `-` is a separator. Where the incumbent offers one action in two places (Open in the
//! application menu and on the Home tab) the id repeats, and [`parity`] counts it once. Labels
//! are the short English names the published manuals show; what FrameCraft calls each feature is
//! logged in `docs/feature-names.md`.

#[derive(Debug)]
pub struct MenuItem {
    pub menu: &'static str,
    pub label: &'static str,
    pub id: &'static str,
}

macro_rules! m {
    ($menu:expr, $label:expr, $id:expr) => {
        MenuItem { menu: $menu, label: $label, id: $id }
    };
}

pub const SEP: &str = "-";

pub static MENU: &[MenuItem] = &[
    // The application menu.
    m!("Application", "Open…", "file.open"),
    m!("Application", "Door/window", "position.add"),
    m!("Application", "Save", "file.save"),
    m!("Application", "Save Style As…", "style.saveAs"),
    // FrameCraft's own (in `OWN`): a job is one file, so it has a Save as of its own.
    m!("Application", "Save job as…", "file.saveAs"),
    m!("Application", SEP, ""),
    m!("Application/Options", "Printer configuration", "app.printerSetup"),
    m!("Application/Options", "Automatic save", "app.autoSave"),
    m!("Application/Options", "Use coding", "app.coding"),
    m!("Application/Options", "Units of measure", "app.units"),
    m!("Application/Options", "Automatic dimensions", "view.autoDimensions"),
    m!("Application/Options", "Tool bars", "view.toolbars"),
    // FrameCraft's own (in `OWN`): the interface language.
    m!("Application/Options", "Language", "app.setLanguage"),
    m!("Application", SEP, ""),
    m!("Application", "Print", "export.pdf"),
    // FrameCraft's own (in `OWN`): a newer release, downloaded and swapped in.
    m!("Application", "Check for updates…", "app.checkForUpdates"),
    m!("Application", "Exit", "app.quit"),
    // FrameCraft's own (in `OWN`): undo and redo, kept with the application commands.
    m!("Application", SEP, ""),
    m!("Application", "Undo", "edit.undo"),
    m!("Application", "Redo", "edit.redo"),
    m!("Application", "Repeat", "edit.repeat"),
    // Home tab.
    m!("Home/Style", "New door/window", "position.add"),
    m!("Home/Style", "Door/window wizard", "position.wizard"),
    m!("Home/Style", "New facade", "facade.new"),
    m!("Home/Style", "Modify", "position.select"),
    m!("Home/Style", "Open", "file.open"),
    m!("Home/Style", "Save", "file.save"),
    m!("Home/Management", "Job", "job.info"),
    m!("Home/Management", "Store in Job", "job.storeStyle"),
    m!("Home/Management", "Lots", "job.lots"),
    m!("Home/Management", "Price lists", "catalog.priceLists"),
    m!("Home/Management", "Create price list", "catalog.createPriceList"),
    m!("Home/Block", "Open", "block.open"),
    m!("Home/Block", "Save", "block.save"),
    m!("Home/Block", "Cut", "block.cut"),
    m!("Home/Block", "Copy", "block.copy"),
    m!("Home/Block", "Paste", "block.paste"),
    m!("Home/Block", "Select", "block.select"),
    // The incumbent starts its separate archive program here; FrameCraft opens its Database
    // window, the same one as Database ▸ Archives.
    m!("Home/Tools", "Start FP_PRO Database", "database.profiles"),
    m!("Home/Tools", "FPC", "quality.fpc"),
    // Design tab.
    m!("Design/Opening", "4-sided right-angle opening", "style.reset"),
    m!("Design/Opening", "Polygonal opening", "style.polygon"),
    m!("Design/Opening", "Opening from template", "style.fromTemplate"),
    m!("Design/Macro", "Frame", "style.frame"),
    m!("Design/Macro", "Swing casement", "style.setOpening"),
    m!("Design/Macro", "Sliding casement", "style.sliding"),
    m!("Design/Macro", "Folding opening", "style.folding"),
    m!("Design/Macro", "Macro Panes", "style.panes"),
    m!("Design/Item", "Mullion", "style.addMullion"),
    m!("Design/Item", "Transom", "style.addTransom"),
    m!("Design/Item", "Separating rail", "style.separatingRail"),
    m!("Design/Item", "Bottom rail", "style.bottomRail"),
    m!("Design/Item/Other", "Change opening side", "style.changeOpeningSide"),
    m!("Design/Item/Other", "Threshold", "style.threshold"),
    m!("Design/Item/Other", "Pivot overlap", "style.pivotOverlap"),
    m!("Design/Item/Other", "Guide", "style.guide"),
    m!("Design/Item/Other", "Glazing bead", "style.glazingBead"),
    m!("Design/Item/Other", "Glass", "style.setGlass"),
    m!("Design/Item/Other", "Panel bead", "style.panelBead"),
    // FrameCraft's own (in `OWN`): the general forms the Mullion and Transom buttons are cases of,
    // and two leaves meeting with no mullion (the incumbent's two-sash casement macro, its central
    // profile chosen there).
    m!("Design/Item", SEP, ""),
    m!("Design/Item", "Split…", "style.split"),
    m!("Design/Item", "Merge", "style.merge"),
    m!("Design/Item", "Part size…", "style.setPartSize"),
    m!("Design/Item", "Leaves meeting…", "style.setMeeting"),
    m!("Design/Piece", "Define profiles", "style.defineProfiles"),
    m!("Design/Piece", "Piece correction", "style.pieceCorrection"),
    m!("Design/Piece", "Inspect", "style.inspect"),
    m!("Design/Piece", "Apply machining", "style.machining"),
    m!("Design/Piece/Other", "Delete machining", "style.deleteMachining"),
    m!("Design/Piece/Other", "Fixings definition", "style.fixings"),
    m!("Design/Piece/Other", "Modify contact", "style.contact"),
    m!("Design/Piece/Other", "Dummy pieces", "style.dummyPieces"),
    m!("Design/Piece/Other", "Shape", "style.shape"),
    m!("Design/Piece/Other", "Hot/Cold", "style.hotCold"),
    m!("Design/Management", "Define Multi-joint", "style.multiJoint"),
    m!("Design/Management", "Fittings/Kit", "style.fittings"),
    // FrameCraft's own (in `OWN`): the incumbent opens its 3D preview (a program of its own, when
    // the installation has it switched on) from the structure list, not from a ribbon.
    m!("Design/Section", "3D view", "view.3d"),
    m!("Design/Section", "Horizontal sections", "view.sectionsHorizontal"),
    m!("Design/Section", "Vertical sections", "view.sectionsVertical"),
    // The new estimate/job dialog of the Store in Job wizard.
    m!("Job/New", "New estimate/job", "file.new"),
    m!("Job/New", "Customer", "job.setCustomer"),
    m!("Job/New", "Site", "job.setSite"),
    // The job control panel, in the order of its buttons.
    m!("Job", "Modify general data", "job.set"),
    m!("Job", "Assign", "job.assign"),
    m!("Job", "Sort items", "position.move"),
    m!("Job", "Label", "job.label"),
    m!("Job", "Copy to…", "position.copyTo"),
    m!("Job", "CE doc.", "job.ceDoc"),
    m!("Job", "Calculate", "calc.calculate"),
    m!("Job", "Optimize", "calc.optimize"),
    m!("Job", "Estimate", "calc.estimate"),
    m!("Job", "Sheet", "print.styleSheets"),
    m!("Job", "Thermal T.", "calc.thermal"),
    m!("Job", "View", "print.preview"),
    m!("Job", "Print", "export.pdf"),
    m!("Job", "Export", "job.export"),
    m!("Job", "History", "job.history"),
    m!("Job", "Carts/trolleys", "job.carts"),
    m!("Job", "Change sizes", "style.resize"),
    m!("Job", "Change quantity", "position.set"),
    m!("Job", "Machining", "job.machining"),
    m!("Job", "Modify", "position.select"),
    m!("Job", "Delete", "position.delete"),
    m!("Job", "Copy", "position.duplicate"),
    m!("Job", "Insert in schedule", "job.schedule"),
    m!("Job", "Attachments", "job.attachments"),
    m!("Job", "Close", "file.close"),
    // FrameCraft's own (in `OWN`): the open jobs, an item's production times, and its kit groups,
    // optional kits, kits' optional fittings and hardware set on their own (the incumbent asks for
    // them in the Store in Job wizard).
    m!("Job", SEP, ""),
    m!("Job", "Open jobs", "file.list"),
    m!("Job", "Switch to job", "file.activate"),
    m!("Job", "Items", "position.list"),
    m!("Job", "Item details", "position.info"),
    m!("Job", "Production times…", "position.setTimes"),
    m!("Job", "Kit groups…", "position.swapKit"),
    m!("Job", "Optional kits…", "position.pickOptionalKit"),
    m!("Job", "Optional fittings…", "position.pickKit"),
    m!("Job", "Hardware set…", "position.setHardware"),
    m!("Job", "Item fittings", "position.kitChoices"),
    m!("Job", "Style details", "style.info"),
    m!("Job", "Calculate item", "calc.position"),
    m!("Job", "Apply estimate configuration", "job.applyEstimateConfig"),
    m!("Job", "Misc. expenses", "job.setExpenses"),
    // The bar optimizer panel.
    m!("Job/Optimizer", "Bar search", "calc.barSearch"),
    m!("Job/Optimizer", "Configuration", "job.setCutting"),
    // The print configuration checklist.
    m!("Job/Print", "Item list", "print.itemList"),
    m!("Job/Print", "Style drawings", "print.styleSheets"),
    m!("Job/Print", "Style drawings + sections", "print.styleSections"),
    m!("Job/Print", "Assembly diagrams", "print.assembly"),
    m!("Job/Print", "Sections", "print.sections"),
    m!("Job/Print", "Georgian bars", "print.georgianBars"),
    m!("Job/Print", "BOM per item", "print.materials"),
    m!("Job/Print", "Cutting list, not optimized", "print.cuttingList"),
    m!("Job/Print", "Glass list", "print.glassList"),
    m!("Job/Print", "Panel list", "print.panelList"),
    m!("Job/Print", "Fittings list", "print.fittingsList"),
    m!("Job/Print", "Bar optimization summary", "print.barSummary"),
    m!("Job/Print", "Optimized cutting list", "print.barPlan"),
    m!("Job/Print", "Bar assembly list", "print.barAssembly"),
    m!("Job/Print", "Machining list", "print.machiningList"),
    m!("Job/Print", "Bar length search result", "print.barSearch"),
    // FrameCraft's own (in `OWN`): a picture of one item.
    m!("Job/Print", SEP, ""),
    m!("Job/Print", "Item drawing as PNG…", "export.png"),
    m!("Job/Print", "Item 3D model as STL…", "export.stl"),
    // The thermal transmittance dialog.
    m!("Job/Thermal", "Print current item", "print.thermalItem"),
    m!("Job/Thermal", "Print whole job", "print.thermalJob"),
    m!("Job/Thermal", "Summary print", "print.thermalSummary"),
    // The estimate dialogs.
    m!("Estimate", "Estimate configuration", "job.setPricing"),
    m!("Estimate", "Zero-cost items", "calc.zeroCost"),
    m!("Estimate", "Alternatives", "calc.alternatives"),
    m!("Estimate", "Revision", "calc.revision"),
    m!("Estimate/Print", "Detailed estimate", "print.estimate"),
    m!("Estimate/Print", "Offer to customer", "print.offer"),
    // FrameCraft's own (in `OWN`): what the incumbent's offer program sets up in its own windows
    // (the company, the logo, the texts and the theme), kept in one form.
    m!("Estimate/Print", "Customer offer setup", "offer.setup"),
    m!("Estimate/Print", "Priced lists", "print.pricedLists"),
    m!("Estimate/Print", "Detailed lists", "print.detailedLists"),
    // The Database program.
    // FrameCraft's own (in `OWN`): the series a catalog's profiles belong to.
    m!("Database/Archives", "Series", "database.series"),
    m!("Database/Archives", "Profiles", "database.profiles"),
    m!("Database/Archives", "Fittings", "database.fittings"),
    m!("Database/Archives", "Glasses", "database.glasses"),
    m!("Database/Archives", "Panels", "database.panels"),
    m!("Database/Archives", "Colours", "database.colours"),
    m!("Database/Archives", "Surface treatments", "database.treatments"),
    m!("Database/Archives", "Kits", "database.kits"),
    m!("Database/Archives", "Estimate configurations", "database.estimateConfigs"),
    m!("Database/Archives", "Labour costs", "database.labour"),
    m!("Database/Archives", "Misc. expenses", "database.expenses"),
    m!("Database/Archives", "Profile thermal transmittance", "database.profileThermal"),
    m!("Database/Archives", "Glass thermal transmittance", "database.glassThermal"),
    m!("Database/Archives", "CE Certificates", "database.ceCertificates"),
    m!("Database/Job", "Status", "job.setStatus"),
    m!("Database/Tools", "CE Marking Setup", "ce.setup"),
    m!("Database/Tools", "Options", "app.options"),
    // FrameCraft's own (in `OWN`): catalogs are files it imports, switches between and writes.
    m!("Database/Catalogs", "Catalogs", "catalog.list"),
    m!("Database/Catalogs", "Catalog details", "catalog.info"),
    m!("Database/Catalogs", "Import catalog…", "catalog.import"),
    m!("Database/Catalogs", "Import profiles from DXF…", "catalog.importDxf"),
    m!("Database/Catalogs", "Use catalog", "catalog.use"),
    m!("Database/Catalogs", "Export catalog…", "catalog.export"),
    m!("Database/Catalogs", "Duplicate catalog", "catalog.duplicate"),
    m!("Database/Catalogs", "Add record", "catalog.addRecord"),
    m!("Database/Catalogs", "Edit record", "catalog.setRecord"),
    m!("Database/Catalogs", "Delete record", "catalog.deleteRecord"),
    m!("Database/Catalogs", "Undo catalog edit", "catalog.undo"),
    m!("Database/Catalogs", "Redo catalog edit", "catalog.redo"),
];

/// Where FrameCraft's interface names an item differently from the incumbent: (the mirror's
/// label, FrameCraft's). FrameCraft never shows the incumbent's product name. Each row is logged
/// in `docs/feature-names.md`.
const RENAMED: [(&str, &str); 1] = [("Start FP_PRO Database", "Profile database")];

impl MenuItem {
    /// The label FrameCraft's interface shows for this item.
    pub fn shown(&self) -> &'static str {
        RENAMED.iter().find(|(from, _)| *from == self.label).map_or(self.label, |(_, to)| *to)
    }
}

/// Items that are real commands (not separators).
pub fn items() -> impl Iterator<Item = &'static MenuItem> {
    MENU.iter().filter(|m| m.label != SEP)
}

/// Items of FrameCraft's own that the parity count leaves out.
const OWN: [&str; 41] = [
    "file.saveAs",
    "app.setLanguage",
    "app.checkForUpdates",
    "edit.undo",
    "edit.redo",
    "edit.repeat",
    "style.split",
    "style.merge",
    "style.setPartSize",
    "style.setMeeting",
    "file.list",
    "file.activate",
    "position.list",
    "position.info",
    "position.setTimes",
    "position.swapKit",
    "position.pickOptionalKit",
    "position.pickKit",
    "position.setHardware",
    "position.kitChoices",
    "style.info",
    "calc.position",
    "export.png",
    "export.stl",
    "view.3d",
    "catalog.list",
    "catalog.info",
    "catalog.import",
    "catalog.importDxf",
    "catalog.use",
    "catalog.export",
    "database.series",
    "catalog.duplicate",
    "catalog.undo",
    "catalog.redo",
    "catalog.addRecord",
    "catalog.setRecord",
    "catalog.deleteRecord",
    "job.applyEstimateConfig",
    "job.setExpenses",
    "offer.setup",
];

/// Whether `id` is one of FrameCraft's own items, which [`parity`] leaves out.
pub fn is_own(id: &str) -> bool {
    OWN.contains(&id)
}

/// Coverage: (implemented, total, missing ids), each id counted once. `extra` lists ids the UI
/// layer implements (`app.quit`).
pub fn parity(extra: &[&str]) -> (usize, usize, Vec<&'static str>) {
    let mut seen: Vec<&str> = Vec::new();
    let mut done = 0;
    let mut missing = Vec::new();
    for m in items().filter(|m| !is_own(m.id)) {
        if seen.contains(&m.id) {
            continue;
        }
        seen.push(m.id);
        if crate::find_command(m.id).is_some() || extra.contains(&m.id) {
            done += 1;
        } else {
            missing.push(m.id);
        }
    }
    (done, seen.len(), missing)
}

/// Default shortcuts. Notation: modifiers then the key, joined by `+`; `Cmd` is ⌘ on macOS and
/// Ctrl elsewhere. Keys: letters, digits, `Delete`, `F1`…`F12`.
static SHORTCUTS: &[(&str, &str)] = &[
    ("file.new", "Cmd+N"),
    ("file.open", "Cmd+O"),
    ("file.save", "Cmd+S"),
    ("file.saveAs", "Shift+Cmd+S"),
    ("export.pdf", "Cmd+P"),
    ("edit.undo", "Cmd+Z"),
    ("edit.redo", "Cmd+Y"),
    ("edit.repeat", "F4"),
    ("position.add", "Cmd+I"),
    ("position.duplicate", "Cmd+D"),
    ("position.delete", "Delete"),
    ("calc.calculate", "F9"),
    ("app.quit", "Cmd+Q"),
];

/// The default shortcut for a command id.
pub fn shortcut(id: &str) -> Option<&'static str> {
    SHORTCUTS.iter().find(|(i, _)| *i == id).map(|(_, k)| *k)
}

/// Every default shortcut, (command id, keys).
pub fn shortcuts() -> &'static [(&'static str, &'static str)] {
    SHORTCUTS
}
