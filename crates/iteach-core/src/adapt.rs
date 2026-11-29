//! Adaptation automatique de documents (Word, texte, Markdown, HTML) selon les profils.
//!
//! Le document de l'enseignant est lu dans une structure neutre ([`Doc`]), puis
//! rendu en HTML A4 imprimable avec les adaptations d'un profil ([`Adaptation`]) :
//! le contenu n'est jamais modifié (seule la présentation change, des
//! pictogrammes et des cases à cocher étant ajoutés).

use crate::i18n::{tr, Lang};
use crate::learning::Adaptation;
use std::collections::HashMap;
use std::io::{Cursor, Read};

/// Taille décompressée maximale d'une partie d'un .docx (et d'un fichier texte).
const MAX_UNCOMPRESSED: u64 = 20 * 1024 * 1024;

// ───────────────────────── Modèle neutre ─────────────────────────

/// Morceau de texte avec sa mise en forme.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// Couleur `#rrggbb` (minuscules) si le texte est coloré.
    pub color: Option<String>,
}

impl Span {
    pub fn plain(text: &str) -> Span {
        Span {
            text: text.to_string(),
            ..Span::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading(u8, Vec<Span>),
    Paragraph(Vec<Span>),
    ListItem {
        ordered: bool,
        depth: u8,
        spans: Vec<Span>,
    },
    Table(Vec<Vec<String>>),
    /// Saut de page explicite.
    Break,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doc {
    pub title: String,
    pub blocks: Vec<Block>,
}

fn plain_text(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

fn same_fmt(a: &Span, b: &Span) -> bool {
    a.bold == b.bold && a.italic == b.italic && a.underline == b.underline && a.color == b.color
}

/// Ajoute un morceau de texte en fusionnant avec le précédent si la mise en forme est identique.
fn push_span(spans: &mut Vec<Span>, span: Span) {
    if span.text.is_empty() {
        return;
    }
    if let Some(last) = spans.last_mut() {
        if same_fmt(last, &span) {
            last.text.push_str(&span.text);
            return;
        }
    }
    spans.push(span);
}

fn trim_spans(spans: &mut Vec<Span>) {
    while let Some(first) = spans.first_mut() {
        first.text = first.text.trim_start().to_string();
        if first.text.is_empty() {
            spans.remove(0);
        } else {
            break;
        }
    }
    while let Some(last) = spans.last_mut() {
        last.text = last.text.trim_end().to_string();
        if last.text.is_empty() {
            spans.pop();
        } else {
            break;
        }
    }
}

fn first_heading_title(blocks: &[Block]) -> String {
    blocks
        .iter()
        .find_map(|b| match b {
            Block::Heading(_, s) => Some(plain_text(s).trim().to_string()),
            _ => None,
        })
        .unwrap_or_default()
}

// ───────────────────────── XML / HTML tolérant ─────────────────────────

enum Tok<'a> {
    Open {
        name: String,
        attrs: &'a str,
        self_close: bool,
    },
    Close(String),
    Text(&'a str),
}

/// Découpe tolérante en balises et textes (noms en minuscules). Ignore commentaires,
/// déclarations, et le contenu de `<script>` / `<style>`.
fn tokenize(s: &str) -> Vec<Tok<'_>> {
    let lower = s.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let Some(p) = s[i..].find('<') else {
            out.push(Tok::Text(&s[i..]));
            break;
        };
        if p > 0 {
            out.push(Tok::Text(&s[i..i + p]));
        }
        let j = i + p;
        let rest = &s[j..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(s.len(), |e| j + e + 3);
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") {
            i = rest.find('>').map_or(s.len(), |e| j + e + 1);
            continue;
        }
        // fin de balise en respectant les guillemets
        let mut quote: Option<char> = None;
        let mut end = None;
        for (k, c) in rest.char_indices().skip(1) {
            match (quote, c) {
                (Some(q), c) if c == q => quote = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => quote = Some(c),
                (None, '>') => {
                    end = Some(k);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            // « < » isolé : texte
            out.push(Tok::Text(rest));
            break;
        };
        let inner = &rest[1..end];
        i = j + end + 1;
        if let Some(name) = inner.strip_prefix('/') {
            out.push(Tok::Close(name.trim().to_ascii_lowercase()));
            continue;
        }
        let self_close = inner.ends_with('/');
        let inner = inner.trim_end_matches('/');
        let name_end = inner
            .find(|c: char| c.is_whitespace())
            .unwrap_or(inner.len());
        let name = inner[..name_end].to_ascii_lowercase();
        if (name == "script" || name == "style") && !self_close {
            let close = format!("</{name}");
            i = match lower[i..].find(&close) {
                Some(e) => lower[i + e..].find('>').map_or(s.len(), |g| i + e + g + 1),
                None => s.len(),
            };
            continue;
        }
        out.push(Tok::Open {
            name,
            attrs: &inner[name_end..],
            self_close,
        });
    }
    out
}

/// Valeur d'un attribut (insensible à la casse du nom), entités décodées.
fn attr(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let pat = format!("{name}=");
    let mut from = 0;
    while let Some(p) = lower[from..].find(&pat) {
        let pos = from + p;
        let ok = pos == 0 || lower[..pos].ends_with(|c: char| c.is_whitespace());
        if ok {
            let v = attrs[pos + pat.len()..].trim_start();
            let val = match v.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let body = &v[1..];
                    &body[..body.find(q).unwrap_or(body.len())]
                }
                _ => &v[..v.find(char::is_whitespace).unwrap_or(v.len())],
            };
            return Some(decode_entities(val));
        }
        from = pos + pat.len();
    }
    None
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let decoded = rest[1..]
            .find(';')
            .filter(|&e| e <= 10)
            .and_then(|e| entity(&rest[1..1 + e]).map(|c| (c, e + 2)));
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(num) = name.strip_prefix('#') {
        let code = match num.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16).ok()?,
            None => num.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "copy" => '©',
        "hellip" => '…',
        "laquo" => '«',
        "raquo" => '»',
        "eacute" => 'é',
        "egrave" => 'è',
        "ecirc" => 'ê',
        "agrave" => 'à',
        "ccedil" => 'ç',
        "euro" => '€',
        "rsquo" => '’',
        "lsquo" => '‘',
        "ndash" => '–',
        "mdash" => '—',
        _ => return None,
    })
}

fn norm_hex(c: &str) -> Option<String> {
    let c = c.trim().trim_start_matches('#').to_ascii_lowercase();
    match c.as_str() {
        "red" => return Some("#ff0000".into()),
        "green" => return Some("#008000".into()),
        "blue" => return Some("#0000ff".into()),
        "black" => return Some("#000000".into()),
        _ => {}
    }
    (c.len() == 6 && c.chars().all(|x| x.is_ascii_hexdigit())).then(|| format!("#{c}"))
}

// ───────────────────────── .docx ─────────────────────────

fn read_entry<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Option<String>, String> {
    let entry = match zip.by_name(name) {
        Ok(e) => e,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(format!("invalid docx: {e}")),
    };
    if entry.size() > MAX_UNCOMPRESSED {
        return Err("too large".into());
    }
    if entry.size() > 1024 * 1024 && entry.size() > entry.compressed_size().max(1) * 200 {
        return Err("zip bomb".into());
    }
    let mut buf = Vec::new();
    entry
        .take(MAX_UNCOMPRESSED + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("invalid docx: {e}"))?;
    if buf.len() as u64 > MAX_UNCOMPRESSED {
        return Err("too large".into());
    }
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

/// Formats de numérotation : (numId → abstractNumId, (abstractNumId, niveau) → format).
fn parse_numbering(xml: &str) -> (HashMap<String, String>, HashMap<(String, u8), String>) {
    let mut nums = HashMap::new();
    let mut fmts = HashMap::new();
    let (mut cur_abs, mut cur_num, mut cur_lvl) = (String::new(), String::new(), 0u8);
    for t in tokenize(xml) {
        if let Tok::Open { name, attrs, .. } = t {
            let val = attr(attrs, "w:val").unwrap_or_default();
            match name.as_str() {
                "w:abstractnum" => cur_abs = attr(attrs, "w:abstractnumid").unwrap_or_default(),
                "w:lvl" => {
                    cur_lvl = attr(attrs, "w:ilvl")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0)
                }
                "w:numfmt" => {
                    fmts.insert((cur_abs.clone(), cur_lvl), val);
                }
                "w:num" => cur_num = attr(attrs, "w:numid").unwrap_or_default(),
                "w:abstractnumid" => {
                    nums.insert(cur_num.clone(), val);
                }
                _ => {}
            }
        }
    }
    (nums, fmts)
}

fn heading_level(style: &str) -> Option<u8> {
    let s: String = style
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '_'))
        .collect();
    for prefix in [
        "heading",
        "titre",
        "kop",
        "überschrift",
        "uberschrift",
        "title",
        "titel",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            if rest.is_empty() {
                return Some(1);
            }
            if rest.chars().all(|c| c.is_ascii_digit()) {
                return rest.parse::<u8>().ok().map(|n| n.clamp(1, 6));
            }
        }
    }
    None
}

fn docx_blocks(
    xml: &str,
    nums: &HashMap<String, String>,
    fmts: &HashMap<(String, u8), String>,
) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut tbl_depth = 0usize;
    let mut rows: Vec<Vec<String>> = vec![];
    let mut row: Vec<String> = vec![];
    let mut cell: Vec<String> = vec![];
    // état du paragraphe
    let (mut in_p, mut in_ppr, mut in_r, mut in_rpr, mut in_t) =
        (false, false, false, false, false);
    let mut style = String::new();
    let mut numbered = false;
    let mut num_id = String::new();
    let mut ilvl = 0u8;
    let mut page_break = false;
    let mut spans: Vec<Span> = vec![];
    let mut fmt = Span::default();
    for t in tokenize(xml) {
        match t {
            Tok::Open {
                name,
                attrs,
                self_close,
            } => {
                let val = attr(attrs, "w:val");
                let on = |v: &Option<String>| {
                    !matches!(v.as_deref(), Some("0" | "false" | "off" | "none"))
                };
                match name.as_str() {
                    "w:p" => {
                        in_p = true;
                        style.clear();
                        numbered = false;
                        num_id.clear();
                        ilvl = 0;
                        page_break = false;
                        spans.clear();
                    }
                    "w:ppr" => in_ppr = !self_close,
                    "w:pstyle" if in_ppr => style = val.unwrap_or_default(),
                    "w:numpr" if in_ppr => numbered = true,
                    "w:ilvl" if in_ppr => ilvl = val.and_then(|v| v.parse().ok()).unwrap_or(0),
                    "w:numid" if in_ppr => {
                        if val.as_deref() == Some("0") {
                            numbered = false;
                        }
                        num_id = val.unwrap_or_default();
                    }
                    "w:r" => {
                        in_r = !self_close;
                        fmt = Span::default();
                    }
                    "w:rpr" if in_r => in_rpr = !self_close,
                    "w:b" if in_rpr => fmt.bold = on(&val),
                    "w:i" if in_rpr => fmt.italic = on(&val),
                    "w:u" if in_rpr => fmt.underline = on(&val),
                    "w:color" if in_rpr => {
                        fmt.color = val.filter(|v| v != "auto").and_then(|v| norm_hex(&v));
                    }
                    "w:t" => in_t = !self_close,
                    "w:tab" if in_p => push_span(
                        &mut spans,
                        Span {
                            text: " ".into(),
                            ..fmt.clone()
                        },
                    ),
                    "w:br" | "w:cr" if in_p => {
                        if attr(attrs, "w:type").as_deref() == Some("page") {
                            page_break = true;
                        } else {
                            push_span(
                                &mut spans,
                                Span {
                                    text: "\n".into(),
                                    ..fmt.clone()
                                },
                            );
                        }
                    }
                    "w:tbl" => {
                        tbl_depth += 1;
                        if tbl_depth == 1 {
                            rows.clear();
                        }
                    }
                    "w:tr" if tbl_depth == 1 => row.clear(),
                    "w:tc" if tbl_depth == 1 => cell.clear(),
                    _ => {}
                }
            }
            Tok::Close(name) => match name.as_str() {
                "w:ppr" => in_ppr = false,
                "w:r" => in_r = false,
                "w:rpr" => in_rpr = false,
                "w:t" => in_t = false,
                "w:tc" if tbl_depth == 1 => row.push(cell.join(" ")),
                "w:tr" if tbl_depth == 1 => rows.push(std::mem::take(&mut row)),
                "w:tbl" => {
                    tbl_depth = tbl_depth.saturating_sub(1);
                    if tbl_depth == 0 && !rows.is_empty() {
                        blocks.push(Block::Table(std::mem::take(&mut rows)));
                    }
                }
                "w:p" if in_p => {
                    in_p = false;
                    let mut sp = std::mem::take(&mut spans);
                    trim_spans(&mut sp);
                    if tbl_depth > 0 {
                        if !sp.is_empty() {
                            cell.push(plain_text(&sp));
                        }
                    } else if !sp.is_empty() {
                        let ls = style.to_lowercase();
                        let level = heading_level(&style);
                        let list_style =
                            ls.starts_with("listnumber") || ls.starts_with("listbullet");
                        if let Some(l) = level {
                            blocks.push(Block::Heading(l, sp));
                        } else if numbered || list_style {
                            let ordered = if ls.starts_with("listnumber") {
                                true
                            } else if ls.starts_with("listbullet") {
                                false
                            } else {
                                nums.get(&num_id)
                                    .and_then(|abs| fmts.get(&(abs.clone(), ilvl)))
                                    .is_some_and(|f| f != "bullet" && f != "none")
                            };
                            blocks.push(Block::ListItem {
                                ordered,
                                depth: ilvl.min(8),
                                spans: sp,
                            });
                        } else {
                            blocks.push(Block::Paragraph(sp));
                        }
                    }
                    if page_break && tbl_depth == 0 {
                        blocks.push(Block::Break);
                    }
                }
                _ => {}
            },
            Tok::Text(t) => {
                if in_t && in_p {
                    push_span(
                        &mut spans,
                        Span {
                            text: decode_entities(t),
                            ..fmt.clone()
                        },
                    );
                }
            }
        }
    }
    blocks
}

/// Lit un fichier Word (.docx).
pub fn parse_docx(bytes: &[u8]) -> Result<Doc, String> {
    let mut zip =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("invalid docx: {e}"))?;
    let xml = read_entry(&mut zip, "word/document.xml")?
        .ok_or_else(|| "invalid docx: word/document.xml missing".to_string())?;
    let (nums, fmts) = match read_entry(&mut zip, "word/numbering.xml") {
        Ok(Some(n)) => parse_numbering(&n),
        _ => Default::default(),
    };
    let blocks = docx_blocks(&xml, &nums, &fmts);
    let mut title = String::new();
    if let Ok(Some(core)) = read_entry(&mut zip, "docProps/core.xml") {
        if let (Some(a), Some(b)) = (core.find("<dc:title>"), core.find("</dc:title>")) {
            if b > a + 10 {
                title = decode_entities(core[a + 10..b].trim());
            }
        }
    }
    if title.is_empty() {
        title = first_heading_title(&blocks);
    }
    Ok(Doc { title, blocks })
}

// ───────────────────────── Texte / Markdown ─────────────────────────

fn list_marker(line: &str) -> Option<(bool, &str)> {
    for m in ["- ", "* ", "+ ", "• "] {
        if let Some(r) = line.strip_prefix(m) {
            return Some((false, r));
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && digits <= 3 {
        let rest = &line[digits..];
        for m in [". ", ") "] {
            if let Some(r) = rest.strip_prefix(m) {
                return Some((true, r));
            }
        }
    }
    None
}

fn clean_text(text: &str) -> String {
    text.trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

/// Texte brut : paragraphes séparés par des lignes vides, listes « - », « * », « 1. ».
pub fn parse_text(text: &str) -> Doc {
    let text = clean_text(text);
    let mut blocks = vec![];
    let mut para: Vec<&str> = vec![];
    let flush = |para: &mut Vec<&str>, blocks: &mut Vec<Block>| {
        if !para.is_empty() {
            blocks.push(Block::Paragraph(vec![Span::plain(&para.join("\n"))]));
            para.clear();
        }
    };
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            flush(&mut para, &mut blocks);
        } else if let Some((ordered, rest)) = list_marker(t) {
            flush(&mut para, &mut blocks);
            let indent = line.len() - line.trim_start().len();
            blocks.push(Block::ListItem {
                ordered,
                depth: (indent / 2).min(8) as u8,
                spans: vec![Span::plain(rest.trim())],
            });
        } else {
            para.push(t);
        }
    }
    flush(&mut para, &mut blocks);
    Doc {
        title: String::new(),
        blocks,
    }
}

fn inline_md(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let mut spans = vec![];
    let (mut bold, mut italic) = (false, false);
    let mut buf = String::new();
    let mut i = 0;
    let mut emit = |buf: &mut String, bold: bool, italic: bool| {
        push_span(
            &mut spans,
            Span {
                text: std::mem::take(buf),
                bold,
                italic,
                ..Span::default()
            },
        );
    };
    while i < chars.len() {
        let c = chars[i];
        if c == '*' {
            let double = chars.get(i + 1) == Some(&'*');
            let len = if double { 2 } else { 1 };
            let next = chars.get(i + len).copied();
            let prev = if i > 0 { Some(chars[i - 1]) } else { None };
            let active = if double { bold } else { italic };
            let can_open = next.is_some_and(|n| !n.is_whitespace());
            let can_close = prev.is_some_and(|p| !p.is_whitespace());
            if (!active && can_open) || (active && can_close) {
                emit(&mut buf, bold, italic);
                if double {
                    bold = !bold;
                } else {
                    italic = !italic;
                }
                i += len;
                continue;
            }
        }
        if c != '`' {
            buf.push(c);
        }
        i += 1;
    }
    emit(&mut buf, bold, italic);
    spans
}

/// Markdown : titres `#`, listes, **gras**, *italique*, tableaux `|`.
pub fn parse_markdown(text: &str) -> Doc {
    let text = clean_text(text).replace('\t', "  ");
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = vec![];
    let mut para: Vec<&str> = vec![];
    let flush = |para: &mut Vec<&str>, blocks: &mut Vec<Block>| {
        if !para.is_empty() {
            blocks.push(Block::Paragraph(inline_md(&para.join(" "))));
            para.clear();
        }
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim();
        i += 1;
        if t.is_empty() {
            flush(&mut para, &mut blocks);
        } else if t.starts_with('|') {
            flush(&mut para, &mut blocks);
            let mut rows = vec![];
            let mut cur = t.to_string();
            loop {
                let inner = cur.trim().trim_start_matches('|').trim_end_matches('|');
                let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
                let sep = cells
                    .iter()
                    .all(|c| !c.is_empty() && c.chars().all(|x| matches!(x, '-' | ':' | ' ')));
                if !sep {
                    rows.push(
                        cells
                            .iter()
                            .map(|c| plain_text(&inline_md(c)))
                            .collect::<Vec<_>>(),
                    );
                }
                if i < lines.len() && lines[i].trim().starts_with('|') {
                    cur = lines[i].to_string();
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::Table(rows));
        } else if t.starts_with('#') {
            let n = t.chars().take_while(|&c| c == '#').count();
            if n <= 6 && t[n..].starts_with(' ') {
                flush(&mut para, &mut blocks);
                blocks.push(Block::Heading(n as u8, inline_md(t[n..].trim())));
            } else {
                para.push(t);
            }
        } else if t.len() >= 3 && t.chars().all(|c| matches!(c, '-' | '*' | '_')) {
            flush(&mut para, &mut blocks);
        } else if let Some((ordered, rest)) = list_marker(t) {
            flush(&mut para, &mut blocks);
            let indent = line.len() - line.trim_start().len();
            blocks.push(Block::ListItem {
                ordered,
                depth: (indent / 2).min(8) as u8,
                spans: inline_md(rest.trim()),
            });
        } else {
            para.push(t);
        }
    }
    flush(&mut para, &mut blocks);
    let title = first_heading_title(&blocks);
    Doc { title, blocks }
}

// ───────────────────────── HTML ─────────────────────────

#[derive(Clone, Copy)]
enum Kind {
    Para,
    Head(u8),
    Item(bool, u8),
}

/// HTML : h1-h6, p, li, b/strong, i/em, u, table/tr/td ; scripts et styles ignorés.
pub fn parse_html(text: &str) -> Doc {
    let text = clean_text(text);
    let mut blocks = vec![];
    let mut spans: Vec<Span> = vec![];
    let mut cur = Kind::Para;
    let mut lists: Vec<bool> = vec![];
    let (mut b, mut it, mut u) = (0u32, 0u32, 0u32);
    let mut title = String::new();
    let mut in_title = false;
    let mut tbl = 0usize;
    let mut rows: Vec<Vec<String>> = vec![];
    let mut row: Vec<String> = vec![];
    let mut cell = String::new();
    let flush = |spans: &mut Vec<Span>, cur: &mut Kind, blocks: &mut Vec<Block>| {
        trim_spans(spans);
        if spans.is_empty() {
            return;
        }
        let sp = std::mem::take(spans);
        blocks.push(match *cur {
            Kind::Head(n) => Block::Heading(n, sp),
            Kind::Item(ordered, depth) => Block::ListItem {
                ordered,
                depth,
                spans: sp,
            },
            Kind::Para => Block::Paragraph(sp),
        });
        *cur = Kind::Para;
    };
    for t in tokenize(&text) {
        match t {
            Tok::Text(raw) => {
                let dec = decode_entities(raw);
                let mut collapsed = String::new();
                let mut last_ws = false;
                for c in dec.chars() {
                    if c.is_whitespace() && c != '\u{a0}' {
                        if !last_ws {
                            collapsed.push(' ');
                        }
                        last_ws = true;
                    } else {
                        collapsed.push(c);
                        last_ws = false;
                    }
                }
                if in_title {
                    title.push_str(&collapsed);
                } else if tbl > 0 {
                    cell.push_str(&collapsed);
                } else {
                    let after_space = spans.last().is_none_or(|s| s.text.ends_with(' '));
                    let s = if after_space {
                        collapsed.trim_start().to_string()
                    } else {
                        collapsed
                    };
                    push_span(
                        &mut spans,
                        Span {
                            text: s,
                            bold: b > 0,
                            italic: it > 0,
                            underline: u > 0,
                            color: None,
                        },
                    );
                }
            }
            Tok::Open { name, .. } => match name.as_str() {
                "title" => in_title = true,
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    flush(&mut spans, &mut cur, &mut blocks);
                    cur = Kind::Head(name.as_bytes()[1] - b'0');
                }
                "p" | "div" | "blockquote" | "section" | "article" => {
                    flush(&mut spans, &mut cur, &mut blocks)
                }
                "ul" | "ol" => {
                    flush(&mut spans, &mut cur, &mut blocks);
                    lists.push(name == "ol");
                }
                "li" => {
                    flush(&mut spans, &mut cur, &mut blocks);
                    cur = Kind::Item(
                        lists.last().copied().unwrap_or(false),
                        lists.len().saturating_sub(1).min(8) as u8,
                    );
                }
                "br" => {
                    if tbl > 0 {
                        cell.push(' ');
                    } else {
                        push_span(&mut spans, Span::plain("\n"));
                    }
                }
                "b" | "strong" => b += 1,
                "i" | "em" => it += 1,
                "u" => u += 1,
                "table" => {
                    if tbl == 0 {
                        flush(&mut spans, &mut cur, &mut blocks);
                        rows.clear();
                    }
                    tbl += 1;
                }
                "tr" if tbl == 1 => row.clear(),
                "td" | "th" if tbl == 1 => cell.clear(),
                _ => {}
            },
            Tok::Close(name) => match name.as_str() {
                "title" => in_title = false,
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" => {
                    flush(&mut spans, &mut cur, &mut blocks);
                    cur = Kind::Para;
                }
                "p" | "div" | "blockquote" | "section" | "article" => {
                    flush(&mut spans, &mut cur, &mut blocks)
                }
                "ul" | "ol" => {
                    flush(&mut spans, &mut cur, &mut blocks);
                    lists.pop();
                }
                "b" | "strong" => b = b.saturating_sub(1),
                "i" | "em" => it = it.saturating_sub(1),
                "u" => u = u.saturating_sub(1),
                "td" | "th" if tbl == 1 => row.push(cell.trim().to_string()),
                "tr" if tbl == 1 => rows.push(std::mem::take(&mut row)),
                "table" => {
                    tbl = tbl.saturating_sub(1);
                    if tbl == 0 && !rows.is_empty() {
                        blocks.push(Block::Table(std::mem::take(&mut rows)));
                    }
                }
                _ => {}
            },
        }
    }
    flush(&mut spans, &mut cur, &mut blocks);
    let title = title.trim().to_string();
    let title = if title.is_empty() {
        first_heading_title(&blocks)
    } else {
        title
    };
    Doc { title, blocks }
}

/// Lit un document selon l'extension du nom de fichier.
pub fn parse_any(file_name: &str, bytes: &[u8]) -> Result<Doc, String> {
    let ext = file_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let text = || {
        if bytes.len() as u64 > MAX_UNCOMPRESSED {
            Err("too large".to_string())
        } else {
            Ok(String::from_utf8_lossy(bytes).into_owned())
        }
    };
    match ext.as_str() {
        "docx" => parse_docx(bytes),
        "txt" => text().map(|t| parse_text(&t)),
        "md" | "markdown" => text().map(|t| parse_markdown(&t)),
        "html" | "htm" => text().map(|t| parse_html(&t)),
        _ => Err("unsupported".into()),
    }
}

// ───────────────────────── Consignes et pictogrammes ─────────────────────────

const READ: &str = "📖";
const WRITE: &str = "✏️";
const UNDERLINE: &str = "＿";
const CIRCLE: &str = "⭕";
const COLOUR: &str = "🖍";
const LINK: &str = "🔗";
const CALC: &str = "🧮";
const COMPLETE: &str = "✍️";
const TICK: &str = "☑️";
const CUT: &str = "✂️";
const STICK: &str = "📎";
const ANSWER: &str = "💬";
const EXPLAIN: &str = "💡";
const DRAW: &str = "🎨";
const LOOK: &str = "👀";

/// Verbes de consigne (minuscules) → pictogramme. Plusieurs mots autorisés (« vul aan »).
const VERBS: &[(&str, &str)] = &[
    // FR
    ("lis", READ),
    ("lisez", READ),
    ("écris", WRITE),
    ("écrivez", WRITE),
    ("souligne", UNDERLINE),
    ("soulignez", UNDERLINE),
    ("entoure", CIRCLE),
    ("entourez", CIRCLE),
    ("colorie", COLOUR),
    ("coloriez", COLOUR),
    ("relie", LINK),
    ("reliez", LINK),
    ("calcule", CALC),
    ("calculez", CALC),
    ("complète", COMPLETE),
    ("complétez", COMPLETE),
    ("recopie", COMPLETE),
    ("recopiez", COMPLETE),
    ("observe", LOOK),
    ("observez", LOOK),
    ("coche", TICK),
    ("cochez", TICK),
    ("découpe", CUT),
    ("découpez", CUT),
    ("colle", STICK),
    ("collez", STICK),
    ("réponds", ANSWER),
    ("répondez", ANSWER),
    ("explique", EXPLAIN),
    ("expliquez", EXPLAIN),
    ("dessine", DRAW),
    ("dessinez", DRAW),
    // NL
    ("lees", READ),
    ("schrijf", WRITE),
    ("onderstreep", UNDERLINE),
    ("omcirkel", CIRCLE),
    ("kleur", COLOUR),
    ("verbind", LINK),
    ("bereken", CALC),
    ("vul aan", COMPLETE),
    ("vul", COMPLETE),
    ("kruis aan", TICK),
    ("knip", CUT),
    ("plak", STICK),
    ("antwoord", ANSWER),
    ("leg uit", EXPLAIN),
    ("teken", DRAW),
    // DE
    ("lies", READ),
    ("schreib", WRITE),
    ("schreibe", WRITE),
    ("unterstreiche", UNDERLINE),
    ("kreise ein", CIRCLE),
    ("male aus", COLOUR),
    ("verbinde", LINK),
    ("rechne", CALC),
    ("ergänze", COMPLETE),
    ("kreuze an", TICK),
    ("schneide aus", CUT),
    ("klebe", STICK),
    ("antworte", ANSWER),
    ("erkläre", EXPLAIN),
    ("zeichne", DRAW),
    // EN
    ("read", READ),
    ("write", WRITE),
    ("underline", UNDERLINE),
    ("circle", CIRCLE),
    ("colour", COLOUR),
    ("color", COLOUR),
    ("match", LINK),
    ("join", LINK),
    ("calculate", CALC),
    ("complete", COMPLETE),
    ("fill in", COMPLETE),
    ("tick", TICK),
    ("cut", CUT),
    ("stick", STICK),
    ("answer", ANSWER),
    ("explain", EXPLAIN),
    ("draw", DRAW),
];

/// Pictogramme et nombre de caractères du verbe si la phrase commence par une consigne.
fn detect_instruction(sentence: &[Span]) -> Option<(&'static str, usize)> {
    let first = sentence.iter().find(|s| !s.text.trim().is_empty())?;
    let lower: String = first
        .text
        .trim_start()
        .chars()
        .take(20)
        .flat_map(char::to_lowercase)
        .collect();
    let mut best: Option<(&'static str, usize)> = None;
    for (verb, emoji) in VERBS {
        if let Some(rest) = lower.strip_prefix(verb) {
            let n = verb.chars().count();
            let boundary = rest.chars().next().is_none_or(|c| !c.is_alphanumeric());
            if boundary && best.is_none_or(|(_, b)| n > b) {
                best = Some((emoji, n));
            }
        }
    }
    best
}

/// Met en gras les `n` premiers caractères (hors espaces initiaux) de la phrase.
fn bold_verb(sentence: &[Span], n: usize) -> Vec<Span> {
    let mut out = vec![];
    let mut done = false;
    for s in sentence {
        if done || s.text.trim().is_empty() {
            out.push(s.clone());
            continue;
        }
        done = true;
        let lead_len = s.text.len() - s.text.trim_start().len();
        let body = &s.text[lead_len..];
        let cut = body.char_indices().nth(n).map_or(body.len(), |(i, _)| i);
        if lead_len > 0 {
            out.push(Span {
                text: s.text[..lead_len].to_string(),
                ..s.clone()
            });
        }
        out.push(Span {
            text: body[..cut].to_string(),
            bold: true,
            ..s.clone()
        });
        if cut < body.len() {
            out.push(Span {
                text: body[cut..].to_string(),
                ..s.clone()
            });
        }
    }
    out
}

/// Découpe en phrases (l'espace final reste attaché à la phrase précédente).
fn split_sentences(spans: &[Span]) -> Vec<Vec<Span>> {
    let chars: Vec<(char, usize)> = spans
        .iter()
        .enumerate()
        .flat_map(|(i, s)| s.text.chars().map(move |c| (c, i)))
        .collect();
    let n = chars.len();
    let mut cuts = vec![0];
    let mut i = 0;
    while i < n {
        let c = chars[i].0;
        if matches!(c, '.' | '!' | '?' | '…') {
            let mut j = i + 1;
            while j < n && matches!(chars[j].0, '.' | '!' | '?' | '…' | '"' | '»' | '”' | ')')
            {
                j += 1;
            }
            if j < n && chars[j].0.is_whitespace() {
                let mut k = j;
                while k < n && chars[k].0.is_whitespace() {
                    k += 1;
                }
                let word: Vec<char> = chars[..i]
                    .iter()
                    .rev()
                    .take_while(|(c, _)| c.is_alphanumeric())
                    .map(|(c, _)| *c)
                    .collect();
                let abbr = c == '.'
                    && j == i + 1
                    && (word.len() == 1
                        || (!word.is_empty() && word.iter().all(char::is_ascii_digit)));
                if k < n && !chars[k].0.is_lowercase() && !abbr {
                    cuts.push(k);
                }
                i = k;
                continue;
            }
        }
        i += 1;
    }
    cuts.push(n);
    let mut out = vec![];
    for w in cuts.windows(2) {
        if w[0] >= w[1] {
            continue;
        }
        let mut sentence: Vec<Span> = vec![];
        for &(c, si) in &chars[w[0]..w[1]] {
            match sentence.last_mut() {
                Some(last) if same_fmt(last, &spans[si]) => last.text.push(c),
                _ => sentence.push(Span {
                    text: c.to_string(),
                    ..spans[si].clone()
                }),
            }
        }
        out.push(sentence);
    }
    out
}

// ───────────────────────── Rendu HTML ─────────────────────────

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[derive(PartialEq)]
enum Hue {
    Red,
    Green,
    Other,
}

fn classify(hex: &str) -> Hue {
    let v = |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0)) / 255.0;
    let (r, g, b) = (v(1), v(3), v(5));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if max <= 0.0 || d <= 0.0 {
        return Hue::Other;
    }
    let s = d / max;
    let h = if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    if s >= 0.4 && max >= 0.35 && !(20.0..340.0).contains(&h) {
        Hue::Red
    } else if s >= 0.35 && max >= 0.2 && (80.0..=170.0).contains(&h) {
        Hue::Green
    } else {
        Hue::Other
    }
}

fn is_dark(hex: &str) -> bool {
    (1..7)
        .step_by(2)
        .all(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0) < 48)
}

fn span_html(s: &Span, a: &Adaptation) -> String {
    let (mut bold, mut underline) = (s.bold, s.underline);
    let mut color = s.color.as_deref().and_then(norm_hex);
    if let Some(c) = color.clone() {
        if a.color_safe {
            match classify(&c) {
                // Le sens ne repose jamais sur la couleur seule : on ajoute souligné / gras.
                Hue::Red => {
                    color = Some("#0b57d0".into());
                    underline = true;
                }
                Hue::Green => {
                    color = Some("#e8710a".into());
                    bold = true;
                }
                Hue::Other => {}
            }
        }
        if a.high_contrast {
            if !is_dark(&c) {
                bold = true;
            }
            color = None;
        }
    }
    let mut h = esc(&s.text).replace('\n', "<br>");
    if bold {
        h = format!("<b>{h}</b>");
    }
    if s.italic {
        h = format!("<i>{h}</i>");
    }
    if underline {
        h = format!("<u>{h}</u>");
    }
    if let Some(c) = color {
        h = format!("<span style=\"color:{c}\">{h}</span>");
    }
    h
}

fn inline_html(spans: &[Span], a: &Adaptation) -> String {
    spans.iter().map(|s| span_html(s, a)).collect()
}

fn answer_zone(text: &str) -> bool {
    let t = text.trim_end();
    t.ends_with(':') || t.ends_with('…') || t.ends_with("...") || t.ends_with('_')
}

struct Ctx<'a> {
    a: &'a Adaptation,
    lang: Lang,
    /// Consignes détectées (pictogramme, texte).
    instructions: Vec<(&'static str, String)>,
    alt: usize,
}

impl Ctx<'_> {
    /// Rend un texte en groupes (paragraphes) : (html, zone de réponse).
    fn groups(&mut self, spans: &[Span], allow_chunk: bool) -> Vec<(String, bool)> {
        let a = self.a;
        let chunk = allow_chunk && a.chunk > 0;
        let detect = a.pictograms || a.explicit_structure;
        let sentences = if chunk || detect {
            split_sentences(spans)
        } else {
            vec![spans.to_vec()]
        };
        let groups: Vec<Vec<Vec<Span>>> = if chunk {
            sentences.chunks(3).map(<[_]>::to_vec).collect()
        } else {
            vec![sentences]
        };
        let mut out = vec![];
        for g in groups {
            let (mut html, mut plain) = (String::new(), String::new());
            for s in &g {
                let inst = if detect { detect_instruction(s) } else { None };
                if let Some((emoji, n)) = inst {
                    self.instructions
                        .push((emoji, plain_text(s).trim().to_string()));
                    if a.pictograms {
                        html.push_str(&format!("<span class=\"pic\">{emoji}</span> "));
                        html.push_str(&inline_html(&bold_verb(s, n), a));
                        plain.push_str(&plain_text(s));
                        continue;
                    }
                }
                html.push_str(&inline_html(s, a));
                plain.push_str(&plain_text(s));
            }
            if !html.is_empty() {
                out.push((html, a.large_answer_space && answer_zone(&plain)));
            }
        }
        out
    }

    fn classes(&mut self, ans: bool) -> String {
        let mut c = vec![];
        self.alt += 1;
        if self.a.reading_guide && self.alt % 2 == 1 {
            c.push("alt");
        }
        if ans {
            c.push("ans");
        }
        if c.is_empty() {
            String::new()
        } else {
            format!(" class=\"{}\"", c.join(" "))
        }
    }

    fn list(&mut self, items: &[(bool, u8, &[Span])], out: &mut String) {
        let a = self.a;
        if a.explicit_structure {
            let step = tr(self.lang, "adapt_doc.step");
            let mut n = 0;
            for (ordered, depth, spans) in items {
                let g = self.groups(spans, false);
                let (html, ans) = g.into_iter().next().unwrap_or_default();
                let cls = self.classes(ans);
                let cls = cls
                    .trim_start_matches(" class=\"")
                    .trim_end_matches('"')
                    .to_string();
                let margin = format!("margin-left:{}em", f64::from(*depth) * 1.5);
                if *ordered {
                    if *depth == 0 {
                        n += 1;
                    }
                    out.push_str(&format!(
                        "<div class=\"step {cls}\" style=\"{margin}\"><span class=\"stepno\">{} {n}</span><span class=\"box\">☐</span> {html}</div>\n",
                        esc(&step)
                    ));
                } else {
                    out.push_str(&format!(
                        "<div class=\"chk {cls}\" style=\"{margin}\"><span class=\"box\">☐</span> {html}</div>\n"
                    ));
                }
            }
            return;
        }
        let tag = if items.first().is_some_and(|i| i.0) {
            "ol"
        } else {
            "ul"
        };
        out.push_str(&format!("<{tag}>\n"));
        for (_, depth, spans) in items {
            let g = self.groups(spans, false);
            let (html, ans) = g.into_iter().next().unwrap_or_default();
            let cls = self.classes(ans);
            out.push_str(&format!(
                "<li{cls} style=\"margin-left:{}em\">{html}</li>\n",
                f64::from(*depth) * 1.5
            ));
        }
        out.push_str(&format!("</{tag}>\n"));
    }
}

fn css(a: &Adaptation) -> String {
    let pct = a.font_pct.max(100);
    let mut c = format!(
        "@page{{size:A4;margin:16mm}}*{{box-sizing:border-box}}\
body{{margin:0;padding:0;background:#fff;color:#111;font-family:Calibri,Arial,Helvetica,sans-serif;font-size:{pct}%;line-height:1.5;text-align:left}}\
h1,h2,h3,h4,h5,h6{{line-height:1.25;margin:1.1em 0 .4em;text-align:left}}p{{margin:.5em 0}}\
ul,ol{{padding-left:1.4em}}li{{margin:.25em 0}}\
.badge{{display:inline-block;font-size:.75em;color:#334;background:#eef1f8;border-radius:99px;padding:2px 10px;margin:0 0 10px}}\
table.t{{border-collapse:collapse;margin:.8em 0}}table.t td{{border:1px solid #888;padding:{pad};vertical-align:top}}\
.pic{{margin-right:.2em}}.pgbreak{{break-after:page}}.pb{{break-before:page}}\
.alt{{background:#eef3ff;border-radius:4px;padding:4px 6px}}\
.ans{{margin-bottom:2.4em;min-height:2.4em}}\
.todo{{border:2px solid #111;border-radius:8px;padding:8px 14px;margin:0 0 16px}}.todo h2{{margin:0 0 4px;font-size:1.1em}}.todo ul{{list-style:none;padding-left:0;margin:0}}\
.step{{border:2px solid #111;border-radius:8px;padding:8px 12px;margin:10px 0}}.stepno{{font-weight:700;margin-right:.6em;background:#eef1f8;border-radius:6px;padding:1px 8px}}\
.chk{{margin:8px 0}}.box{{font-size:1.2em;margin-right:.3em}}\
.foot{{margin-top:2em;font-size:.75em;color:#555;border-top:1px solid #ccc;padding-top:6px}}",
        pad = if pct > 100 { ".6em 1em" } else { ".3em .5em" }
    );
    if a.dyslexia_friendly {
        c.push_str(
            "body{font-family:\"OpenDyslexic\",\"Atkinson Hyperlegible\",Verdana,Arial,sans-serif;letter-spacing:.04em;word-spacing:.12em;line-height:1.8;text-align:left}",
        );
    }
    if a.high_contrast {
        c.push_str(
            "body{color:#000;background:#fff}h1,h2,h3{border-bottom:3px solid #000}table.t td{border:2px solid #000}.step,.todo{border-width:3px;border-color:#000}.badge{color:#000;border:2px solid #000;background:#fff}.alt{background:#e6e6e6}",
        );
    }
    c
}

/// Rend le document en HTML A4 autonome, avec les adaptations demandées.
pub fn render_adapted(doc: &Doc, a: &Adaptation, lang: Lang, label: &str) -> String {
    let mut ctx = Ctx {
        a,
        lang,
        instructions: vec![],
        alt: 0,
    };
    let mut body = String::new();
    let mut i = 0;
    while i < doc.blocks.len() {
        match &doc.blocks[i] {
            Block::Heading(level, spans) => {
                let l = (*level).clamp(1, 6);
                let cls = if a.one_section_per_page && l <= 2 && i > 0 {
                    " class=\"pb\""
                } else {
                    ""
                };
                body.push_str(&format!("<h{l}{cls}>{}</h{l}>\n", inline_html(spans, a)));
            }
            Block::Paragraph(spans) => {
                for (html, ans) in ctx.groups(spans, true) {
                    let cls = ctx.classes(ans);
                    body.push_str(&format!("<p{cls}>{html}</p>\n"));
                }
            }
            Block::ListItem { .. } => {
                let mut items = vec![];
                while let Some(Block::ListItem {
                    ordered,
                    depth,
                    spans,
                }) = doc.blocks.get(i)
                {
                    items.push((*ordered, *depth, spans.as_slice()));
                    i += 1;
                }
                ctx.list(&items, &mut body);
                continue;
            }
            Block::Table(rows) => {
                body.push_str("<table class=\"t\">\n");
                for r in rows {
                    body.push_str("<tr>");
                    for c in r {
                        body.push_str(&format!("<td>{}</td>", esc(c).replace('\n', "<br>")));
                    }
                    body.push_str("</tr>\n");
                }
                body.push_str("</table>\n");
            }
            Block::Break => body.push_str("<div class=\"pgbreak\"></div>\n"),
        }
        i += 1;
    }

    let mut todo = String::new();
    if a.explicit_structure && !ctx.instructions.is_empty() {
        todo.push_str(&format!(
            "<div class=\"todo\"><h2>{}</h2><ul>\n",
            esc(&tr(lang, "adapt_doc.todo"))
        ));
        for (emoji, text) in &ctx.instructions {
            todo.push_str(&format!(
                "<li><span class=\"pic\">{emoji}</span> {}</li>\n",
                esc(text)
            ));
        }
        todo.push_str("</ul></div>\n");
    }

    let mut badge_parts = vec![];
    if !label.trim().is_empty() {
        badge_parts.push(label.trim().to_string());
    }
    badge_parts.extend(a.labels(lang));
    let badge = if badge_parts.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"badge\">{}</div>\n",
            esc(&badge_parts.join(" · "))
        )
    };
    let title = if doc.title.trim().is_empty() {
        label
    } else {
        doc.title.as_str()
    };
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{}</title><style>{}</style></head><body>\n{badge}{todo}{body}<div class=\"foot\">{}</div>\n</body></html>",
        lang.code(),
        esc(title),
        css(a),
        esc(&tr(lang, "adapt_doc.footer"))
    )
}

/// Une version HTML par profil : `(libellé, html)`.
pub fn adapt_for_profiles(
    doc: &Doc,
    profiles: &[(String, Adaptation)],
    lang: Lang,
) -> Vec<(String, String)> {
    profiles
        .iter()
        .map(|(label, a)| (label.clone(), render_adapted(doc, a, lang, label)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn make_zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in files {
            w.start_file(*name, SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    const DOCX_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="x"><w:body>
<w:p><w:pPr><w:pStyle w:val="Titre1"/></w:pPr><w:r><w:t>Les fractions</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Café &amp; thé </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>gras</w:t></w:r><w:r><w:rPr><w:color w:val="FF0000"/></w:rPr><w:t>rouge</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="3"/></w:numPr></w:pPr><w:r><w:t>Premier</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>A1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B1 &lt;ok&gt;</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
</w:body></w:document>"#;

    const NUMBERING: &str = r#"<w:numbering><w:abstractNum w:abstractNumId="7"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum><w:num w:numId="3"><w:abstractNumId w:val="7"/></w:num></w:numbering>"#;

    fn sample_docx() -> Vec<u8> {
        make_zip(&[
            ("word/document.xml", DOCX_XML.as_bytes().to_vec()),
            ("word/numbering.xml", NUMBERING.as_bytes().to_vec()),
            (
                "docProps/core.xml",
                b"<cp><dc:title>Mon titre</dc:title></cp>".to_vec(),
            ),
        ])
    }

    fn words(s: &str) -> HashMap<String, usize> {
        let mut m = HashMap::new();
        for w in s.split_whitespace() {
            *m.entry(w.to_string()).or_insert(0) += 1;
        }
        m
    }

    fn strip_tags(html: &str) -> String {
        let body = html.split("<body>").nth(1).unwrap_or(html);
        let mut out = String::new();
        let mut in_tag = false;
        for c in body.chars() {
            match c {
                '<' => {
                    in_tag = true;
                    out.push(' ');
                }
                '>' => in_tag = false,
                c if !in_tag => out.push(c),
                _ => {}
            }
        }
        decode_entities(&out)
    }

    #[test]
    fn docx_parsing() {
        let d = parse_docx(&sample_docx()).unwrap();
        assert_eq!(d.title, "Mon titre");
        assert_eq!(d.blocks.len(), 4);
        assert!(matches!(&d.blocks[0], Block::Heading(1, s) if plain_text(s) == "Les fractions"));
        let Block::Paragraph(p) = &d.blocks[1] else {
            panic!("paragraph")
        };
        assert_eq!(plain_text(p), "Café & thé grasrouge");
        assert!(p[1].bold && !p[0].bold);
        assert_eq!(p[2].color.as_deref(), Some("#ff0000"));
        assert!(matches!(
            &d.blocks[2],
            Block::ListItem {
                ordered: true,
                depth: 1,
                ..
            }
        ));
        assert_eq!(
            d.blocks[3],
            Block::Table(vec![vec!["A1".into(), "B1 <ok>".into()]])
        );
    }

    #[test]
    fn docx_title_falls_back_to_heading() {
        let z = make_zip(&[("word/document.xml", DOCX_XML.as_bytes().to_vec())]);
        assert_eq!(parse_docx(&z).unwrap().title, "Les fractions");
        assert!(parse_docx(b"not a zip").is_err());
    }

    #[test]
    fn size_guard_rejects_bombs() {
        let mut xml = b"<w:document><w:body><w:p><w:r><w:t>".to_vec();
        xml.extend(std::iter::repeat_n(b'a', 21 * 1024 * 1024));
        xml.extend(b"</w:t></w:r></w:p></w:body></w:document>");
        let z = make_zip(&[("word/document.xml", xml)]);
        assert!(parse_docx(&z).is_err());
    }

    #[test]
    fn text_markdown_html() {
        let t = parse_text("Bonjour\ntout le monde\n\n- un\n* deux\n1. trois\n");
        assert_eq!(t.blocks.len(), 4);
        assert!(matches!(
            &t.blocks[3],
            Block::ListItem { ordered: true, .. }
        ));

        let m = parse_markdown("# Titre\n\nUn **gras** et *italique*.\n\n- a\n- b\n\n| x | y |\n|---|---|\n| 1 | 2 |\n");
        assert_eq!(m.title, "Titre");
        let Block::Paragraph(p) = &m.blocks[1] else {
            panic!()
        };
        assert!(p.iter().any(|s| s.bold && s.text == "gras"));
        assert!(p.iter().any(|s| s.italic && s.text == "italique"));
        assert_eq!(
            m.blocks.last(),
            Some(&Block::Table(vec![
                vec!["x".into(), "y".into()],
                vec!["1".into(), "2".into()]
            ]))
        );

        let h = parse_html("<html><head><title>T</title><style>p{}</style></head><body><script>alert(1)</script><h1>Haut</h1><p>Un <b>gras</b> &amp; <u>so</u></p><ol><li>un</li><li>deux</li></ol><table><tr><td>a</td><td>b</td></tr></table></body></html>");
        assert_eq!(h.title, "T");
        assert!(!format!("{h:?}").contains("alert"));
        assert!(matches!(&h.blocks[0], Block::Heading(1, _)));
        let Block::Paragraph(p) = &h.blocks[1] else {
            panic!()
        };
        assert_eq!(plain_text(p), "Un gras & so");
        assert!(matches!(
            &h.blocks[2],
            Block::ListItem { ordered: true, .. }
        ));
        assert_eq!(
            h.blocks[4],
            Block::Table(vec![vec!["a".into(), "b".into()]])
        );
    }

    #[test]
    fn unsupported_formats() {
        assert_eq!(parse_any("a.pdf", b"x").unwrap_err(), "unsupported");
        assert_eq!(parse_any("a.doc", b"x").unwrap_err(), "unsupported");
        assert!(parse_any("a.TXT", b"salut").is_ok());
        assert!(parse_any("a.docx", &sample_docx()).is_ok());
    }

    fn full() -> Adaptation {
        Adaptation::for_needs(&crate::learning::LearningNeed::ALL)
    }

    #[test]
    fn rendering_keeps_every_word() {
        let doc = parse_any("a.docx", &sample_docx()).unwrap();
        let src = "Lis le texte puis réponds aux questions. Voici une deuxième phrase. Et une troisième ici. Encore une quatrième phrase.";
        let mut doc2 = parse_text(src);
        doc2.blocks.extend(doc.blocks);
        let mut original = String::new();
        for b in &doc2.blocks {
            match b {
                Block::Heading(_, s) | Block::Paragraph(s) | Block::ListItem { spans: s, .. } => {
                    original.push_str(&plain_text(s));
                    original.push(' ');
                }
                Block::Table(r) => original.push_str(&r.concat().join(" ")),
                Block::Break => {}
            }
        }
        for a in [Adaptation::standard(), full()] {
            let out = words(&strip_tags(&render_adapted(&doc2, &a, Lang::Fr, "Test")));
            for (w, n) in words(&original) {
                // les mots du tableau « A1 B1 <ok> » sont concaténés : on ne les compare pas
                if w.contains("A1") || w.contains("B1") || w.contains("grasrouge") {
                    continue;
                }
                assert!(out.get(&w).copied().unwrap_or(0) >= n, "mot perdu : {w}");
            }
        }
    }

    #[test]
    fn dyslexia_render() {
        let doc = parse_text("Un texte simple.");
        let a = Adaptation {
            dyslexia_friendly: true,
            font_pct: 120,
            ..Adaptation::standard()
        };
        let h = render_adapted(&doc, &a, Lang::Fr, "Version dyslexie");
        assert!(h.contains("\"OpenDyslexic\",\"Atkinson Hyperlegible\",Verdana"));
        assert!(!h.contains("justify"));
        assert!(h.contains("font-size:120%"));
        assert!(h.contains("Version dyslexie"));
        assert!(h.contains("Adapté avec iTeach"));
    }

    #[test]
    fn color_safe_replaces_red() {
        let doc = parse_docx(&sample_docx()).unwrap();
        let std_html = render_adapted(&doc, &Adaptation::standard(), Lang::Fr, "");
        assert!(std_html.contains("#ff0000"));
        let a = Adaptation {
            color_safe: true,
            ..Adaptation::standard()
        };
        let h = render_adapted(&doc, &a, Lang::Fr, "");
        assert!(!h.to_lowercase().contains("#ff0000"));
        assert!(h.contains("#0b57d0") && h.contains("<u>rouge</u>"));
    }

    #[test]
    fn pictograms_fr_nl() {
        let a = Adaptation {
            pictograms: true,
            ..Adaptation::standard()
        };
        let h = render_adapted(&parse_text("Entoure les verbes."), &a, Lang::Fr, "");
        assert!(h.contains("⭕") && h.contains("<b>Entoure</b>"));
        let h = render_adapted(&parse_text("Omcirkel de werkwoorden."), &a, Lang::Nl, "");
        assert!(h.contains("⭕") && h.contains("<b>Omcirkel</b>"));
        let h = render_adapted(&parse_text("Vul aan met een woord."), &a, Lang::Nl, "");
        assert!(h.contains("<b>Vul aan</b>"));
        let h = render_adapted(&parse_text("Lisa mange."), &a, Lang::Fr, "");
        assert!(!h.contains("📖"));
    }

    #[test]
    fn explicit_structure_and_page_breaks() {
        let doc = parse_markdown("# A\n\n1. Lis le texte.\n2. Écris ton nom.\n\n## B\n\ntexte");
        let a = Adaptation {
            explicit_structure: true,
            one_section_per_page: true,
            large_answer_space: true,
            ..Adaptation::standard()
        };
        let h = render_adapted(&doc, &a, Lang::Fr, "");
        assert!(h.contains("Étape 2") && h.contains("☐"));
        assert!(h.contains("Ce que je dois faire"));
        assert_eq!(h.matches("<h2 class=\"pb\"").count(), 1);
        assert!(!h.contains("<h1 class=\"pb\""));
        let doc = parse_text("Nom :");
        assert!(render_adapted(&doc, &a, Lang::Fr, "").contains("class=\"ans\""));
    }

    #[test]
    fn chunking_splits_long_paragraphs() {
        let doc = parse_text(
            "Une phrase. Deux phrases. Trois phrases. Quatre phrases. Cinq phrases. Six phrases.",
        );
        let a = Adaptation {
            chunk: 3,
            ..Adaptation::standard()
        };
        let h = render_adapted(&doc, &a, Lang::Fr, "");
        assert_eq!(h.matches("<p").count(), 2);
        let h = render_adapted(&doc, &Adaptation::standard(), Lang::Fr, "");
        assert_eq!(h.matches("<p").count(), 1);
    }

    #[test]
    fn output_is_escaped() {
        let doc = parse_text("Voir <script>alert(1)</script> & co");
        let h = render_adapted(&doc, &full(), Lang::Fr, "<b>x</b>");
        assert!(!h.contains("<script>"));
        assert!(h.contains("&lt;script&gt;"));
        assert!(!h.contains("<b>x</b>"));
    }

    #[test]
    fn adapt_for_profiles_one_version_each() {
        let doc = parse_text("Bonjour.");
        let v = adapt_for_profiles(
            &doc,
            &[("A".into(), Adaptation::standard()), ("B".into(), full())],
            Lang::En,
        );
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].0, "B");
        assert!(v[1].1.starts_with("<!doctype html>"));
    }
}
