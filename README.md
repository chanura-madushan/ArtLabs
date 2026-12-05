# ArtLabs

A collection of small, fast desktop apps written in Rust.
Each app lives in its own folder with its own `Cargo.toml`, README and build.

| App | What it is | Folder |
|---|---|---|
| **CODELabs** | Lightweight Python & Java code editor: run, error highlighting, themes | [`CODELabs/`](CODELabs) |

## Adding a new app
1. Create a new folder at the repo root (for example `MyApp/`) with its own `Cargo.toml`.
2. Add a row to the table above.
3. Copy `.github/workflows/codelabs.yml` to `myapp.yml` and change the folder name inside it.