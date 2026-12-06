# CODELabs

A small, fast code editor written in Rust with [egui](https://github.com/emilk/egui). One native executable,
no installer, no runtime. **v0.3 supports 18 languages**: syntax colours, one-key run (F5), live error marks
and a new-file template for each.

| Language | Run (F5) uses | Error marks come from | Needs installed |
|---|---|---|---|
| Python | `python -u file` (auto-detects `.venv`) | Python's compiler | Python 3 |
| JavaScript | `node file.js` | `node --check` | Node.js |
| TypeScript | `node file.ts` (type stripping) | Node's TS parser | Node.js 22.18+ |
| SQL | SQLite via Python (in-memory DB, result tables) | SQLite | Python 3 |
| Java | `java File.java` | `javac` | JDK 11+ |
| HTML | opens in your browser | built-in tag matcher | a browser |
| C | `gcc` then run | `gcc -fsyntax-only` | gcc |
| C++ | `g++ -std=c++17` then run | `g++ -fsyntax-only` | g++ |
| C# | `dotnet run file.cs` | brackets/strings only | .NET SDK 10+ |
| PHP | `php file.php` | `php -l` | PHP |
| Swift | `swift file.swift` | `swiftc -parse` | Swift |
| Kotlin | `kotlinc` then `java -jar` | brackets/strings only | kotlinc + JDK |
| Go | `go run file.go` | `gofmt -e` | Go |
| Rust | `rustc` then run (`cargo run` inside a Cargo project's `src/`) | `rustc --emit=metadata` | Rust |
| Scala | `scala run file.scala` | brackets/strings only | Scala 3 / Scala CLI |
| Dart | `dart run file.dart` | brackets/strings only | Dart SDK |
| R | `Rscript file.R` | R's parser | R |
| Ruby | `ruby file.rb` | `ruby -c` | Ruby |

CODELabs uses **your own** installed tools, so every library you have installed works. If a tool is missing, the
editor still colours the code, runs a basic bracket/string check, and tells you what to install.
Every run command can be changed in *File > Settings > Run commands* (placeholders: `{file} {path} {name} {dir} {out} {exe} {python} {java}`).

## Features
- Tabs, folder explorer, line numbers, auto-indent, Find (Ctrl+F), own undo/redo
- Run with **F5**, stop with Shift+F5: live output, input (stdin) box, compile-then-run for C / C++ / Rust / Kotlin
- **Error marks**: red underline + red line number + PROBLEMS tab (click to jump); crashes are marked on the failing line
- Output can be **popped out** into its own window (View menu)
- **Hot exit**: tabs and unsaved edits survive a restart or crash
- **Plugins tab**: switch / download colour themes (14 included; themes are plain data files, no code is run)
- Language picker in the status bar (bottom right) for any file; *File > New file* lists all languages
- Stays light: highlighting is cached; files > 150 KB lose colours, files > 300 KB open in a read-only viewer
- Python: pip install / list from the Python menu

## Build
Needs Rust 1.85 or newer ([rustup.rs](https://rustup.rs)).

```sh
cargo run --release
cargo test        # unit tests + runs the checker over every file in samples/ (skips tools you do not have)
```

Linux also needs: `libx11-dev libxkbcommon-dev libgl1-mesa-dev libwayland-dev`.

## Layout
| Path | What |
|---|---|
| `src/lang.rs` | the language table: keywords, comments, run command, checker, template (add a language here) |
| `src/highlight.rs` | table-driven tokenizer, HTML mode |
| `src/diag.rs` | error checking per language, output parsers, runtime-error line detection |
| `src/main.rs` | app, UI, run pipeline, session, editor |
| `src/theme.rs`, `src/plugins.rs`, `src/config.rs` | themes, registry, helpers |
| `registry/` | downloadable themes + `index.txt` |
| `samples/` | working and broken files for every language, plus a Java benchmark |

## Notes
- Not verified against real tools (none installed on the development machine): C#, Swift, Kotlin, Scala, Dart.
  Their run commands follow each tool's documented CLI and can be edited in Settings.
- C / C++: programs that ask for input need unbuffered output to show the prompt; the new-file templates already do this.
- Java: single-file programs only. TypeScript runs through Node's type stripping (no enums/namespaces).
