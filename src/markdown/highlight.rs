use std::ops::Range;

use crate::theme::TokenKind;

/// A highlighted syntax span in byte offsets of the input code string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    pub range: Range<usize>,
    pub kind: TokenKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    C,
    Py,
    Sh,
    Json,
    Yaml,
    Toml,
    Xml,
    Css,
    Sql,
    Md,
    Diff,
}

struct LangSpec {
    label: &'static str,
    family: Family,
    keywords: &'static [&'static str],
    types: &'static [&'static str],
    literals: &'static [&'static str],
    capital_types: bool,
    rust: bool,
    nocase: bool,
}

const JS_KW: &[&str] = &[
    "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do",
    "else", "export", "extends", "finally", "for", "from", "function", "if", "import", "in",
    "instanceof", "let", "new", "of", "return", "static", "super", "switch", "this", "throw",
    "try", "typeof", "var", "void", "while", "with", "yield", "async", "await", "get", "set", "as",
];

const TS_KW: &[&str] = &[
    "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do",
    "else", "export", "extends", "finally", "for", "from", "function", "if", "import", "in",
    "instanceof", "let", "new", "of", "return", "static", "super", "switch", "this", "throw",
    "try", "typeof", "var", "void", "while", "with", "yield", "async", "await", "get", "set", "as",
    "abstract", "declare", "enum", "implements", "interface", "keyof", "namespace", "private",
    "protected", "public", "readonly", "type", "infer", "is", "satisfies", "override",
];

const TS_TYPES: &[&str] = &[
    "string", "number", "boolean", "any", "unknown", "never", "object", "symbol", "bigint", "void",
];

const RUST_KW: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "type", "unsafe", "use", "where",
    "while", "macro_rules",
];

const RUST_TYPES: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
    "f64", "bool", "char", "str", "String", "Self", "Vec", "Option", "Result", "Box", "Arc", "Rc",
];

const RUST_LIT: &[&str] = &["true", "false", "None", "Some", "Ok", "Err"];

const GO_KW: &[&str] = &[
    "break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough",
    "for", "func", "go", "goto", "if", "import", "interface", "map", "package", "range", "return",
    "select", "struct", "switch", "type", "var",
];

const GO_TYPES: &[&str] = &[
    "bool", "byte", "complex64", "complex128", "error", "float32", "float64", "int", "int8",
    "int16", "int32", "int64", "rune", "string", "uint", "uint8", "uint16", "uint32", "uint64",
    "uintptr", "any",
];

const C_KW: &[&str] = &[
    "break", "case", "const", "continue", "default", "do", "else", "enum", "extern", "for", "goto",
    "if", "inline", "register", "restrict", "return", "sizeof", "static", "struct", "switch",
    "typedef", "union", "volatile", "while", "class", "namespace", "template", "typename", "using",
    "virtual", "override", "public", "private", "protected", "new", "delete", "constexpr", "noexcept",
    "try", "catch", "throw", "auto", "concept", "requires", "co_await", "co_return",
];

const C_TYPES: &[&str] = &[
    "int", "long", "short", "char", "float", "double", "void", "unsigned", "signed", "bool",
    "size_t", "int8_t", "int16_t", "int32_t", "int64_t", "uint8_t", "uint16_t", "uint32_t",
    "uint64_t", "std", "string", "vector", "map",
];

const PY_KW: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda",
    "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "match",
    "case",
];

const PY_TYPES: &[&str] = &[
    "int", "float", "str", "bool", "list", "dict", "set", "tuple", "bytes", "object", "type",
];

const PY_LIT: &[&str] = &["True", "False", "None", "self", "cls"];

const SH_KW: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac",
    "function", "in", "select", "return", "break", "continue", "local", "export", "readonly",
    "declare", "unset", "shift", "source", "alias", "exit",
];

const SQL_KW: &[&str] = &[
    "select", "from", "where", "and", "or", "not", "insert", "into", "values", "update", "set",
    "delete", "create", "table", "drop", "alter", "add", "column", "index", "view", "primary",
    "key", "foreign", "references", "join", "inner", "left", "right", "full", "outer", "cross",
    "on", "as", "group", "by", "order", "having", "limit", "offset", "union", "all", "distinct",
    "case", "when", "then", "else", "end", "is", "null", "like", "in", "between", "exists", "with",
    "returning", "default", "constraint", "unique", "check", "begin", "commit", "rollback",
    "transaction", "asc", "desc",
];

const SQL_TYPES: &[&str] = &[
    "int", "integer", "bigint", "smallint", "varchar", "char", "text", "boolean", "bool", "date",
    "time", "timestamp", "numeric", "decimal", "real", "float", "double", "serial", "uuid", "json",
    "jsonb", "blob",
];

const JAVA_KW: &[&str] = &[
    "abstract", "assert", "break", "case", "catch", "class", "const", "continue", "default", "do",
    "else", "enum", "extends", "final", "finally", "for", "goto", "if", "implements", "import",
    "instanceof", "interface", "native", "new", "package", "private", "protected", "public",
    "return", "static", "super", "switch", "synchronized", "this", "throw", "throws", "try",
    "volatile", "while", "var", "record", "sealed", "fun", "val", "when", "object", "data",
    "func", "guard", "defer", "protocol", "extension", "init", "struct",
];

const JAVA_TYPES: &[&str] = &[
    "boolean", "byte", "char", "double", "float", "int", "long", "short", "void", "String",
    "Int", "Long", "Double", "Float", "Boolean", "Any", "Unit",
];

const JS_LIT: &[&str] = &["true", "false", "null", "undefined", "NaN", "Infinity"];
const BOOL_LIT: &[&str] = &["true", "false", "null"];
const YAML_LIT: &[&str] = &["true", "false", "null", "yes", "no", "on", "off"];

fn spec_for(lang: &str) -> Option<LangSpec> {
    let l = lang.trim().to_ascii_lowercase();
    match l.as_str() {
        "rs" | "rust" => Some(LangSpec {
            label: "Rust",
            family: Family::C,
            keywords: RUST_KW,
            types: RUST_TYPES,
            literals: RUST_LIT,
            capital_types: true,
            rust: true,
            nocase: false,
        }),
        "js" | "javascript" | "jsx" | "mjs" | "cjs" | "node" => Some(LangSpec {
            label: "JavaScript",
            family: Family::C,
            keywords: JS_KW,
            types: &[],
            literals: JS_LIT,
            capital_types: true,
            rust: false,
            nocase: false,
        }),
        "ts" | "typescript" | "tsx" | "mts" | "cts" => Some(LangSpec {
            label: "TypeScript",
            family: Family::C,
            keywords: TS_KW,
            types: TS_TYPES,
            literals: JS_LIT,
            capital_types: true,
            rust: false,
            nocase: false,
        }),
        "go" | "golang" => Some(LangSpec {
            label: "Go",
            family: Family::C,
            keywords: GO_KW,
            types: GO_TYPES,
            literals: &["true", "false", "nil", "iota"],
            capital_types: false,
            rust: false,
            nocase: false,
        }),
        "c" | "h" => Some(LangSpec {
            label: "C",
            family: Family::C,
            keywords: C_KW,
            types: C_TYPES,
            literals: &["true", "false", "NULL"],
            capital_types: false,
            rust: false,
            nocase: false,
        }),
        "cpp" | "c++" | "cc" | "cxx" | "hpp" | "hh" => Some(LangSpec {
            label: "C++",
            family: Family::C,
            keywords: C_KW,
            types: C_TYPES,
            literals: &["true", "false", "nullptr", "NULL"],
            capital_types: true,
            rust: false,
            nocase: false,
        }),
        "java" | "kt" | "kotlin" | "swift" | "cs" | "csharp" => Some(LangSpec {
            label: match l.as_str() {
                "kt" | "kotlin" => "Kotlin",
                "swift" => "Swift",
                "cs" | "csharp" => "C#",
                _ => "Java",
            },
            family: Family::C,
            keywords: JAVA_KW,
            types: JAVA_TYPES,
            literals: &["true", "false", "null", "nil"],
            capital_types: true,
            rust: false,
            nocase: false,
        }),
        "py" | "python" | "py3" | "python3" => Some(LangSpec {
            label: "Python",
            family: Family::Py,
            keywords: PY_KW,
            types: PY_TYPES,
            literals: PY_LIT,
            capital_types: true,
            rust: false,
            nocase: false,
        }),
        "sh" | "bash" | "shell" | "zsh" | "console" => Some(LangSpec {
            label: "Shell",
            family: Family::Sh,
            keywords: SH_KW,
            types: &[],
            literals: &["true", "false"],
            capital_types: false,
            rust: false,
            nocase: false,
        }),
        "json" | "jsonc" | "json5" => Some(LangSpec {
            label: "JSON",
            family: Family::Json,
            keywords: &[],
            types: &[],
            literals: BOOL_LIT,
            capital_types: false,
            rust: false,
            nocase: false,
        }),
        "yaml" | "yml" => Some(LangSpec {
            label: "YAML",
            family: Family::Yaml,
            keywords: &[],
            types: &[],
            literals: YAML_LIT,
            capital_types: false,
            rust: false,
            nocase: true,
        }),
        "toml" => Some(LangSpec {
            label: "TOML",
            family: Family::Toml,
            keywords: &[],
            types: &[],
            literals: &["true", "false"],
            capital_types: false,
            rust: false,
            nocase: false,
        }),
        "html" | "htm" | "xml" | "svg" | "vue" | "svelte" => Some(LangSpec {
            label: match l.as_str() {
                "xml" => "XML",
                "svg" => "SVG",
                _ => "HTML",
            },
            family: Family::Xml,
            keywords: &[],
            types: &[],
            literals: &[],
            capital_types: false,
            rust: false,
            nocase: false,
        }),
        "css" | "scss" | "sass" | "less" => Some(LangSpec {
            label: if l == "css" { "CSS" } else { "SCSS" },
            family: Family::Css,
            keywords: &[],
            types: &[],
            literals: &[],
            capital_types: false,
            rust: false,
            nocase: false,
        }),
        "sql" | "mysql" | "postgres" | "postgresql" | "sqlite" => Some(LangSpec {
            label: "SQL",
            family: Family::Sql,
            keywords: SQL_KW,
            types: SQL_TYPES,
            literals: BOOL_LIT,
            capital_types: false,
            rust: false,
            nocase: true,
        }),
        "md" | "markdown" | "mdx" => Some(LangSpec {
            label: "Markdown",
            family: Family::Md,
            keywords: &[],
            types: &[],
            literals: &[],
            capital_types: false,
            rust: false,
            nocase: false,
        }),
        "diff" | "patch" => Some(LangSpec {
            label: "Diff",
            family: Family::Diff,
            keywords: &[],
            types: &[],
            literals: &[],
            capital_types: false,
            rust: false,
            nocase: false,
        }),
        _ => None,
    }
}

pub fn language_label(lang: &str) -> String {
    if let Some(spec) = spec_for(lang) {
        spec.label.to_string()
    } else {
        let trimmed = lang.trim();
        if trimmed.is_empty() {
            "Text".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

/// Tokenize a code block into non-overlapping sorted byte-offset spans.
pub fn highlight_code(code: &str, lang: &str) -> Vec<HighlightSpan> {
    if code.len() > 64 * 1024 {
        return Vec::new();
    }
    let Some(spec) = spec_for(lang) else {
        return Vec::new();
    };
    match spec.family {
        Family::Diff => highlight_diff(code),
        Family::Md => highlight_markdown_code(code),
        Family::Xml => highlight_xml(code),
        _ => highlight_generic(code, &spec),
    }
}

fn highlight_diff(code: &str) -> Vec<HighlightSpan> {
    let mut out = Vec::new();
    let mut offset = 0;
    for line in code.split('\n') {
        let end = offset + line.len();
        if !line.is_empty() {
            let kind = if line.starts_with("+++") || line.starts_with("---") || line.starts_with("diff ") {
                Some(TokenKind::Comment)
            } else if line.starts_with('+') {
                Some(TokenKind::Added)
            } else if line.starts_with('-') {
                Some(TokenKind::Removed)
            } else if line.starts_with("@@") {
                Some(TokenKind::Keyword)
            } else {
                None
            };
            if let Some(kind) = kind {
                out.push(HighlightSpan { range: offset..end, kind });
            }
        }
        offset = end + 1;
    }
    out
}

fn highlight_markdown_code(code: &str) -> Vec<HighlightSpan> {
    let mut out = Vec::new();
    let mut offset = 0;
    let mut in_fence = false;
    for line in code.split('\n') {
        let end = offset + line.len();
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            out.push(HighlightSpan { range: offset..end, kind: TokenKind::Comment });
        } else if in_fence {
            out.push(HighlightSpan { range: offset..end, kind: TokenKind::String });
        } else if trimmed.starts_with('#') {
            out.push(HighlightSpan { range: offset..end, kind: TokenKind::Keyword });
        } else if trimmed.starts_with('>') {
            out.push(HighlightSpan { range: offset..end, kind: TokenKind::Comment });
        }
        offset = end + 1;
    }
    out
}

fn highlight_xml(code: &str) -> Vec<HighlightSpan> {
    let mut out = Vec::new();
    let bytes = code.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    while i < n {
        if bytes[i] == b'<' {
            if code[i..].starts_with("<!--") {
                let end = code[i + 4..].find("-->").map(|p| i + 4 + p + 3).unwrap_or(n);
                out.push(HighlightSpan { range: i..end, kind: TokenKind::Comment });
                i = end;
                continue;
            }
            let start = i;
            i += 1;
            if i < n && (bytes[i] == b'/' || bytes[i] == b'!' || bytes[i] == b'?') {
                i += 1;
            }
            while i < n && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'-' | b'_' | b':')) {
                i += 1;
            }
            out.push(HighlightSpan { range: start..i, kind: TokenKind::Keyword });
            while i < n {
                while i < n && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if i >= n {
                    break;
                }
                if bytes[i] == b'>' {
                    out.push(HighlightSpan { range: i..i + 1, kind: TokenKind::Keyword });
                    i += 1;
                    break;
                }
                if (bytes[i] == b'/' || bytes[i] == b'?') && i + 1 < n && bytes[i + 1] == b'>' {
                    out.push(HighlightSpan { range: i..i + 2, kind: TokenKind::Keyword });
                    i += 2;
                    break;
                }
                if bytes[i] == b'=' {
                    out.push(HighlightSpan { range: i..i + 1, kind: TokenKind::Operator });
                    i += 1;
                } else if bytes[i] == b'"' || bytes[i] == b'\'' {
                    let q = bytes[i];
                    let s = i;
                    i += 1;
                    while i < n && bytes[i] != q {
                        i += 1;
                    }
                    if i < n {
                        i += 1;
                    }
                    out.push(HighlightSpan { range: s..i, kind: TokenKind::String });
                } else {
                    let s = i;
                    while i < n
                        && !bytes[i].is_ascii_whitespace()
                        && !matches!(bytes[i], b'=' | b'>' | b'/' | b'"' | b'\'')
                    {
                        i += 1;
                    }
                    if i > s {
                        out.push(HighlightSpan { range: s..i, kind: TokenKind::Property });
                    } else {
                        i += 1;
                    }
                }
            }
        } else {
            i += code[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        }
    }
    out
}

fn highlight_generic(code: &str, spec: &LangSpec) -> Vec<HighlightSpan> {
    let mut out = Vec::new();
    let bytes = code.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    let mut line_start = true;
    let mut brace_depth: usize = 0;

    let hash_comments = matches!(spec.family, Family::Py | Family::Sh | Family::Yaml | Family::Toml);
    let slash_line_comments = matches!(spec.family, Family::C | Family::Json | Family::Css);
    let block_comments = matches!(spec.family, Family::C | Family::Json | Family::Css | Family::Sql);

    while i < n {
        let b = bytes[i];
        if b == b' ' || b == b'\t' || b == b'\r' {
            i += 1;
            continue;
        }
        if b == b'\n' {
            i += 1;
            line_start = true;
            continue;
        }
        let was_line_start = line_start;
        line_start = false;
        let next_b = if i + 1 < n { bytes[i + 1] } else { 0 };

        // Line & block comments
        if b == b'/' && next_b == b'/' && slash_line_comments {
            let start = i;
            let end = code[i..].find('\n').map(|p| i + p).unwrap_or(n);
            out.push(HighlightSpan { range: start..end, kind: TokenKind::Comment });
            i = end;
            continue;
        }
        if b == b'/' && next_b == b'*' && block_comments {
            let start = i;
            let end = code[i + 2..].find("*/").map(|p| i + 2 + p + 2).unwrap_or(n);
            out.push(HighlightSpan { range: start..end, kind: TokenKind::Comment });
            i = end;
            continue;
        }
        if b == b'-' && next_b == b'-' && spec.family == Family::Sql {
            let start = i;
            let end = code[i..].find('\n').map(|p| i + p).unwrap_or(n);
            out.push(HighlightSpan { range: start..end, kind: TokenKind::Comment });
            i = end;
            continue;
        }
        if b == b'#' {
            if hash_comments {
                let start = i;
                let end = code[i..].find('\n').map(|p| i + p).unwrap_or(n);
                out.push(HighlightSpan { range: start..end, kind: TokenKind::Comment });
                i = end;
                continue;
            }
            if spec.rust && was_line_start && (next_b == b'[' || next_b == b'!') {
                let start = i;
                let mut depth = 0usize;
                i += 1;
                while i < n {
                    if bytes[i] == b'[' {
                        depth += 1;
                    } else if bytes[i] == b']' {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            i += 1;
                            break;
                        }
                    }
                    i += code[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                }
                out.push(HighlightSpan { range: start..i, kind: TokenKind::Comment });
                continue;
            }
            if spec.family == Family::Css && next_b.is_ascii_hexdigit() {
                let start = i;
                i += 1;
                while i < n && bytes[i].is_ascii_hexdigit() {
                    i += 1;
                }
                out.push(HighlightSpan { range: start..i, kind: TokenKind::Number });
                continue;
            }
        }

        // Strings
        if b == b'"' || b == b'\'' || (b == b'`' && spec.family == Family::C) {
            // In Rust, skip lifetime `'a` vs char literal `'x'`
            if spec.rust && b == b'\'' {
                let after = &code[i + 1..];
                let is_char_lit = if after.starts_with('\\') {
                    true
                } else {
                    let mut chars = after.chars();
                    matches!((chars.next(), chars.next()), (Some(_), Some('\'')))
                };
                if !is_char_lit {
                    let start = i;
                    i += 1;
                    while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                        i += 1;
                    }
                    out.push(HighlightSpan { range: start..i, kind: TokenKind::Type });
                    continue;
                }
            }
            let start = i;
            let q = b;
            let triple = (spec.family == Family::Py || spec.family == Family::Toml)
                && i + 2 < n
                && bytes[i + 1] == q
                && bytes[i + 2] == q;
            i += if triple { 3 } else { 1 };
            while i < n {
                if bytes[i] == b'\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                if triple {
                    if i + 2 < n && bytes[i] == q && bytes[i + 1] == q && bytes[i + 2] == q {
                        i += 3;
                        break;
                    }
                } else if bytes[i] == q {
                    i += 1;
                    break;
                } else if bytes[i] == b'\n' && q != b'`' {
                    break;
                }
                i += code[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            }
            // JSON object key check
            let kind = if spec.family == Family::Json {
                let mut k = i;
                while k < n && (bytes[k] == b' ' || bytes[k] == b'\t') {
                    k += 1;
                }
                if k < n && bytes[k] == b':' {
                    TokenKind::Property
                } else {
                    TokenKind::String
                }
            } else {
                TokenKind::String
            };
            out.push(HighlightSpan { range: start..i, kind });
            continue;
        }

        // Numbers
        if b.is_ascii_digit() || (b == b'.' && next_b.is_ascii_digit()) {
            let start = i;
            if b == b'0' && matches!(next_b, b'x' | b'X' | b'b' | b'B' | b'o' | b'O') {
                i += 2;
                while i < n && (bytes[i].is_ascii_hexdigit() || bytes[i] == b'_') {
                    i += 1;
                }
            } else {
                while i < n && (bytes[i].is_ascii_digit() || bytes[i] == b'_' || bytes[i] == b'.') {
                    i += 1;
                }
                if i < n && (bytes[i] == b'e' || bytes[i] == b'E') {
                    i += 1;
                    if i < n && (bytes[i] == b'+' || bytes[i] == b'-') {
                        i += 1;
                    }
                    while i < n && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                while i < n && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'_') {
                    i += 1;
                }
            }
            out.push(HighlightSpan { range: start..i, kind: TokenKind::Number });
            continue;
        }

        // Identifiers / keywords / types / functions / properties
        if b.is_ascii_alphabetic() || b == b'_' || b == b'$' {
            let start = i;
            i += 1;
            while i < n
                && (bytes[i].is_ascii_alphanumeric()
                    || bytes[i] == b'_'
                    || (matches!(spec.family, Family::Sh | Family::Css) && bytes[i] == b'-'))
            {
                i += 1;
            }
            let word = &code[start..i];
            let mut lookahead = i;
            while lookahead < n && (bytes[lookahead] == b' ' || bytes[lookahead] == b'\t') {
                lookahead += 1;
            }
            let next_ch = if lookahead < n { bytes[lookahead] } else { 0 };
            let prev_ch = if start > 0 { bytes[start - 1] } else { 0 };
            let dotted = prev_ch == b'.' && (start < 2 || bytes[start - 2] != b'.');

            let lookup_cow = if spec.nocase {
                word.to_ascii_lowercase()
            } else {
                String::new()
            };
            let key = if spec.nocase { lookup_cow.as_str() } else { word };

            let kind = if spec.family == Family::Json {
                if spec.literals.contains(&key) {
                    Some(TokenKind::Keyword)
                } else {
                    None
                }
            } else if matches!(spec.family, Family::Yaml | Family::Toml) {
                if (spec.family == Family::Yaml && next_ch == b':')
                    || (spec.family == Family::Toml && next_ch == b'=')
                {
                    Some(TokenKind::Property)
                } else if spec.literals.contains(&key) {
                    Some(TokenKind::Keyword)
                } else {
                    None
                }
            } else if spec.family == Family::Css {
                if next_ch == b'(' {
                    Some(TokenKind::Function)
                } else if brace_depth > 0 && next_ch == b':' {
                    Some(TokenKind::Property)
                } else if prev_ch == b'.' || prev_ch == b'#' {
                    Some(TokenKind::Type)
                } else {
                    None
                }
            } else if !dotted && spec.keywords.contains(&key) {
                Some(TokenKind::Keyword)
            } else if spec.literals.contains(&key) {
                Some(TokenKind::Keyword)
            } else if spec.types.contains(&key) {
                Some(TokenKind::Type)
            } else if next_ch == b'(' || (spec.rust && next_ch == b'!' && bytes.get(lookahead + 1) != Some(&b'=')) {
                if spec.rust && next_ch == b'!' {
                    i = lookahead + 1;
                }
                Some(TokenKind::Function)
            } else if spec.capital_types
                && !dotted
                && word.len() >= 2
                && word.as_bytes()[0].is_ascii_uppercase()
                && word.as_bytes()[1].is_ascii_lowercase()
            {
                Some(TokenKind::Type)
            } else if dotted {
                Some(TokenKind::Property)
            } else {
                None
            };

            if let Some(kind) = kind {
                out.push(HighlightSpan { range: start..i, kind });
            }
            continue;
        }

        // Punctuation & operators
        if matches!(b, b'(' | b'[' | b'{') {
            brace_depth += 1;
            out.push(HighlightSpan { range: i..i + 1, kind: TokenKind::Punctuation });
            i += 1;
            continue;
        }
        if matches!(b, b')' | b']' | b'}') {
            brace_depth = brace_depth.saturating_sub(1);
            out.push(HighlightSpan { range: i..i + 1, kind: TokenKind::Punctuation });
            i += 1;
            continue;
        }
        if matches!(b, b';' | b',') {
            out.push(HighlightSpan { range: i..i + 1, kind: TokenKind::Punctuation });
            i += 1;
            continue;
        }
        if matches!(b, b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'!' | b'<' | b'>' | b'&' | b'|' | b'^' | b'~' | b'?' | b':') {
            let start = i;
            i += 1;
            while i < n
                && matches!(bytes[i], b'=' | b'>' | b'<' | b'&' | b'|' | b':' | b'+' | b'-' | b'*')
                && i - start < 3
            {
                i += 1;
            }
            out.push(HighlightSpan { range: start..i, kind: TokenKind::Operator });
            continue;
        }

        // Advance cleanly over any UTF-8 character
        i += code[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_rust_and_python() {
        let rust_spans = highlight_code("pub fn area(r: f64) -> f64 { r * r }", "rust");
        assert!(rust_spans.iter().any(|s| s.kind == TokenKind::Keyword));
        assert!(rust_spans.iter().any(|s| s.kind == TokenKind::Function));
        assert!(rust_spans.iter().any(|s| s.kind == TokenKind::Type));

        let py_spans = highlight_code("# 半径以米计\ndef area(r: float) -> float:\n    return 3.14 * r", "python");
        assert!(py_spans.iter().any(|s| s.kind == TokenKind::Comment));
        assert!(py_spans.iter().any(|s| s.kind == TokenKind::Keyword));
        assert!(py_spans.iter().any(|s| s.kind == TokenKind::Number));
    }
}
