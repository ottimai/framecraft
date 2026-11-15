use framecraft_engine::catalog::{MENU, MenuItem, SEP};

use super::*;

static SAMPLE: &[MenuItem] = &[
    MenuItem { menu: "Application", label: "Open…", id: "file.open" },
    MenuItem { menu: "Application", label: SEP, id: "" },
    MenuItem { menu: "Application/Options", label: "Units", id: "app.units" },
    MenuItem { menu: "Home/Style", label: "New", id: "position.add" },
    MenuItem { menu: "Home/Style", label: SEP, id: "" },
    MenuItem { menu: "Home/Style/More", label: "Wizard", id: "position.wizard" },
    MenuItem { menu: "Home/Tools", label: "Check", id: "job.check" },
    MenuItem { menu: "Job", label: "Modify", id: "job.set" },
    MenuItem { menu: "Home/Style/More", label: "Copy", id: "position.copy" },
];

#[test]
fn build_lays_out_tabs_panels_and_dropdowns_in_order() {
    let r = build(SAMPLE);
    assert_eq!(r.tabs.iter().map(|t| t.name).collect::<Vec<_>>(), ["Home", "Job"]);
    let home = r.tab("Home").unwrap();
    assert_eq!(home.panels.iter().map(|p| p.name).collect::<Vec<_>>(), ["Style", "Tools"]);
    let style = &home.panels[0].entries;
    assert!(matches!(style[0], Entry::Item(m) if m.id == "position.add"));
    assert!(matches!(style[1], Entry::Sep));
    match &style[2] {
        Entry::Group { name, entries } => {
            assert_eq!(*name, "More");
            let ids: Vec<_> = entries.iter().filter_map(|e| if let Entry::Item(m) = e { Some(m.id) } else { None }).collect();
            assert_eq!(ids, ["position.wizard", "position.copy"], "a dropdown gathers its items wherever they sit");
        }
        other => panic!("{other:?}"),
    }
    // A top-level item without a panel gets a panel named after its tab.
    assert_eq!(r.tab("Job").unwrap().panels[0].name, "Job");
    assert!(r.tab("Nope").is_none());
}

#[test]
fn the_application_menu_keeps_its_submenus() {
    let r = build(SAMPLE);
    assert!(matches!(r.app[0], Entry::Item(m) if m.id == "file.open"));
    assert!(matches!(r.app[1], Entry::Sep));
    assert!(matches!(&r.app[2], Entry::Group { name: "Options", entries } if entries.len() == 1));
}

#[test]
fn items_lists_every_item_once_per_place() {
    let r = build(SAMPLE);
    let ids: Vec<_> = r.items().iter().map(|m| m.id).collect();
    assert_eq!(ids, ["file.open", "app.units", "position.add", "position.wizard", "position.copy", "job.check", "job.set"]);
}

#[test]
fn junk_menu_paths_never_panic() {
    static JUNK: &[MenuItem] = &[
        MenuItem { menu: "", label: "Empty", id: "a" },
        MenuItem { menu: "/", label: "Slash", id: "b" },
        MenuItem { menu: "A/B/C/D/E", label: "Deep", id: "c" },
        MenuItem { menu: "Application/", label: SEP, id: "" },
    ];
    let r = build(JUNK);
    assert_eq!(r.items().len(), 3);
}

/// The real ribbon holds every menu-mirror item that is not a separator.
#[test]
fn the_ribbon_shows_the_whole_menu_mirror() {
    let r = ribbon();
    let items = MENU.iter().filter(|m| m.label != SEP).count();
    assert_eq!(r.items().len(), items);
    assert_eq!(r.tabs.first().map(|t| t.name), Some("Home"));
    for t in &r.tabs {
        assert!(!t.panels.is_empty(), "{} has no panels", t.name);
    }
}

#[test]
fn place_finds_the_first_home_of_an_item() {
    assert_eq!(place("file.open").as_deref(), Some(APP_MENU));
    assert_eq!(place("job.info").as_deref(), Some("Home/Management"));
    assert_eq!(place("position.nope"), None);
}
