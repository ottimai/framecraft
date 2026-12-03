# Releases

Every release is a tag `v<version>` on a commit of `main`, and every such tag becomes a GitHub
release of FrameCraft for Windows x64. The workflow
[`release-windows.yml`](../.github/workflows/release-windows.yml) builds it and publishes it.

## What a release carries

| File | What it is |
|---|---|
| `framecraft-<version>-windows-x64.zip` | The package. It unzips into one folder holding the desktop app (`framecraft.exe`), the command line (`framecraft-cli.exe`), the read-me, the changelog and the licences |
| `framecraft-windows-x64.exe` | The desktop app alone, the file Application ▸ Check for updates… installs ([updates](updates.md)) |
| `<file>.sha256` | The SHA-256 of each file, written as `sha256sum` writes it |

The executables are 64-bit, unsigned, and link the C runtime in, so nothing has to be installed
first. Windows SmartScreen may warn about an unsigned download. The demo catalog is built in.

The release's notes are the changelog's section for the version (`## [X.Y.Z] - date` in
[`CHANGELOG.md`](../CHANGELOG.md)). The release with the highest version is marked latest, and
that is the one Check for updates offers. A version with a pre-release part (`1.0.0-rc.1`) is
published as a pre-release.

## Making one

1. On the branch of the pull request, run `cargo xtask version set X.Y.Z` and add the section
   `## [X.Y.Z] - date` to `CHANGELOG.md`. Commit both as "Release X.Y.Z".
2. Merge the pull request into `main` with a merge commit.
3. Tag the merge commit and push the tag:

   ```sh
   git tag -a vX.Y.Z <merge commit> -m "FrameCraft X.Y.Z"
   git push origin vX.Y.Z
   ```

The tag's push starts the workflow. If it does not start, run it by hand
(`gh workflow run release-windows.yml -f tag=vX.Y.Z`). A run without `tag` releases every tag of
`main` above the highest version released. The workflow also does that once a day, so a tag whose
push started nothing is still released.

## What is refused

- A tag that is not `v<the version in its Cargo.toml>`: its executables would report another
  version, and Check for updates would offer it again and again.
- A tag on a commit that `main` does not contain: every release is code `main` has.
- A file a release already has: it is never replaced, because people may have installed it.
  Raise the version for a new release. A release made by hand before the workflow existed
  (v0.2.0) gets the package it lacks from a manual run with its `tag`.

A tag whose build or tests fail gets no release, and its run fails. The daily run tries it again
until a higher version is released; after that only a manual run with `tag` does.
