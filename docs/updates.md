# Updates

Application ▸ **Check for updates…** (`app.checkForUpdates`, FrameCraft's own) looks for a newer
FrameCraft and installs it. The incumbent has no such command; it is updated by its installer.

## What it does

1. It reads the latest release of the update source. By default that is the latest published
   GitHub release of FrameCraft's repository (`/releases/latest`, which never names a draft or a
   pre-release). A release is newer when its tag (`v0.2.0`) is a higher
   [semantic version](https://semver.org) than the running one.
2. The window shows the release's name and notes. On Windows it offers **Download and install**
   for the release's `framecraft-windows-x64.exe`. Elsewhere, or when the release carries no
   executable, it only shows the release page's address.
3. The download goes beside the running executable (`<exe>.download`). It is accepted only when
   its SHA-256 matches the one GitHub recorded when the file was uploaded (or the release's
   `framecraft-windows-x64.exe.sha256` file), its size matches, and it starts with `MZ`. Without a
   recorded checksum nothing is installed.
4. The running executable is renamed to `<exe>.old` and the download takes its name. If that
   fails, the old executable gets its name back. Windows lets a running executable be renamed but
   not deleted, so the `.old` file is removed at the next start.
5. **Restart now** closes the window (asking about unsaved changes first, as Exit does) and starts
   the new executable with the same language, automation roots and jobs. The control port is not
   passed on. **Later** leaves the new version for the next start.

A copy built from source (one inside a Cargo `target` folder) is never replaced: build the new
version instead. The browser build does not update itself.

## Network

Requests go through the system's `curl`, run as a separate process, so FrameCraft links no
networking code. Windows 10 and later ship it as `%SystemRoot%\System32\curl.exe`, and that path
is the one run. Only `https` is allowed, redirects included. No console window opens.

## Settings

| Where | What |
|---|---|
| `FRAMECRAFT_UPDATE_SOURCE` (environment) | The update source for this run: `owner/repo`, or an `https://` address that answers like GitHub's "latest release" (a mirror) |
| `update_source` in `settings.toml` | The same, kept between runs. Edited in the file only |
| `FRAMECRAFT_UPDATE_TOKEN` (environment) | A GitHub token for a private repository. It is written to curl's standard input, never its command line, and sent only to `api.github.com` |
| `FRAMECRAFT_UPDATE_REPO` (at build time) | The default repository a build checks |

The environment beats the settings file, which beats the build's default.

## Driving it

`ui.menu.invoke {"id": "app.checkForUpdates"}` opens the window and starts the check.
`ui.inspect` reports `updates`, with these fields:

- `phase`: `checking`, `upToDate`, `available`, `downloading`, `installed`, `failed` or
  `unavailable`.
- `version`, plus `latest`, `asset`, `received`, `total`, `installed` and `error` where they apply.

`ui.set {"updateAction": …}` presses one of the window's buttons ([control protocol](control-protocol.md)).
`engine.execute app.checkForUpdates` only reports the running version: programmatic calls never
open the window.
