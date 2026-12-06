//! Language table: one `Spec` per language drives syntax colours, running,
//! error checking, new-file templates and auto-indent.
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Lang {
    Python,
    JavaScript,
    Sql,
    Java,
    Html,
    C,
    Cpp,
    CSharp,
    Php,
    Swift,
    Kotlin,
    TypeScript,
    Go,
    Rust,
    Scala,
    Dart,
    R,
    Ruby,
    Plain,
}

pub const ALL: [Lang; 18] = [
    Lang::Python, Lang::JavaScript, Lang::Sql, Lang::Java, Lang::Html, Lang::C,
    Lang::Cpp, Lang::CSharp, Lang::Php, Lang::Swift, Lang::Kotlin, Lang::TypeScript,
    Lang::Go, Lang::Rust, Lang::Scala, Lang::Dart, Lang::R, Lang::Ruby,
];

/// How a file is run. Command templates use {file} {path} {name} {dir} {out} {exe} {python} {java}.
#[derive(Clone, Copy)]
pub enum Run {
    Cmd { compile: &'static str, run: &'static str },
    Browser,
    Sql,
}

/// How a file is checked for errors while typing.
#[derive(Clone, Copy)]
pub enum Check {
    None,
    Python,
    Java,
    Ts,
    Sql,
    Html,
    Tool { cmd: &'static str, parse: Parse },
}

#[derive(Clone, Copy, PartialEq)]
pub enum Parse {
    /// `file:line:col: error: msg`  and  rustc's `error: msg` + ` --> file:line:col`
    Compiler,
    /// `file:line:col: msg` (gofmt, ruby -c, R parse)
    Plain,
    Node,
    Php,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Indent {
    None,
    Colon,
    Brace,
    Ruby,
}

pub struct Spec {
    pub name: &'static str,
    pub id: &'static str,
    pub exts: &'static [&'static str],
    pub line_comments: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
    pub nested_block: bool,
    pub quotes: &'static str,
    pub multiline: &'static str,
    pub triple: &'static str,
    pub backslash_escape: bool,
    pub str_prefixes: &'static [&'static str],
    pub sigils: &'static str,
    pub lifetimes: bool,
    pub preproc: bool,
    pub rust_attr: bool,
    pub annot: bool,
    pub ident_start_extra: &'static str,
    pub ident_extra: &'static str,
    pub ident_suffix: bool,
    pub var_sigil: &'static str,
    pub case_insensitive: bool,
    pub caps_types: bool,
    pub kw: &'static [&'static str],
    pub ctrl: &'static [&'static str],
    pub builtin: &'static [&'static str],
    pub def_kw: &'static [&'static str],
    pub type_kw: &'static [&'static str],
    pub run: Run,
    pub check: Check,
    pub file: &'static str,
    pub template: &'static str,
    pub install: &'static str,
    pub indent: Indent,
}

const BASE: Spec = Spec {
    name: "Plain text", id: "txt", exts: &[], line_comments: &[], block_comment: None,
    nested_block: false, quotes: "", multiline: "", triple: "", backslash_escape: true,
    str_prefixes: &[], sigils: "", lifetimes: false, preproc: false, rust_attr: false,
    annot: false, ident_start_extra: "", ident_extra: "", ident_suffix: false, var_sigil: "",
    case_insensitive: false, caps_types: false, kw: &[], ctrl: &[], builtin: &[],
    def_kw: &[], type_kw: &[], run: Run::Cmd { compile: "", run: "" }, check: Check::None,
    file: "untitled.txt", template: "", install: "", indent: Indent::None,
};

const C_LIKE_BLOCK: Option<(&str, &str)> = Some(("/*", "*/"));

static PLAIN: Spec = BASE;

static PYTHON: Spec = Spec {
    name: "Python", id: "py", exts: &["py", "pyw"], line_comments: &["#"],
    quotes: "\"'", triple: "\"'", str_prefixes: &["r", "b", "f", "u", "rb", "br", "fr", "rf"],
    annot: true, caps_types: true,
    kw: &["False", "None", "True", "and", "as", "class", "def", "del", "global", "in", "is",
          "lambda", "nonlocal", "not", "or", "with", "async", "await"],
    ctrl: &["assert", "break", "continue", "elif", "else", "except", "finally", "for", "from",
            "if", "import", "pass", "raise", "return", "try", "while", "yield"],
    builtin: &["print", "len", "range", "int", "str", "float", "list", "dict", "set", "tuple",
               "bool", "open", "input", "type", "isinstance", "enumerate", "zip", "map", "filter",
               "sum", "min", "max", "abs", "sorted", "reversed", "any", "all", "super", "object",
               "self", "cls", "Exception", "ValueError", "TypeError", "KeyError", "IndexError",
               "round", "repr", "format", "iter", "next", "getattr", "setattr", "hasattr",
               "bytes", "id", "hash", "vars", "dir", "callable"],
    def_kw: &["def"], type_kw: &["class"],
    run: Run::Cmd { compile: "", run: "{python} -u {file}" },
    check: Check::Python, file: "untitled.py",
    template: "print(\"Hello, Python!\")\n",
    install: "Install Python from https://python.org (or set the interpreter path in Settings).",
    indent: Indent::Colon,
    ..BASE
};

static JAVASCRIPT: Spec = Spec {
    name: "JavaScript", id: "js", exts: &["js", "mjs", "cjs", "jsx"], line_comments: &["//"],
    block_comment: C_LIKE_BLOCK, quotes: "\"'`", multiline: "`",
    ident_start_extra: "$", ident_extra: "$", caps_types: true,
    kw: &["var", "let", "const", "function", "class", "extends", "new", "this", "super", "typeof",
          "instanceof", "void", "delete", "in", "of", "async", "await", "static", "get", "set",
          "import", "export", "from", "as", "true", "false", "null", "undefined", "NaN", "Infinity"],
    ctrl: &["if", "else", "for", "while", "do", "switch", "case", "break", "continue", "return",
            "throw", "try", "catch", "finally", "with", "debugger", "yield", "default"],
    builtin: &["console", "Math", "JSON", "Object", "Array", "String", "Number", "Boolean", "Date",
               "Promise", "Map", "Set", "WeakMap", "Symbol", "Error", "RegExp", "parseInt",
               "parseFloat", "isNaN", "require", "module", "exports", "process", "window",
               "document", "setTimeout", "setInterval", "clearTimeout", "fetch", "Buffer", "globalThis"],
    def_kw: &["function"], type_kw: &["class"],
    run: Run::Cmd { compile: "", run: "node {file}" },
    check: Check::Tool { cmd: "node --check {file}", parse: Parse::Node },
    file: "script.js", template: "console.log(\"Hello, JavaScript!\");\n",
    install: "Install Node.js from https://nodejs.org",
    indent: Indent::Brace,
    ..BASE
};

static TYPESCRIPT: Spec = Spec {
    name: "TypeScript", id: "ts", exts: &["ts", "mts", "cts", "tsx"], line_comments: &["//"],
    block_comment: C_LIKE_BLOCK, quotes: "\"'`", multiline: "`", annot: true,
    ident_start_extra: "$", ident_extra: "$", caps_types: true,
    kw: &["var", "let", "const", "function", "class", "extends", "new", "this", "super", "typeof",
          "instanceof", "void", "delete", "in", "of", "async", "await", "static", "get", "set",
          "import", "export", "from", "as", "true", "false", "null", "undefined", "NaN", "Infinity",
          "interface", "type", "enum", "implements", "namespace", "declare", "abstract", "readonly",
          "private", "protected", "public", "keyof", "infer", "never", "unknown", "any", "string",
          "number", "boolean", "object", "symbol", "bigint", "satisfies", "override", "is"],
    ctrl: &["if", "else", "for", "while", "do", "switch", "case", "break", "continue", "return",
            "throw", "try", "catch", "finally", "with", "debugger", "yield", "default"],
    builtin: &["console", "Math", "JSON", "Object", "Array", "String", "Number", "Boolean", "Date",
               "Promise", "Map", "Set", "WeakMap", "Symbol", "Error", "RegExp", "parseInt",
               "parseFloat", "isNaN", "require", "process", "Record", "Partial", "Pick", "Omit",
               "Readonly", "setTimeout", "setInterval", "fetch"],
    def_kw: &["function"], type_kw: &["class", "interface", "type", "enum"],
    run: Run::Cmd { compile: "", run: "node {file}" },
    check: Check::Ts, file: "script.ts",
    template: "const greeting: string = \"Hello, TypeScript!\";\nconsole.log(greeting);\n",
    install: "Install Node.js 22.18 or newer from https://nodejs.org (it runs .ts files directly; enums/namespaces need a runner like tsx - set it in Settings).",
    indent: Indent::Brace,
    ..BASE
};

static SQL: Spec = Spec {
    name: "SQL", id: "sql", exts: &["sql"], line_comments: &["--"], block_comment: C_LIKE_BLOCK,
    quotes: "\"'`", multiline: "\"'`", backslash_escape: false, case_insensitive: true,
    kw: &["create", "alter", "drop", "table", "index", "view", "trigger", "database", "schema",
          "primary", "key", "foreign", "references", "default", "unique", "check", "constraint",
          "not", "null", "and", "or", "in", "is", "like", "between", "exists", "as", "asc", "desc",
          "begin", "commit", "rollback", "transaction", "savepoint", "release", "pragma",
          "explain", "analyze", "vacuum", "replace", "if", "cascade", "add", "column", "rename",
          "to", "temporary", "temp", "autoincrement", "collate", "glob", "regexp", "true", "false"],
    ctrl: &["select", "from", "where", "group", "by", "order", "having", "limit", "offset", "join",
            "inner", "left", "right", "full", "outer", "cross", "natural", "on", "using", "union",
            "intersect", "except", "all", "distinct", "insert", "into", "values", "update", "set",
            "delete", "returning", "case", "when", "then", "else", "end", "with", "recursive"],
    builtin: &["int", "integer", "bigint", "smallint", "tinyint", "text", "real", "blob", "numeric",
               "decimal", "float", "double", "varchar", "char", "nvarchar", "boolean", "bool", "date",
               "datetime", "timestamp", "time", "year", "json", "count", "sum", "avg", "min", "max",
               "abs", "round", "coalesce", "ifnull", "nullif", "length", "lower", "upper", "substr",
               "trim", "random", "now", "current_timestamp", "current_date", "strftime",
               "group_concat", "cast"],
    run: Run::Sql, check: Check::Sql, file: "query.sql",
    template: "-- Runs on a temporary in-memory SQLite database\nCREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT);\nINSERT INTO users (name) VALUES ('Ada'), ('Linus');\nSELECT * FROM users;\n",
    install: "SQL runs through Python's built-in SQLite - install Python.",
    indent: Indent::None,
    ..BASE
};

static JAVA: Spec = Spec {
    name: "Java", id: "java", exts: &["java"], line_comments: &["//"], block_comment: C_LIKE_BLOCK,
    quotes: "\"'", triple: "\"", annot: true, caps_types: true,
    kw: &["abstract", "boolean", "byte", "char", "class", "double", "enum", "extends", "final",
          "float", "implements", "import", "instanceof", "int", "interface", "long", "native", "new",
          "package", "private", "protected", "public", "short", "static", "strictfp", "super",
          "synchronized", "this", "throws", "transient", "var", "void", "volatile", "true", "false",
          "null", "record", "sealed", "permits", "non-sealed"],
    ctrl: &["assert", "break", "case", "catch", "continue", "default", "do", "else", "finally", "for",
            "if", "return", "switch", "throw", "try", "while", "yield"],
    type_kw: &["class", "interface", "enum", "record"],
    run: Run::Cmd { compile: "", run: "{java} {file}" },
    check: Check::Java, file: "Main.java",
    template: "public class Main {\n    public static void main(String[] args) {\n        System.out.println(\"Hello, Java!\");\n    }\n}\n",
    install: "Install a JDK (11+) from https://adoptium.net (or set the Java path in Settings).",
    indent: Indent::Brace,
    ..BASE
};

static HTML: Spec = Spec {
    name: "HTML", id: "html", exts: &["html", "htm", "xhtml"], run: Run::Browser, check: Check::Html,
    file: "index.html",
    template: "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"UTF-8\">\n  <title>Hello</title>\n</head>\n<body>\n  <h1>Hello, HTML!</h1>\n  <script>\n    console.log(\"Hello from JavaScript\");\n  </script>\n</body>\n</html>\n",
    install: "", indent: Indent::None,
    ..BASE
};

static C: Spec = Spec {
    name: "C", id: "c", exts: &["c", "h"], line_comments: &["//"], block_comment: C_LIKE_BLOCK,
    quotes: "\"'", preproc: true,
    kw: &["auto", "const", "enum", "extern", "inline", "register", "restrict", "signed", "sizeof",
          "static", "struct", "typedef", "union", "unsigned", "void", "volatile", "int", "char",
          "short", "long", "float", "double", "_Bool", "bool", "true", "false", "NULL", "size_t",
          "FILE", "uint8_t", "uint16_t", "uint32_t", "uint64_t", "int8_t", "int16_t", "int32_t", "int64_t"],
    ctrl: &["if", "else", "for", "while", "do", "switch", "case", "default", "break", "continue",
            "return", "goto"],
    builtin: &["printf", "scanf", "puts", "putchar", "getchar", "fgets", "fputs", "fprintf",
               "sprintf", "snprintf", "malloc", "calloc", "realloc", "free", "memcpy", "memset",
               "strlen", "strcpy", "strcmp", "strcat", "fopen", "fclose", "exit", "abs", "atoi",
               "rand", "srand", "time", "sqrt", "pow", "stdin", "stdout", "stderr", "main"],
    type_kw: &["struct", "enum", "union"],
    run: Run::Cmd { compile: "gcc {file} -o {exe} -lm", run: "{exe}" },
    check: Check::Tool { cmd: "gcc -fsyntax-only {file}", parse: Parse::Compiler },
    file: "main.c",
    template: "#include <stdio.h>\n\nint main(void) {\n    setvbuf(stdout, NULL, _IONBF, 0); // show output immediately\n    printf(\"Hello, C!\\n\");\n    return 0;\n}\n",
    install: "Install a C compiler (gcc): Windows - MSYS2 or 'winget install BrechtSanders.WinLibs.POSIX.UCRT'; Linux - 'sudo apt install gcc'.",
    indent: Indent::Brace,
    ..BASE
};

static CPP: Spec = Spec {
    name: "C++", id: "cpp", exts: &["cpp", "cc", "cxx", "hpp", "hh", "hxx"], line_comments: &["//"],
    block_comment: C_LIKE_BLOCK, quotes: "\"'", preproc: true, caps_types: true,
    kw: &["auto", "const", "enum", "extern", "inline", "register", "signed", "sizeof", "static",
          "struct", "typedef", "union", "unsigned", "void", "volatile", "int", "char", "short",
          "long", "float", "double", "bool", "true", "false", "class", "namespace", "template",
          "typename", "public", "private", "protected", "virtual", "override", "final", "new",
          "delete", "this", "operator", "using", "constexpr", "nullptr", "static_cast",
          "dynamic_cast", "reinterpret_cast", "const_cast", "explicit", "friend", "mutable",
          "noexcept", "decltype", "size_t"],
    ctrl: &["if", "else", "for", "while", "do", "switch", "case", "default", "break", "continue",
            "return", "goto", "try", "catch", "throw"],
    builtin: &["std", "cout", "cin", "cerr", "endl", "string", "vector", "map", "set",
               "unordered_map", "unique_ptr", "shared_ptr", "make_unique", "make_shared", "pair",
               "tuple", "printf", "scanf", "main"],
    type_kw: &["class", "struct", "enum", "union", "namespace"],
    run: Run::Cmd { compile: "g++ -std=c++17 {file} -o {exe}", run: "{exe}" },
    check: Check::Tool { cmd: "g++ -std=c++17 -fsyntax-only {file}", parse: Parse::Compiler },
    file: "main.cpp",
    template: "#include <iostream>\n\nint main() {\n    std::cout << std::unitbuf; // show output immediately\n    std::cout << \"Hello, C++!\" << std::endl;\n    return 0;\n}\n",
    install: "Install a C++ compiler (g++): Windows - MSYS2 or 'winget install BrechtSanders.WinLibs.POSIX.UCRT'; Linux - 'sudo apt install g++'.",
    indent: Indent::Brace,
    ..BASE
};

static CSHARP: Spec = Spec {
    name: "C#", id: "cs", exts: &["cs", "csx"], line_comments: &["//"], block_comment: C_LIKE_BLOCK,
    quotes: "\"'", triple: "\"", sigils: "$@", preproc: true, caps_types: true,
    kw: &["abstract", "as", "base", "bool", "byte", "char", "checked", "class", "const", "decimal",
          "delegate", "double", "enum", "event", "explicit", "extern", "false", "fixed", "float",
          "implicit", "in", "int", "interface", "internal", "is", "lock", "long", "namespace", "new",
          "null", "object", "operator", "out", "override", "params", "private", "protected", "public",
          "readonly", "ref", "sbyte", "sealed", "short", "sizeof", "stackalloc", "static", "string",
          "struct", "this", "true", "typeof", "uint", "ulong", "unchecked", "unsafe", "ushort",
          "using", "virtual", "void", "volatile", "var", "async", "await", "record", "init",
          "required", "get", "set"],
    ctrl: &["if", "else", "for", "foreach", "while", "do", "switch", "case", "default", "break",
            "continue", "return", "goto", "throw", "try", "catch", "finally", "yield"],
    builtin: &["Console", "Math", "List", "Dictionary", "Task", "Environment", "Convert", "String"],
    type_kw: &["class", "struct", "interface", "enum", "record", "namespace"],
    run: Run::Cmd { compile: "", run: "dotnet run {file}" },
    check: Check::None, file: "Program.cs",
    template: "Console.WriteLine(\"Hello, C#!\");\n",
    install: "Install the .NET SDK 10 or newer from https://dotnet.microsoft.com (older SDKs cannot run a single .cs file).",
    indent: Indent::Brace,
    ..BASE
};

static PHP: Spec = Spec {
    name: "PHP", id: "php", exts: &["php", "phtml"], line_comments: &["//", "#"],
    block_comment: C_LIKE_BLOCK, quotes: "\"'`", multiline: "\"'`", ident_start_extra: "$",
    var_sigil: "$", caps_types: true,
    kw: &["abstract", "and", "array", "as", "callable", "class", "clone", "const", "declare",
          "enddeclare", "extends", "final", "function", "global", "implements", "include",
          "include_once", "instanceof", "insteadof", "interface", "namespace", "new", "or", "parent",
          "private", "protected", "public", "require", "require_once", "self", "static", "trait",
          "use", "var", "xor", "true", "false", "null", "echo", "print", "isset", "unset", "empty",
          "list", "fn", "match", "readonly", "enum"],
    ctrl: &["if", "else", "elseif", "endif", "for", "foreach", "endfor", "while", "endwhile", "do",
            "switch", "case", "break", "continue", "return", "throw", "try", "catch", "finally",
            "default", "yield", "exit", "die"],
    builtin: &["strlen", "count", "array_map", "array_filter", "array_merge", "in_array", "explode",
               "implode", "str_replace", "substr", "printf", "sprintf", "var_dump", "print_r",
               "json_encode", "json_decode", "date", "time", "readline", "fgets", "intdiv"],
    def_kw: &["function", "fn"], type_kw: &["class", "interface", "trait", "enum"],
    run: Run::Cmd { compile: "", run: "php {file}" },
    check: Check::Tool { cmd: "php -l {file}", parse: Parse::Php },
    file: "index.php", template: "<?php\n\necho \"Hello, PHP!\\n\";\n",
    install: "Install PHP from https://windows.php.net/download (Linux: 'sudo apt install php-cli').",
    indent: Indent::Brace,
    ..BASE
};

static SWIFT: Spec = Spec {
    name: "Swift", id: "swift", exts: &["swift"], line_comments: &["//"], block_comment: C_LIKE_BLOCK,
    nested_block: true, quotes: "\"", triple: "\"", annot: true, caps_types: true,
    kw: &["associatedtype", "class", "deinit", "enum", "extension", "fileprivate", "func", "import",
          "init", "inout", "internal", "let", "open", "operator", "private", "protocol", "public",
          "rethrows", "static", "struct", "subscript", "typealias", "var", "Any", "Self", "self",
          "super", "nil", "true", "false", "async", "await", "actor", "some", "any", "where", "is",
          "as", "in"],
    ctrl: &["if", "else", "for", "while", "repeat", "switch", "case", "default", "break", "continue",
            "return", "throw", "guard", "defer", "do", "try", "catch", "fallthrough"],
    builtin: &["print", "Int", "String", "Double", "Float", "Bool", "Array", "Dictionary", "Set",
               "Optional", "Character", "readLine"],
    def_kw: &["func"], type_kw: &["class", "struct", "enum", "protocol", "extension", "actor"],
    run: Run::Cmd { compile: "", run: "swift {file}" },
    check: Check::Tool { cmd: "swiftc -parse {file}", parse: Parse::Compiler },
    file: "main.swift", template: "print(\"Hello, Swift!\")\n",
    install: "Install Swift from https://swift.org/install",
    indent: Indent::Brace,
    ..BASE
};

static KOTLIN: Spec = Spec {
    name: "Kotlin", id: "kt", exts: &["kt", "kts"], line_comments: &["//"], block_comment: C_LIKE_BLOCK,
    nested_block: true, quotes: "\"'", triple: "\"", annot: true, caps_types: true,
    kw: &["package", "import", "class", "interface", "object", "fun", "val", "var", "typealias", "is",
          "as", "in", "out", "by", "get", "set", "constructor", "init", "companion", "data", "sealed",
          "enum", "abstract", "open", "override", "private", "protected", "public", "internal",
          "inner", "lateinit", "const", "suspend", "inline", "noinline", "crossinline", "reified",
          "operator", "infix", "tailrec", "external", "vararg", "true", "false", "null", "this",
          "super", "it"],
    ctrl: &["if", "else", "when", "for", "while", "do", "break", "continue", "return", "throw", "try",
            "catch", "finally"],
    builtin: &["println", "print", "readLine", "listOf", "mutableListOf", "mapOf", "setOf", "arrayOf",
               "String", "Int", "Long", "Double", "Float", "Boolean", "List", "Map", "Set", "Array",
               "Any", "Unit", "Nothing"],
    def_kw: &["fun"], type_kw: &["class", "interface", "object"],
    run: Run::Cmd { compile: "kotlinc {file} -include-runtime -d {out}.jar", run: "{java} -jar {out}.jar" },
    check: Check::None, file: "Main.kt",
    template: "fun main() {\n    println(\"Hello, Kotlin!\")\n}\n",
    install: "Install the Kotlin compiler (kotlinc) and a JDK: https://kotlinlang.org/docs/command-line.html",
    indent: Indent::Brace,
    ..BASE
};

static GO: Spec = Spec {
    name: "Go", id: "go", exts: &["go"], line_comments: &["//"], block_comment: C_LIKE_BLOCK,
    quotes: "\"'`", multiline: "`",
    kw: &["chan", "const", "func", "import", "interface", "map", "package", "struct", "type", "var",
          "true", "false", "nil", "iota"],
    ctrl: &["break", "case", "continue", "default", "defer", "else", "fallthrough", "for", "go", "goto",
            "if", "range", "return", "select", "switch"],
    builtin: &["fmt", "Println", "Printf", "Sprintf", "Errorf", "append", "cap", "close", "copy",
               "delete", "len", "make", "new", "panic", "print", "println", "recover", "string", "int",
               "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32", "uint64",
               "uintptr", "float32", "float64", "complex64", "complex128", "bool", "byte", "rune",
               "error", "any"],
    def_kw: &["func"], type_kw: &["type"],
    run: Run::Cmd { compile: "", run: "go run {file}" },
    check: Check::Tool { cmd: "gofmt -e {file}", parse: Parse::Plain },
    file: "main.go",
    template: "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"Hello, Go!\")\n}\n",
    install: "Install Go from https://go.dev/dl",
    indent: Indent::Brace,
    ..BASE
};

static RUST: Spec = Spec {
    name: "Rust", id: "rs", exts: &["rs"], line_comments: &["//"], block_comment: C_LIKE_BLOCK,
    nested_block: true, quotes: "\"'", str_prefixes: &["r", "b", "br"], lifetimes: true,
    rust_attr: true, caps_types: true,
    kw: &["as", "async", "await", "const", "crate", "dyn", "enum", "extern", "false", "fn", "impl",
          "in", "let", "mod", "move", "mut", "pub", "ref", "self", "Self", "static", "struct", "super",
          "trait", "true", "type", "unsafe", "use", "where", "union"],
    ctrl: &["break", "continue", "else", "for", "if", "loop", "match", "return", "while", "yield"],
    builtin: &["println", "print", "eprintln", "eprint", "format", "vec", "panic", "assert",
               "assert_eq", "Some", "None", "Ok", "Err", "Option", "Result", "String", "Vec", "Box",
               "Rc", "Arc", "HashMap", "HashSet", "i8", "i16", "i32", "i64", "i128", "isize", "u8",
               "u16", "u32", "u64", "u128", "usize", "f32", "f64", "bool", "char", "str"],
    def_kw: &["fn"], type_kw: &["struct", "enum", "trait", "impl", "type", "union"],
    run: Run::Cmd { compile: "rustc --edition 2021 {file} -o {exe}", run: "{exe}" },
    check: Check::Tool { cmd: "rustc --edition 2021 --emit=metadata -o chk.rmeta {file}", parse: Parse::Compiler },
    file: "main.rs", template: "fn main() {\n    println!(\"Hello, Rust!\");\n}\n",
    install: "Install Rust from https://rustup.rs",
    indent: Indent::Brace,
    ..BASE
};

static SCALA: Spec = Spec {
    name: "Scala", id: "scala", exts: &["scala", "sc"], line_comments: &["//"],
    block_comment: C_LIKE_BLOCK, nested_block: true, quotes: "\"'", triple: "\"", annot: true,
    caps_types: true,
    kw: &["abstract", "case", "class", "def", "do", "enum", "export", "extends", "false", "final",
          "forSome", "given", "implicit", "import", "lazy", "new", "null", "object", "override",
          "package", "private", "protected", "sealed", "super", "this", "trait", "true", "type",
          "val", "var", "with", "opaque", "open", "transparent", "inline", "using", "then", "end",
          "extension"],
    ctrl: &["if", "else", "for", "while", "match", "return", "throw", "try", "catch", "finally", "yield"],
    builtin: &["println", "print", "List", "Map", "Set", "Seq", "Option", "Some", "None", "Array",
               "String", "Int", "Long", "Double", "Float", "Boolean", "Unit", "Any", "AnyRef", "Nothing",
               "Either", "Left", "Right", "Future"],
    def_kw: &["def"], type_kw: &["class", "trait", "object", "enum"],
    run: Run::Cmd { compile: "", run: "scala run {file}" },
    check: Check::None, file: "Main.scala",
    template: "@main def hello(): Unit =\n  println(\"Hello, Scala!\")\n",
    install: "Install Scala 3 (includes Scala CLI) from https://www.scala-lang.org/download",
    indent: Indent::Brace,
    ..BASE
};

static DART: Spec = Spec {
    name: "Dart", id: "dart", exts: &["dart"], line_comments: &["//"], block_comment: C_LIKE_BLOCK,
    quotes: "\"'", triple: "\"'", annot: true, caps_types: true,
    kw: &["abstract", "as", "assert", "async", "await", "base", "class", "const", "covariant",
          "deferred", "dynamic", "enum", "export", "extends", "extension", "external", "factory",
          "false", "final", "Function", "get", "hide", "implements", "import", "in", "interface", "is",
          "late", "library", "mixin", "new", "null", "on", "operator", "part", "required", "rethrow",
          "sealed", "set", "show", "static", "super", "sync", "this", "true", "typedef", "var", "void",
          "with", "yield"],
    ctrl: &["break", "case", "catch", "continue", "default", "do", "else", "finally", "for", "if",
            "return", "switch", "throw", "try", "while"],
    builtin: &["print", "int", "double", "num", "String", "bool", "List", "Map", "Set", "Future",
               "Stream", "Iterable", "Object", "main"],
    type_kw: &["class", "enum", "mixin", "extension", "typedef"],
    run: Run::Cmd { compile: "", run: "dart run {file}" },
    check: Check::None, file: "main.dart",
    template: "void main() {\n  print('Hello, Dart!');\n}\n",
    install: "Install the Dart SDK from https://dart.dev/get-dart",
    indent: Indent::Brace,
    ..BASE
};

static R: Spec = Spec {
    name: "R", id: "r", exts: &["r", "R"], line_comments: &["#"], quotes: "\"'`", multiline: "\"'",
    ident_start_extra: ".", ident_extra: ".",
    kw: &["function", "TRUE", "FALSE", "NULL", "NA", "NA_integer_", "NA_real_", "NA_character_", "Inf",
          "NaN", "in", "library", "require", "source"],
    ctrl: &["if", "else", "for", "while", "repeat", "break", "next", "return"],
    builtin: &["print", "cat", "paste", "paste0", "c", "list", "vector", "length", "seq", "rep", "sum",
               "mean", "median", "max", "min", "sd", "var", "sqrt", "abs", "round", "data.frame",
               "matrix", "apply", "sapply", "lapply", "names", "nrow", "ncol", "str", "summary", "head",
               "tail", "is.na", "is.null", "plot", "hist", "lines", "readline", "readLines", "factor"],
    run: Run::Cmd { compile: "", run: "Rscript {file}" },
    check: Check::Tool { cmd: "Rscript -e \"invisible(parse(commandArgs(TRUE)[1]))\" {file}", parse: Parse::Plain },
    file: "script.R", template: "cat(\"Hello, R!\\n\")\n",
    install: "Install R from https://cran.r-project.org",
    indent: Indent::Brace,
    ..BASE
};

static RUBY: Spec = Spec {
    name: "Ruby", id: "rb", exts: &["rb", "rake", "gemspec"], line_comments: &["#"], quotes: "\"'`",
    multiline: "\"'`", ident_start_extra: "@$", ident_extra: "@", ident_suffix: true, var_sigil: "@$",
    caps_types: true,
    kw: &["alias", "and", "class", "def", "defined?", "do", "end", "module", "nil", "not", "or", "self",
          "super", "true", "false", "undef", "yield", "attr_accessor", "attr_reader", "attr_writer",
          "require", "require_relative", "include", "extend", "lambda", "proc"],
    ctrl: &["if", "elsif", "else", "unless", "case", "when", "then", "while", "until", "for", "in",
            "break", "next", "redo", "retry", "return", "begin", "rescue", "ensure", "raise"],
    builtin: &["puts", "print", "p", "gets", "Integer", "Float", "String", "Array", "Hash", "Symbol",
               "Struct", "Comparable", "Enumerable", "Kernel", "File", "Dir", "Time", "Math"],
    def_kw: &["def"], type_kw: &["class", "module"],
    run: Run::Cmd { compile: "", run: "ruby {file}" },
    check: Check::Tool { cmd: "ruby -c {file}", parse: Parse::Plain },
    file: "main.rb", template: "$stdout.sync = true\nputs \"Hello, Ruby!\"\n",
    install: "Install Ruby from https://rubyinstaller.org (Linux: 'sudo apt install ruby').",
    indent: Indent::Ruby,
    ..BASE
};

impl Lang {
    pub fn spec(self) -> &'static Spec {
        match self {
            Lang::Python => &PYTHON,
            Lang::JavaScript => &JAVASCRIPT,
            Lang::Sql => &SQL,
            Lang::Java => &JAVA,
            Lang::Html => &HTML,
            Lang::C => &C,
            Lang::Cpp => &CPP,
            Lang::CSharp => &CSHARP,
            Lang::Php => &PHP,
            Lang::Swift => &SWIFT,
            Lang::Kotlin => &KOTLIN,
            Lang::TypeScript => &TYPESCRIPT,
            Lang::Go => &GO,
            Lang::Rust => &RUST,
            Lang::Scala => &SCALA,
            Lang::Dart => &DART,
            Lang::R => &R,
            Lang::Ruby => &RUBY,
            Lang::Plain => &PLAIN,
        }
    }

    pub fn from_path(p: &Path) -> Lang {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        for l in ALL {
            if l.spec().exts.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
                return l;
            }
        }
        Lang::Plain
    }

    pub fn from_id(id: &str) -> Lang {
        ALL.iter().copied().find(|l| l.spec().id == id).unwrap_or(Lang::Plain)
    }

    pub fn name(self) -> &'static str {
        self.spec().name
    }
}

/// Should the next line be indented one level deeper after `line`?
pub fn wants_indent(lang: Lang, line: &str) -> bool {
    let t = line.trim_end();
    match lang.spec().indent {
        Indent::None => false,
        Indent::Colon => t.ends_with(':'),
        Indent::Brace => t.ends_with('{') || t.ends_with('(') || t.ends_with('['),
        Indent::Ruby => {
            let s = t.trim_start();
            let first = s.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
            matches!(first, "def" | "class" | "module" | "if" | "unless" | "while" | "until" | "for"
                | "begin" | "case" | "elsif" | "else" | "when" | "rescue" | "ensure")
                || t.ends_with(" do")
                || t.ends_with('{')
                || (t.contains(" do |") && t.ends_with('|'))
        }
    }
}
