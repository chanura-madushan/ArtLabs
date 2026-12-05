# CODELabs v0.2 - lightweight Python & Java code editor (Rust)

One small executable (~4-6 MB), no installer. Keep the `registry` folder next to `windows/` or `linux/`.

## Run
- Windows: `windows/CODELabs.exe`      - Linux: `chmod +x linux/codelabs && ./linux/codelabs`

## New in v0.2
1. **Undo/Redo** (Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z) with its own history, grouped by typing bursts.
2. **Hot exit**: open tabs, unsaved edits and the opened folder are restored after a restart or crash
   (auto-saved every 2 s to your config folder; your real files are only written when you press Save).
3. **Faster on big files**: highlighting is cached. Files > 150 KB lose colours/error checks; files > 300 KB open
   in a light read-only viewer (egui's text box re-lays-out the whole file on every key, so editing huge files would be slow).
4. **Output in its own window**: View -> "Pop out output window" (or the button in the Output panel). Drag it next to
   the editor. Program input (stdin) works there too. Closing it docks it back.
5. **Error highlighting**
   - Python: checked with your own Python's compiler while you type (red underline, red line number, message in PROBLEMS).
   - Java: checked with `javac` if installed (JDK). Without it, only unbalanced brackets/strings are flagged.
   - After running, a crash (e.g. ZeroDivisionError, Java exception) is marked on the exact line.
   - Click an item in the PROBLEMS tab to jump to it.
6. **Plugins tab** (top menu "Plugins"): preview and switch themes, download more, remove them.
   14 themes: Dark+, Light+, Monokai, Solarized Dark (built in) + Dracula, Nord, One Dark, Gruvbox Dark,
   Solarized Light, GitHub Light, Tokyo Night, Catppuccin Mocha, Ayu Dark, Night Owl (in `registry/`).

## Themes / the registry
A theme is a small text file (`name=`, `bg=#rrggbb`, `keyword=#...`; see any file in `registry/`).
"Download themes" reads a registry `index.txt` (one line per theme: `id|Name|Description|file-or-url`).
By default it uses the `registry/` folder shipped here. To get *online* downloads, put the `registry` folder in a
GitHub repo and paste the raw URL of `index.txt` into the Plugins tab, e.g.
`https://raw.githubusercontent.com/<you>/<repo>/main/registry/index.txt`.
Downloads use the system `curl` (included in Windows 10/11 and most Linux), so no networking code is built in.
You can also install any single `.theme` from a URL or file path. Themes are colours only - no code is ever run.
Your installed themes live in `%APPDATA%\CODELabs\themes` (Linux: `~/.config/CODELabs/themes`).

## Other features
Tabs, folder explorer, line numbers, Python + Java colours, auto-indent, Find (Ctrl+F, F3), Run (F5) / Stop (Shift+F5)
with live output and stdin, pip install / list from the Python menu, venv auto-detection (.venv / venv / env),
Settings for interpreter paths and font size.

## Shortcuts
Ctrl+N new | Ctrl+O open | Ctrl+Shift+O folder | Ctrl+S save | Ctrl+Shift+S save as | Ctrl+W close tab
Ctrl+F find | F3 / Shift+F3 next/prev | F5 run | Shift+F5 stop | Ctrl+Z / Ctrl+Y undo / redo | Ctrl +/- zoom

## Build from source
Install Rust 1.85+ (https://rustup.rs), then in `source/`:  `cargo build --release`
`source/.github/workflows/build.yml` builds Windows/Linux/macOS binaries automatically on GitHub.

## Honest notes
- The Windows .exe was cross-compiled on Linux. It links only normal Windows system DLLs, but it has NOT been run
  on a real Windows machine (the Linux build was run and tested). If it fails, build from source or use the GitHub workflow.
- Windows SmartScreen may warn because the exe is unsigned.
- Java: single-file programs only. Error checking needs a JDK (`javac`) on PATH or next to the Java path in Settings.
