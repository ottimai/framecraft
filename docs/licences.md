# Dependency licences

Craft's house rules (`AGENTS.md`) allow a dependency when every identifier in its licence
expression is on the allowlist there. The allowlist itself is kept in `storytold/craft-contrib`,
not in this repository. This file records the exceptions FrameCraft's maintainer approved, and why
each is needed.

| Crate | Licence | Brought in by | Why | Approved |
|---|---|---|---|---|
| `clipboard-win` | BSL-1.0 | eframe's `clipboard` feature → egui-winit → arboard, on Windows only | The system clipboard on Windows: text copied in other programs pastes into FrameCraft's fields (an API key from a browser, a customer's address), and text copied in FrameCraft reaches other programs | 2026-12-04 |
| `error-code` | BSL-1.0 | `clipboard-win`, on Windows only | The same | 2026-12-04 |

The Boost Software License 1.0 is permissive and OSI-approved. It asks for its notice in copies of
the source, not in compiled programs.
