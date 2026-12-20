//! Lightweight syntax highlighting for diff/code views.
//!
//! Design goals: zero new dependencies, low CPU (single-pass tokenizers), low memory
//! (bounded LRU cache keyed by language+text hash). The output is semantic spans; colors
//! are chosen from the active theme at paint time.

use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use egui::Color32;

use super::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    Plain,
    Rust,
    Js,
    Ts,
    Python,
    Go,
    Java,
    C,
    Cpp,
    CSharp,
    Json,
    Toml,
    Yaml,
    Xml,
    Html,
    Css,
    Shell,
    Markdown,
    Sql,
    Ruby,
    Php,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    Type,
    String,
    Comment,
    Number,
    Macro,
    Attr,
    Head,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

pub fn lang_for_path(path: &str) -> Lang {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let ext = name.rsplit('.').next().unwrap_or("");
    match ext {
        "rs" => Lang::Rust,
        "js" | "mjs" | "cjs" | "jsx" => Lang::Js,
        "ts" | "mts" | "cts" | "tsx" => Lang::Ts,
        "py" | "pyw" => Lang::Python,
        "go" => Lang::Go,
        "java" | "kt" | "kts" => Lang::Java,
        "c" | "h" => Lang::C,
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => Lang::Cpp,
        "cs" => Lang::CSharp,
        "json" => Lang::Json,
        "toml" => Lang::Toml,
        "yml" | "yaml" => Lang::Yaml,
        "xml" | "svg" | "xaml" => Lang::Xml,
        "html" | "htm" => Lang::Html,
        "css" | "scss" | "less" => Lang::Css,
        "sh" | "bash" | "zsh" | "ps1" | "psm1" | "bat" | "cmd" => Lang::Shell,
        "md" | "markdown" => Lang::Markdown,
        "sql" => Lang::Sql,
        "rb" => Lang::Ruby,
        "php" => Lang::Php,
        _ => {
            if name == "dockerfile" || name.ends_with("makefile") || name == "cmakelists.txt" {
                Lang::Shell
            } else {
                Lang::Plain
            }
        }
    }
}

pub fn color(kind: Kind) -> Color32 {
    let p = theme::current();
    match kind {
        Kind::Keyword => p.accent,
        Kind::Type => p.lanes[2],
        Kind::String => if p.dark { Color32::from_rgb(206, 145, 120) } else { Color32::from_rgb(163, 21, 21) },
        Kind::Comment => p.text_faint,
        Kind::Number => if p.dark { Color32::from_rgb(181, 206, 168) } else { Color32::from_rgb(9, 134, 88) },
        Kind::Macro => if p.dark { Color32::from_rgb(220, 220, 170) } else { Color32::from_rgb(121, 94, 38) },
        Kind::Attr => p.lanes[6],
        Kind::Head => p.lanes[1],
    }
}

struct Cache {
    map: HashMap<u64, Arc<Vec<Span>>>,
    order: VecDeque<u64>,
    cap: usize,
}

impl Cache {
    fn new(cap: usize) -> Self {
        Self { map: HashMap::new(), order: VecDeque::new(), cap }
    }
    fn get(&mut self, key: u64) -> Option<Arc<Vec<Span>>> {
        self.map.get(&key).cloned()
    }
    fn put(&mut self, key: u64, v: Arc<Vec<Span>>) {
        if self.map.contains_key(&key) {
            return;
        }
        if self.map.len() >= self.cap {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        self.order.push_back(key);
        self.map.insert(key, v);
    }
}

fn cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Cache::new(4096)))
}

fn key(lang: Lang, text: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    lang.hash(&mut h);
    text.hash(&mut h);
    h.finish()
}

pub fn highlight(lang: Lang, text: &str) -> Arc<Vec<Span>> {
    if matches!(lang, Lang::Plain) || text.is_empty() || text.len() > 2000 {
        return Arc::new(Vec::new());
    }
    let k = key(lang, text);
    if let Ok(mut c) = cache().lock() {
        if let Some(v) = c.get(k) {
            return v;
        }
    }
    let spans = Arc::new(compute(lang, text));
    if let Ok(mut c) = cache().lock() {
        c.put(k, spans.clone());
    }
    spans
}

fn is_ident_start(b: u8) -> bool { b.is_ascii_alphabetic() || b == b'_' || b == b'$' }
fn is_ident(b: u8) -> bool { is_ident_start(b) || b.is_ascii_digit() }

fn push(spans: &mut Vec<Span>, start: usize, end: usize, kind: Kind) {
    if end > start { spans.push(Span { start, end, kind }); }
}

fn has(words: &[&str], w: &str) -> bool { words.binary_search(&w).is_ok() }

fn scan_c_like(text: &str, lang: Lang) -> Vec<Span> {
    let (kw, ty, line_cmt, block_cmt, allow_hash_cmt) = match lang {
        Lang::Rust => (&KW_RUST[..], &TY_RUST[..], "//", true, false),
        Lang::Js => (&KW_JS[..], &TY_JS[..], "//", true, false),
        Lang::Ts => (&KW_TS[..], &TY_TS[..], "//", true, false),
        Lang::Go => (&KW_GO[..], &TY_GO[..], "//", true, false),
        Lang::Java => (&KW_JAVA[..], &TY_JAVA[..], "//", true, false),
        Lang::C => (&KW_C[..], &TY_C[..], "//", true, false),
        Lang::Cpp => (&KW_CPP[..], &TY_CPP[..], "//", true, false),
        Lang::CSharp => (&KW_CS[..], &TY_CS[..], "//", true, false),
        Lang::Php => (&KW_PHP[..], &TY_PHP[..], "//", true, true),
        _ => (&KW_JS[..], &TY_JS[..], "//", true, false),
    };
    let b = text.as_bytes();
    let mut i = 0;
    let mut spans = Vec::new();
    while i < b.len() {
        if block_cmt && i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
            let mut j = i + 2;
            while j + 1 < b.len() && !(b[j] == b'*' && b[j + 1] == b'/') { j += 1; }
            j = (j + 2).min(b.len());
            push(&mut spans, i, j, Kind::Comment); i = j; continue;
        }
        if i + line_cmt.len() <= b.len() && &text[i..i + line_cmt.len()] == line_cmt {
            push(&mut spans, i, b.len(), Kind::Comment); break;
        }
        if allow_hash_cmt && b[i] == b'#' {
            push(&mut spans, i, b.len(), Kind::Comment); break;
        }
        if b[i] == b'"' || b[i] == 0x27 || b[i] == b'`' {
            let q = b[i]; let mut j = i + 1;
            while j < b.len() {
                if b[j] == b'\\' { j = (j + 2).min(b.len()); continue; }
                if b[j] == q { j += 1; break; }
                j += 1;
            }
            push(&mut spans, i, j, Kind::String); i = j; continue;
        }
        if b[i].is_ascii_digit() || (b[i] == b'.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'.' || b[j] == b'x' || b[j] == b'X') { j += 1; }
            push(&mut spans, i, j, Kind::Number); i = j; continue;
        }
        if lang == Lang::Rust && b[i] == b'#' && i + 1 < b.len() && b[i + 1] == b'[' {
            let mut j = i + 2;
            while j < b.len() && b[j] != b']' { j += 1; }
            push(&mut spans, i, (j + 1).min(b.len()), Kind::Attr); i = (j + 1).min(b.len()); continue;
        }
        if (lang == Lang::Java || lang == Lang::CSharp || lang == Lang::Ts) && b[i] == b'@' {
            let mut j = i + 1; while j < b.len() && is_ident(b[j]) { j += 1; }
            push(&mut spans, i, j, Kind::Attr); i = j; continue;
        }
        if is_ident_start(b[i]) {
            let mut j = i + 1; while j < b.len() && is_ident(b[j]) { j += 1; }
            let w = &text[i..j];
            if has(kw, w) { push(&mut spans, i, j, Kind::Keyword); }
            else if has(ty, w) { push(&mut spans, i, j, Kind::Type); }
            else if lang == Lang::Rust && j < b.len() && b[j] == b'!' { push(&mut spans, i, j + 1, Kind::Macro); j += 1; }
            else if w.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) && w.len() > 1 { push(&mut spans, i, j, Kind::Type); }
            i = j; continue;
        }
        i += 1;
    }
    spans
}

fn scan_hash_lang(text: &str, lang: Lang) -> Vec<Span> {
    let (kw, ty) = match lang {
        Lang::Python => (&KW_PY[..], &TY_PY[..]),
        Lang::Ruby => (&KW_RUBY[..], &TY_PY[..]),
        Lang::Shell => (&KW_SH[..], &[] as &[&str]),
        Lang::Yaml => (&KW_YAML[..], &[] as &[&str]),
        Lang::Toml => (&KW_TOML[..], &[] as &[&str]),
        _ => (&[] as &[&str], &[] as &[&str]),
    };
    let b = text.as_bytes();
    let mut i = 0;
    let mut spans = Vec::new();
    let trimmed = text.trim_start();
    if matches!(lang, Lang::Yaml | Lang::Toml | Lang::Shell) && trimmed.starts_with('#') {
        let s = text.find('#').unwrap_or(0);
        push(&mut spans, s, b.len(), Kind::Comment);
        return spans;
    }
    if lang == Lang::Markdown {
        if trimmed.starts_with('#') { push(&mut spans, 0, b.len(), Kind::Head); return spans; }
    }
    while i < b.len() {
        if b[i] == b'#' && lang != Lang::Markdown {
            // python/shell/yaml comment
            if lang == Lang::Python || lang == Lang::Shell || lang == Lang::Ruby || lang == Lang::Yaml || lang == Lang::Toml {
                push(&mut spans, i, b.len(), Kind::Comment); break;
            }
        }
        if b[i] == b'"' || b[i] == 0x27 {
            let q = b[i]; let mut j = i + 1;
            let triple = j + 1 < b.len() && b[j] == q && b[j + 1] == q;
            if triple {
                j += 2;
                while j + 2 < b.len() && !(b[j] == q && b[j + 1] == q && b[j + 2] == q) { j += 1; }
                j = (j + 3).min(b.len());
            } else {
                while j < b.len() {
                    if b[j] == b'\\' { j = (j + 2).min(b.len()); continue; }
                    if b[j] == q { j += 1; break; }
                    j += 1;
                }
            }
            push(&mut spans, i, j, Kind::String); i = j; continue;
        }
        if b[i].is_ascii_digit() {
            let mut j = i + 1; while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'.') { j += 1; }
            push(&mut spans, i, j, Kind::Number); i = j; continue;
        }
        if (lang == Lang::Yaml || lang == Lang::Toml) && (b[i] == b':' || b[i] == b'=') {
            // highlight key before ':'/'=' on simple lines
        }
        if is_ident_start(b[i]) || (lang == Lang::Shell && b[i] == b'-') {
            let mut j = i + 1; while j < b.len() && (is_ident(b[j]) || (lang == Lang::Shell && b[j] == b'-')) { j += 1; }
            let w = &text[i..j];
            if has(kw, w) { push(&mut spans, i, j, Kind::Keyword); }
            else if has(ty, w) { push(&mut spans, i, j, Kind::Type); }
            else if lang == Lang::Shell && b[i] == b'$' { push(&mut spans, i, j, Kind::Attr); }
            i = j.max(i + 1); continue;
        }
        if lang == Lang::Yaml && b[i] == b'-' && (i + 1 == b.len() || b[i + 1] == b' ') { push(&mut spans, i, i + 1, Kind::Keyword); i += 1; continue; }
        if lang == Lang::Shell && b[i] == b'$' { let mut j = i + 1; while j < b.len() && (is_ident(b[j]) || b[j]==b'{' || b[j]==b'}' || b[j]==b'?' || b[j]==b'!') { j += 1; } push(&mut spans, i, j, Kind::Attr); i = j.max(i+1); continue; }
        i += 1;
    }
    // YAML/TOML key highlighting: `key:` or `key =`
    if lang == Lang::Yaml || lang == Lang::Toml {
        let sep = if lang == Lang::Yaml { ':' } else { '=' };
        if let Some(pos) = text.find(sep) {
            let (k, _) = text.split_at(pos);
            let ks = k.trim_start();
            let start = text.len() - k.len() + (k.len() - ks.len());
            let end = start + ks.trim_end().len();
            if !ks.is_empty() && ks.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.' ) {
                spans.insert(0, Span { start, end, kind: Kind::Attr });
            }
        }
    }
    spans
}




fn scan_markup(text: &str, lang: Lang) -> Vec<Span> {
    let b = text.as_bytes();
    let mut i = 0;
    let mut spans = Vec::new();
    if lang == Lang::Markdown {
        let t = text.trim_start();
        if t.starts_with('#') { push(&mut spans, 0, b.len(), Kind::Head); return spans; }
        if t.starts_with("```") { push(&mut spans, 0, b.len(), Kind::Macro); return spans; }
    }
    while i < b.len() {
        if lang == Lang::Xml || lang == Lang::Html {
            if i + 3 < b.len() && &text[i..i+4] == "<!--" {
                let mut j = i + 4;
                while j + 2 < b.len() && &text[j..j+3] != "-->" { j += 1; }
                j = (j + 3).min(b.len());
                push(&mut spans, i, j, Kind::Comment); i = j; continue;
            }
            if b[i] == b'<' {
                let mut j = i + 1;
                while j < b.len() && b[j] != b'>' {
                    if b[j] == b'"' || b[j] == 0x27 {
                        let q = b[j]; let s0 = j; j += 1; while j < b.len() && b[j] != q { j += 1; } j = (j+1).min(b.len());
                        push(&mut spans, s0, j, Kind::String); continue;
                    }
                    j += 1;
                }
                let end = (j + 1).min(b.len());
                let mut k = i + 1;
                if k < end && (b[k] == b'/' || b[k] == b'!' || b[k] == b'?') { k += 1; }
                let name_start = k;
                while k < end && (b[k].is_ascii_alphanumeric() || b[k] == b'-' || b[k] == b':' || b[k] == b'_') { k += 1; }
                push(&mut spans, i, i + 1, Kind::Keyword);
                push(&mut spans, name_start, k, Kind::Keyword);
                if end > 0 && b[end - 1] == b'>' { push(&mut spans, end - 1, end, Kind::Keyword); }
                i = end; continue;
            }
        }
        i += 1;
    }
    spans
}

fn scan_json(text: &str) -> Vec<Span> {
    let b = text.as_bytes();
    let mut i = 0;
    let mut spans = Vec::new();
    while i < b.len() {
        if b[i] == b'"' {
            let mut j = i + 1;
            while j < b.len() {
                if b[j] == b'\\' { j = (j + 2).min(b.len()); continue; }
                if b[j] == b'"' { j += 1; break; }
                j += 1;
            }
            let mut k = j;
            while k < b.len() && b[k].is_ascii_whitespace() { k += 1; }
            let kind = if k < b.len() && b[k] == b':' { Kind::Attr } else { Kind::String };
            push(&mut spans, i, j, kind); i = j; continue;
        }
        if b[i].is_ascii_digit() || (b[i] == b'-' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            let mut j = i + 1; while j < b.len() && (b[j].is_ascii_alphanumeric() || matches!(b[j], b'.'|b'+'|b'-'|b'e'|b'E')) { j += 1; }
            push(&mut spans, i, j, Kind::Number); i = j; continue;
        }
        if is_ident_start(b[i]) {
            let mut j = i + 1; while j < b.len() && is_ident(b[j]) { j += 1; }
            let w = &text[i..j];
            if matches!(w, "true" | "false" | "null") { push(&mut spans, i, j, Kind::Keyword); }
            i = j; continue;
        }
        i += 1;
    }
    spans
}

fn scan_sql(text: &str) -> Vec<Span> {
    let b = text.as_bytes();
    let mut i = 0;
    let mut spans = Vec::new();
    while i < b.len() {
        if i + 1 < b.len() && b[i] == b'-' && b[i + 1] == b'-' { push(&mut spans, i, b.len(), Kind::Comment); break; }
        if b[i] == b'#' { push(&mut spans, i, b.len(), Kind::Comment); break; }
        if b[i] == 0x27 || b[i] == b'"' {
            let q = b[i]; let mut j = i + 1; while j < b.len() { if b[j] == q { j += 1; break; } j += 1; }
            push(&mut spans, i, j, Kind::String); i = j; continue;
        }
        if b[i].is_ascii_digit() { let mut j = i + 1; while j < b.len() && (b[j].is_ascii_digit() || b[j]==b'.') { j+=1; } push(&mut spans,i,j,Kind::Number); i=j; continue; }
        if is_ident_start(b[i]) {
            let mut j = i + 1; while j < b.len() && is_ident(b[j]) { j += 1; }
            let w = &text[i..j];
            let up = w.to_ascii_uppercase();
            if has(&KW_SQL[..], &up.to_ascii_lowercase()) || has(&KW_SQL_UP[..], up.as_str()) { push(&mut spans, i, j, Kind::Keyword); }
            i = j; continue;
        }
        i += 1;
    }
    spans
}

fn compute(lang: Lang, text: &str) -> Vec<Span> {
    match lang {
        Lang::Plain => Vec::new(),
        Lang::Rust | Lang::Js | Lang::Ts | Lang::Go | Lang::Java | Lang::C | Lang::Cpp | Lang::CSharp | Lang::Php => scan_c_like(text, lang),
        Lang::Python | Lang::Ruby | Lang::Shell | Lang::Yaml | Lang::Toml | Lang::Markdown => scan_hash_lang(text, lang),
        Lang::Json => scan_json(text),
        Lang::Xml | Lang::Html | Lang::Css => scan_markup(text, lang),
        Lang::Sql => scan_sql(text),
    }
}

// Keyword tables (sorted for binary_search)
const KW_RUST: &[&str] = &["Self","as","async","await","break","const","continue","crate","dyn","else","enum","extern","false","fn","for","if","impl","in","let","loop","match","mod","move","mut","pub","ref","return","self","static","struct","super","trait","true","type","unsafe","use","where","while"];
const TY_RUST: &[&str] = &["Arc","BTreeMap","BTreeSet","Box","HashMap","HashSet","Mutex","Option","Rc","Result","String","Vec","bool","char","f32","f64","i16","i32","i64","i8","isize","str","u16","u32","u64","u8","usize"];
const KW_JS: &[&str] = &["async","await","break","case","catch","class","const","continue","default","delete","do","else","export","extends","false","finally","for","function","if","import","in","instanceof","let","new","null","return","static","super","switch","this","throw","true","try","typeof","undefined","var","void","while","yield"];
const TY_JS: &[&str] = &["Array","Date","Error","Map","Number","Object","Promise","Set","String"];
const KW_TS: &[&str] = &["abstract","any","as","async","await","break","case","catch","class","const","continue","declare","default","delete","do","else","enum","export","extends","false","finally","for","from","function","if","implements","import","in","infer","instanceof","interface","keyof","let","module","namespace","never","new","null","private","protected","public","readonly","return","static","super","switch","this","throw","true","try","type","typeof","undefined","unknown","var","void","while","yield"];
const TY_TS: &[&str] = &["Array","Date","Error","Map","Number","Object","Promise","Record","Set","String","boolean","number","string"];
const KW_GO: &[&str] = &["break","case","chan","const","continue","default","defer","else","fallthrough","false","for","func","go","goto","if","import","interface","map","nil","package","range","return","select","struct","switch","true","type","var"];
const TY_GO: &[&str] = &["bool","byte","error","float32","float64","int","int16","int32","int64","int8","rune","string","uint","uint16","uint32","uint64","uint8"];
const KW_JAVA: &[&str] = &["abstract","assert","break","case","catch","class","continue","default","do","else","enum","extends","false","final","finally","for","if","implements","import","instanceof","interface","native","new","null","package","private","protected","public","return","static","super","switch","synchronized","this","throw","throws","transient","true","try","void","volatile","while"];
const TY_JAVA: &[&str] = &["Boolean","Integer","Long","Object","String","boolean","byte","char","double","float","int","long","short"];
const KW_C: &[&str] = &["break","case","const","continue","default","do","else","enum","extern","for","goto","if","inline","register","return","sizeof","static","struct","switch","typedef","union","volatile","while"];
const TY_C: &[&str] = &["bool","char","double","float","int","long","short","signed","size_t","unsigned","void"];
const KW_CPP: &[&str] = &["auto","break","case","catch","class","const","constexpr","continue","default","delete","do","else","enum","explicit","export","extern","false","for","friend","goto","if","inline","namespace","new","noexcept","nullptr","operator","override","private","protected","public","return","sizeof","static","struct","switch","template","this","throw","true","try","typedef","typename","using","virtual","volatile","while"];
const TY_CPP: &[&str] = &["bool","char","double","float","int","long","short","signed","size_t","std","string","unsigned","void"];
const KW_CS: &[&str] = &["abstract","as","async","await","base","break","case","catch","class","const","continue","default","delegate","do","else","enum","event","explicit","extern","false","finally","for","foreach","if","implicit","in","interface","internal","is","lock","namespace","new","null","operator","out","override","params","private","protected","public","readonly","ref","return","sealed","static","struct","switch","this","throw","true","try","typeof","using","var","virtual","void","volatile","while"];
const TY_CS: &[&str] = &["Dictionary","List","String","Task","bool","byte","char","decimal","double","float","int","long","object","short","string","uint","ulong","ushort"];
const KW_PHP: &[&str] = &["abstract","as","break","case","catch","class","const","continue","declare","default","do","echo","else","elseif","extends","false","final","finally","fn","for","foreach","function","if","implements","include","interface","match","namespace","new","null","private","protected","public","return","static","switch","throw","trait","true","try","use","while","yield"];
const TY_PHP: &[&str] = &["array","bool","float","int","iterable","mixed","object","string","void"];
const KW_PY: &[&str] = &["False","None","True","and","as","assert","async","await","break","class","continue","def","del","elif","else","except","finally","for","from","global","if","import","in","is","lambda","nonlocal","not","or","pass","raise","return","try","while","with","yield"];
const TY_PY: &[&str] = &["bool","dict","float","int","list","object","set","str","tuple"];
const KW_RUBY: &[&str] = &["begin","break","class","def","do","else","elsif","end","ensure","false","for","if","in","module","next","nil","redo","rescue","retry","return","self","super","then","true","unless","until","when","while","yield"];
const KW_SH: &[&str] = &["case","do","done","elif","else","esac","exit","export","fi","for","function","if","in","local","return","select","then","until","while"];
const KW_YAML: &[&str] = &["false","no","null","off","on","true","yes"];
const KW_TOML: &[&str] = &["false","true"];
const KW_SQL: &[&str] = &["all","and","as","asc","between","by","case","create","delete","desc","distinct","drop","exists","from","group","having","in","inner","insert","into","is","join","left","like","limit","not","null","on","or","order","outer","right","select","set","table","then","union","update","values","where"];
const KW_SQL_UP: &[&str] = &["ALL","AND","AS","ASC","BETWEEN","BY","CASE","CREATE","DELETE","DESC","DISTINCT","DROP","EXISTS","FROM","GROUP","HAVING","IN","INNER","INSERT","INTO","IS","JOIN","LEFT","LIKE","LIMIT","NOT","NULL","ON","OR","ORDER","OUTER","RIGHT","SELECT","SET","TABLE","THEN","UNION","UPDATE","VALUES","WHERE"];
