# FrameCraft

FrameCraft is open-source software for window and door fabricators, written in Rust. You draw
a window or door, put it in a customer's job, and FrameCraft works out what it takes to build:
every profile bar with its cut length and angles, the glass panes, the hardware, the weight and the
cost. It also nests the cuts into stock bars and prints the job sheets. It is a clean-room
reimplementation of that workflow as Emmegisoft's FP PRO 9.x offers it. Its code, architecture
and conventions follow [FigCraft](https://github.com/storytold/figcraft).

**Stage: pre-alpha.** The first vertical slice works end to end on FrameCraft's own synthetic
**Demo 70** series. Real supplier data is the next step. See [`ROADMAP.md`](ROADMAP.md) for where
it stands and [`docs/gaps.md`](docs/gaps.md) for what is missing.

## What works today

- **Catalogs.** The bundled Demo 70 casement series: profiles, glass, accessory kits, colours and
  prices, all invented. Supplier `.fpz` profile archives import profile codes, descriptions, roles,
  face and depth, bar lengths, weights and section drawings. Prices, accessories and glass are not
  imported yet.
- **Style designer.** A rectangular frame split by mullions and transoms into lights. Each light is
  fixed, a side-hung casement (left or right, inward or outward), tilt-turn, hopper or awning.
  Lights can be merged, resized and given glass. Everything has undo and redo.
- **Jobs.** Customer, site, pricing and cutting settings, status, and items with quantities and
  production times. A job is one `.framecraft` file.
- **Calculation (F9).** Members and cut lengths with mitre or butt angles, glass sizes, accessory
  kits by rule, weights, Uw by the area method, and the cost from material through margins to
  the selling price.
- **Bar optimisation.** Best-fit decreasing over stock bars, with kerf, head and end trim and a
  minimum reusable offcut, to hundredths of a millimetre.
- **Printouts.** A4 PDF: style sheets with dimensioned drawings, materials, the cutting list, the
  bar plan and the estimate. Each item's elevation also exports as a PNG.
- **Desktop app.** A ribbon window with the job tree on the left, the drawing in the middle,
  properties on the right and the cutting, glass, accessory, bar and cost tables below. Light and
  dark themes.
- **Automation.** Every action is an engine command. The CLI, scripts and a localhost JSON-lines
  control channel all run the same commands an agent or a test would, and file access can be
  confined to chosen folders.

## Build and run

FrameCraft needs Rust 1.95 or newer.

```sh
cargo run -p framecraft                                   # the desktop app
cargo run -p framecraft -- --control 7777 job.framecraft  # with the control channel on port 7777
cargo run -p framecraft-cli -- info job.framecraft        # a job's summary, without a window
cargo run -p framecraft-cli -- export job.framecraft --pdf job.pdf
cargo xtask ci                                            # every check CI runs
```

- [`docs/cli.md`](docs/cli.md): the command line.
- [`docs/control-protocol.md`](docs/control-protocol.md): driving the app over the control channel.
- [`docs/architecture.md`](docs/architecture.md): how the crates fit together.
- [`AGENTS.md`](AGENTS.md): the house rules, for people and agents alike.

## Platforms

FrameCraft targets Windows, Linux and macOS. So far it has been built and run only on Windows 11.
The core crates also build for `wasm32-unknown-unknown`, and CI checks that.

## Clean room

FrameCraft's behaviour comes from FP PRO's published English user manuals, including the
screenshots printed in them. The program itself is not run: its licence agreement forbids using it
to develop or test software with the same function. Nothing inside its installation, binaries,
databases or network traffic is read. No
manual text, icon, image, symbol library or supplier drawing is in this repository. The demo
content is invented. Supplier catalogs are read as interchange data and are never committed. FP PRO
and Emmegisoft are named here only to say what FrameCraft is compatible with. FrameCraft is not
affiliated with or endorsed by either.

## Licence

MIT OR Apache-2.0, at your option. See [`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE),
[`NOTICE`](NOTICE) and [`ATTRIBUTION.md`](ATTRIBUTION.md).
