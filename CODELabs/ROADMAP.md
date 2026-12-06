# Roadmap

Done in 0.3: 18 languages (colours, run, error marks, templates), per-language run commands, language picker.

Next, roughly in priority order:

- [ ] Autocomplete (keywords and words in the file first, language servers later)
- [ ] Integrated terminal panel
- [ ] Find & replace, replace-all, search across the project
- [ ] Auto-close brackets/quotes, toggle comment (Ctrl+/), duplicate/move line
- [ ] Real error checks for C#, Kotlin, Scala, Dart (currently brackets/strings only)
- [ ] Embedded CSS highlighting inside HTML
- [ ] File explorer actions: new / rename / delete
- [ ] Interpreter picker (detected Pythons and virtual environments)
- [ ] Java: multi-file projects, Maven/Gradle detection
- [ ] Format on save (black/ruff, gofmt, rustfmt, google-java-format)
- [ ] Debugger (debugpy, JDWP)
- [ ] Windowed text view so very large files can be edited, not just read
- [ ] Git status in the explorer

Known limits: egui's text box lays out the whole file on every edit (hence the size limits).
