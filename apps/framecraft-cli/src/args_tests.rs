use clap::CommandFactory;
use clap::error::ErrorKind;

use super::{Cli, Command, parse};

fn try_parse(args: &[&str]) -> Result<Cli, clap::Error> {
    parse(std::iter::once("framecraft-cli").chain(args.iter().copied()).map(Into::into).collect())
}

fn ok(args: &[&str]) -> Command {
    match try_parse(args) {
        Ok(cli) => cli.command,
        Err(e) => panic!("{args:?}: {e}"),
    }
}

fn kind(args: &[&str]) -> ErrorKind {
    match try_parse(args) {
        Ok(_) => panic!("{args:?} parsed"),
        Err(e) => e.kind(),
    }
}

#[test]
fn the_definition_is_consistent() {
    Cli::command().debug_assert();
}

#[test]
fn info_and_the_roots() {
    let Command::Info(a) = ok(&["info", "a.framecraft", "--json", "--automation-read-root", "in", "--automation-read-root=more"]) else {
        panic!("info")
    };
    assert_eq!(a.file, "a.framecraft");
    assert!(a.json);
    assert_eq!(a.roots.automation_read_root, ["in", "more"]);
    assert!(a.roots.automation_write_root.is_empty());
    let Command::Info(a) = ok(&["info", "--json", "--", "--odd.framecraft"]) else { panic!("info") };
    assert_eq!(a.file, "--odd.framecraft");
}

#[test]
fn export_takes_a_pdf_a_png_or_both() {
    let Command::Export(a) = ok(&["export", "j.framecraft", "--pdf", "j.pdf", "--printout", "cutting-list,bar-plan", "--printout=estimate"]) else {
        panic!("export")
    };
    assert_eq!(a.pdf.as_deref(), Some("j.pdf"));
    assert_eq!(a.printouts, ["cutting-list", "bar-plan", "estimate"]);
    assert!(a.png.is_none());
    let Command::Export(a) = ok(&[
        "export",
        "j.framecraft",
        "--png",
        "w.png",
        "--position",
        "3",
        "--width",
        "1200",
        "--height",
        "900",
        "--scale",
        "2x",
        "--no-dimensions",
    ]) else {
        panic!("export")
    };
    assert_eq!(a.png.as_deref(), Some("w.png"));
    assert_eq!((a.position, a.width, a.height, a.scale), (Some(3), Some(1200), Some(900), Some(2.0)));
    assert!(a.no_dimensions);
    let Command::Export(a) = ok(&["export", "j.framecraft", "--pdf", "j.pdf", "--png", "w.png"]) else { panic!("export") };
    assert!(a.pdf.is_some() && a.png.is_some());
}

#[test]
fn bad_exports_are_usage_errors() {
    assert_eq!(kind(&["export", "j.framecraft"]), ErrorKind::MissingRequiredArgument);
    assert_eq!(kind(&["export", "j.framecraft", "--pdf", "a.pdf", "--pdf", "b.pdf"]), ErrorKind::ArgumentConflict);
    // Picture options without a picture, printouts without a PDF.
    assert_eq!(kind(&["export", "j.framecraft", "--pdf", "a.pdf", "--width", "100"]), ErrorKind::MissingRequiredArgument);
    assert_eq!(kind(&["export", "j.framecraft", "--png", "a.png", "--printout", "estimate"]), ErrorKind::MissingRequiredArgument);
    for bad in ["0", "-1", "9", "NaN", "inf", "two"] {
        assert_eq!(kind(&["export", "j.framecraft", "--png", "a.png", "--scale", bad]), ErrorKind::ValueValidation, "{bad}");
    }
    assert_eq!(kind(&["export", "j.framecraft", "--png", "a.png", "--width", "wide"]), ErrorKind::ValueValidation);
    assert_eq!(kind(&["export", "j.framecraft", "--png"]), ErrorKind::InvalidValue);
    assert_eq!(kind(&["export", "j.framecraft", "--png", "a.png", "--position", "first"]), ErrorKind::ValueValidation);
}

#[test]
fn run_and_commands() {
    let Command::Run(a) = ok(&["run", "s.jsonl", "--in", "a.framecraft", "--out", "b.framecraft", "--automation-write-root", "."]) else {
        panic!("run")
    };
    assert_eq!((a.script.as_str(), a.input.as_deref(), a.out.as_deref()), ("s.jsonl", Some("a.framecraft"), Some("b.framecraft")));
    assert_eq!(a.roots.automation_write_root, ["."]);
    let Command::Commands(a) = ok(&["commands", "--json", "--filter", "style"]) else { panic!("commands") };
    assert!(a.json);
    assert_eq!(a.filter.as_deref(), Some("style"));
}

#[test]
fn unknown_flags_and_subcommands_are_refused() {
    assert_eq!(kind(&["info", "a.framecraft", "--pdf", "x.pdf"]), ErrorKind::UnknownArgument);
    assert_eq!(kind(&["render", "a.framecraft"]), ErrorKind::InvalidSubcommand);
    assert_eq!(kind(&[]), ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand);
    for args in [&["info"][..], &["export", "j.framecraft"], &["render"], &["commands", "--filter"]] {
        assert_eq!(try_parse(args).err().map(|e| e.exit_code()), Some(2), "{args:?}");
    }
}

#[test]
fn help_follows_the_subcommand_even_after_an_error() {
    assert_eq!(kind(&["export", "--bogus", "--help"]), ErrorKind::DisplayHelp);
    let e = try_parse(&["export", "--bogus", "--help"]).err().unwrap().to_string();
    assert!(e.contains("--printout"), "{e}");
    assert_eq!(kind(&["--version"]), ErrorKind::DisplayVersion);
}

#[test]
fn export_takes_a_printout_language_with_a_pdf_only() {
    let Command::Export(a) = ok(&["export", "j.framecraft", "--pdf", "j.pdf", "--lang", "it"]) else { panic!("export") };
    assert_eq!(a.lang.as_deref(), Some("it"));
    assert_eq!(kind(&["export", "j.framecraft", "--png", "j.png", "--lang", "it"]), ErrorKind::MissingRequiredArgument);
}
