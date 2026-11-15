//! The command line, as clap types. Values are parsed into their types here, so a bad one is a
//! usage error naming its flag (exit 2) before any work starts. A flag a subcommand doesn't take
//! is a usage error, and so is one given twice, except the automation roots and `--printout`,
//! which repeat. After `--` every argument is a positional.

use std::ffi::OsString;

use clap::{ArgGroup, Args, CommandFactory, FromArgMatches, Parser, Subcommand};

/// FrameCraft without a window
///
/// Jobs are .framecraft files (a job and the catalog its items use), as the desktop app saves them.
#[derive(Parser)]
#[command(name = "framecraft-cli", bin_name = "framecraft-cli", version, arg_required_else_help = true, after_help = "See docs/cli.md.")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    Info(InfoArgs),
    Export(ExportArgs),
    Run(RunArgs),
    Commands(CommandsArgs),
    Catalog(CatalogArgs),
}

/// The catalog library: the catalogs the desktop app lists besides the bundled demo
#[derive(Args)]
pub struct CatalogArgs {
    #[command(subcommand)]
    pub command: CatalogCommand,
}

#[derive(Subcommand)]
pub enum CatalogCommand {
    Import(ImportArgs),
    List(ListArgs),
}

/// Import supplier archives (.fpz) or catalogs (.toml) into the library, one JSON line per file
///
/// Each file's catalog id is its file name in lower case (`SUPPLIER_2024.fpz` → `supplier-2024`). A file
/// imported before under that id and unchanged since is skipped. A file that fails is reported
/// and the others go on; the exit code is 1 when any failed.
#[derive(Args)]
pub struct ImportArgs {
    /// The files to import
    #[arg(value_name = "FILE.fpz", required = true)]
    pub files: Vec<String>,
    /// The library folder (default: FRAMECRAFT_LIBRARY, else the user's data folder)
    #[arg(long, value_name = "DIR")]
    pub library: Option<String>,
    #[command(flatten)]
    pub roots: RootArgs,
}

/// List the library's catalogs
#[derive(Args)]
pub struct ListArgs {
    /// The library folder (default: FRAMECRAFT_LIBRARY, else the user's data folder)
    #[arg(long, value_name = "DIR")]
    pub library: Option<String>,
    /// Print JSON
    #[arg(long)]
    pub json: bool,
}

/// The folders a subcommand may touch. Without either flag it reads and writes as the user who
/// started it; with one, reads are allowed only inside a read or write root and writes only
/// inside a write root, so a read root alone denies writing altogether.
#[derive(Args)]
pub struct RootArgs {
    /// Confine file access: a folder that may be read (repeatable; it must exist)
    #[arg(long, value_name = "DIR")]
    pub automation_read_root: Vec<String>,
    /// Confine file access: a folder that may be read and written (repeatable; it must exist)
    #[arg(long, value_name = "DIR")]
    pub automation_write_root: Vec<String>,
}

/// The job's code, customer, status and catalog, and its items with their sizes
#[derive(Args)]
pub struct InfoArgs {
    /// The job to read
    #[arg(value_name = "JOB.framecraft")]
    pub file: String,
    /// Print JSON
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub roots: RootArgs,
}

/// Print the job's printouts to a PDF, or draw one item's elevation as a PNG
#[derive(Args)]
#[command(group(ArgGroup::new("output").required(true).multiple(true).args(["pdf", "png"])))]
pub struct ExportArgs {
    /// The job to read
    #[arg(value_name = "JOB.framecraft")]
    pub file: String,
    /// Write the printouts to this PDF
    #[arg(long, value_name = "OUT.pdf")]
    pub pdf: Option<String>,
    /// Only these printouts, in this order (repeatable or comma-separated): style-sheets,
    /// materials, cutting-list, bar-plan, estimate. Default: all
    #[arg(long = "printout", value_name = "ID", value_delimiter = ',', requires = "pdf")]
    pub printouts: Vec<String>,
    /// The printouts' language: en (default) or it. Labels, numbers, money and dates follow it;
    /// catalog text prints as written
    #[arg(long, value_name = "CODE", requires = "pdf")]
    pub lang: Option<String>,
    /// Draw an item's elevation to this PNG
    #[arg(long, value_name = "OUT.png")]
    pub png: Option<String>,
    /// The item to draw, by id (default: the first)
    #[arg(long, value_name = "ID", requires = "png")]
    pub position: Option<u64>,
    /// The picture's width in pixels, from 16 (default 800)
    #[arg(long, value_name = "PX", requires = "png")]
    pub width: Option<u32>,
    /// The picture's height in pixels, from 16 (default 800)
    #[arg(long, value_name = "PX", requires = "png")]
    pub height: Option<u32>,
    /// Draw at this scale, from 0.1 to 8 (default 1): 2 or 2x
    #[arg(long, value_name = "N", value_parser = scale, requires = "png", allow_negative_numbers = true)]
    pub scale: Option<f64>,
    /// Leave the dimension lines out of the picture
    #[arg(long, requires = "png")]
    pub no_dimensions: bool,
    #[command(flatten)]
    pub roots: RootArgs,
}

/// Run a script of commands in a headless session, one JSON result line per step
///
/// The script is a JSON array (or JSON lines) of {"command": id, "params": {...}, "as"?: name},
/// run as one all-or-nothing undo step. `{"$step": n}` and `{"$ref": name}` in a step's params
/// stand for an earlier step's result.
#[derive(Args)]
pub struct RunArgs {
    /// The script to run
    #[arg(value_name = "SCRIPT.json|SCRIPT.jsonl")]
    pub script: String,
    /// Open this job first instead of a new one
    #[arg(long = "in", value_name = "JOB.framecraft")]
    pub input: Option<String>,
    /// Save the job here afterwards
    #[arg(long, value_name = "JOB.framecraft")]
    pub out: Option<String>,
    #[command(flatten)]
    pub roots: RootArgs,
}

/// List every command with its label, shortcut, undoable flag (*) and parameters
#[derive(Args)]
pub struct CommandsArgs {
    /// Print JSON
    #[arg(long)]
    pub json: bool,
    /// Only the commands whose id, label or parameters contain this text
    #[arg(long, value_name = "TEXT")]
    pub filter: Option<String>,
}

fn scale(s: &str) -> Result<f64, String> {
    s.trim_end_matches('x')
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && (0.1..=8.0).contains(v))
        .ok_or_else(|| "expected a number from 0.1 to 8, like 2 or 2x".to_string())
}

/// Parse the command line (`args[0]` is the program). `--help` after an error elsewhere on the
/// line still shows the help of the subcommand it follows.
pub fn parse(args: Vec<OsString>) -> Result<Cli, clap::Error> {
    let mut cmd = Cli::command();
    match cmd.try_get_matches_from_mut(&args) {
        Ok(matches) => Cli::from_arg_matches(&matches),
        Err(e) => match args.iter().skip(1).take_while(|a| *a != "--").find(|a| *a == "--help" || *a == "-h") {
            Some(flag) => {
                let help: Vec<OsString> = subcommand_path(&cmd, &args).into_iter().chain([flag.clone()]).collect();
                Err(cmd.try_get_matches_from_mut(help).err().unwrap_or(e))
            }
            None => Err(e),
        },
    }
}

/// The program name and the subcommands `args` names: at each level, the first argument that
/// isn't a flag, while it names a subcommand.
fn subcommand_path(cmd: &clap::Command, args: &[OsString]) -> Vec<OsString> {
    let mut path: Vec<OsString> = args.first().cloned().into_iter().collect();
    let mut at = cmd;
    let mut rest = args.iter().skip(1).filter(|a| !a.to_string_lossy().starts_with('-'));
    while let Some(sub) = rest.next().and_then(|a| a.to_str()).and_then(|name| at.find_subcommand(name)) {
        path.push(sub.get_name().into());
        at = sub;
    }
    path
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
