//! The help as a website and as a manual (PDF), from the same topics as the
//! Help window (P19 Part 1 Milestone 7, ADR 0387). Only the tests have this
//! file: the program does not write the site. One command writes all of it
//! to `target/help-site`:
//!
//! ```text
//! cargo test --release -p emb-app -- --ignored write_help_site --nocapture
//! ```
//!
//! - `index.html` leads to a language; `<code>/<topic>.html` is a topic,
//!   with the name of the topic as its anchor and `#s<n>` for its n-th
//!   heading (the numbers of `Section::number`).
//! - All links are relative, so the site works in any folder of a web
//!   server, and also from a folder of files.
//! - `<code>/search.js` is the index of the search of the program, and
//!   `site.js` searches it: no server.
//! - `manual-<code>.pdf` is the manual ([`manual`]), and
//!   `<code>/movies/<tutorial>.gif` shows its lesson ([`movie`]).
//! - `EMB_HELP_URL=https://…/` (the address of the folder) adds the
//!   addresses for search engines and `sitemap.xml`.
//! - `EMB_HELP_MOVIES=0` does not make the movies again;
//!   `EMB_HELP_MOVIES=<code>` makes only the movies of this language, and not
//!   the site (the CI makes each language on its own computer).

pub mod manual;
pub mod movie;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use eframe::egui;

use crate::help::{self, Block, Card, Group, Span, Topic};

/// The languages of the site: the code and the name.
pub const LANGUAGES: [(&str, &str); 4] = [
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("ja", "日本語"),
];

const STYLE: &str = include_str!("site.css");
const SCRIPT: &str = include_str!("site.js");

/// The texts of the site that the program does not have.
pub struct Words {
    /// The name of the site.
    pub help: &'static str,
    /// The name of the manual.
    pub manual: &'static str,
    pub contents: &'static str,
    search: &'static str,
    none: &'static str,
    /// The link to the program.
    program: &'static str,
    movie: &'static str,
    /// What the help on the web is.
    about: &'static str,
    /// The page of a link in the manual: before and after the number.
    pub page: (&'static str, &'static str),
    /// The help can have more than the program of the reader.
    pub newer: &'static str,
}

pub fn words(code: &str) -> Words {
    match code {
        "de" => Words {
            help: "ShokujoDX-Hilfe",
            manual: "ShokujoDX-Handbuch",
            contents: "Inhalt",
            search: "Frage oder Wort suchen",
            none: "Dazu gibt es keine Antwort. Versuchen Sie andere Wörter.",
            program: "Das Programm",
            movie: "Die Schritte als Animation zeigen",
            about: "Die Hilfe von ShokujoDX, dem Programm zum Digitalisieren von Stickereien: Anleitungen, Sticharten, Schrift, Maschinen und Rahmen.",
            page: ("S. ", ""),
            newer: "Diese Hilfe kann neuer sein als Ihr Programm. Ein Befehl, den Sie nicht finden, kommt mit der nächsten Version.",
        },
        "es" => Words {
            help: "Ayuda de ShokujoDX",
            manual: "Manual de ShokujoDX",
            contents: "Contenido",
            search: "Buscar una pregunta o palabra",
            none: "No hay respuesta. Pruebe con otras palabras.",
            program: "El programa",
            movie: "Mostrar los pasos como animación",
            about: "La ayuda de ShokujoDX, el programa para digitalizar bordados: tutoriales, tipos de puntada, letras, máquinas y bastidores.",
            page: ("pág. ", ""),
            newer: "Esta ayuda puede ser más nueva que su programa. Un comando que no encuentra llega con la próxima versión.",
        },
        "ja" => Words {
            help: "ShokujoDX ヘルプ",
            manual: "ShokujoDX マニュアル",
            contents: "目次",
            search: "質問や言葉で検索",
            none: "答えが見つかりません。別の言葉で試してください。",
            program: "ソフトについて",
            movie: "手順をアニメーションで見る",
            about: "刺しゅうデジタイズソフト ShokujoDX のヘルプです。チュートリアル、ステッチの種類、文字、ミシンと枠について説明します。",
            page: ("", " ページ"),
            newer: "このヘルプは、お使いのソフトより新しいことがあります。見つからないコマンドは、次のバージョンで使えるようになります。",
        },
        _ => Words {
            help: "ShokujoDX Help",
            manual: "ShokujoDX Manual",
            contents: "Contents",
            search: "Search for a question or a word",
            none: "There is no answer to this. Try other words.",
            program: "The program",
            movie: "Show the steps as an animation",
            about: "The help of ShokujoDX, the embroidery digitizing program: tutorials, stitch types, lettering, machines and hoops.",
            page: ("p. ", ""),
            newer: "This help can be newer than your program. A command that you do not find comes with the next version.",
        },
    }
}

/// The folder of the site.
pub fn out_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/help-site")
}

fn escape(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Text of JSON in a `<script>` file.
fn json(v: &impl serde::Serialize) -> String {
    serde_json::to_string(v).expect("texts and numbers")
}

/// Where the picture `name` of the help is on the site, from the folder of a
/// language, and its bytes. `None`: no such picture. `small`: a picture in a
/// line or in a table (a table of 30 stitch types is 1 MB, not 15 MB).
fn picture(name: &str, code: &str, small: bool) -> Option<(String, Vec<u8>)> {
    if let Some(sample) = name.strip_prefix(crate::samples::LINK) {
        let folder = if small { "samples/small" } else { "samples" };
        return Some((format!("{folder}/{sample}.jpg"), sample_jpeg(sample, small)?));
    }
    let bytes = help::picture_bytes(name, code)?;
    let own = help::HELP_PICTURES.iter().any(|(l, n, _)| *l == code && *n == name);
    let folder = if own {
        format!("pictures/{code}")
    } else {
        "pictures".into()
    };
    Some((format!("{folder}/{name}.png"), bytes.to_vec()))
}

/// The picture of a sample design, two times as large as in the program.
pub fn sample_picture(name: &str) -> Option<emb_render::raster::Picture> {
    crate::try_it::picture_of(&crate::samples::design(name)?, crate::try_it::PICTURE[0] * 2)
}

/// The width of a small picture, in pixels: two times its width on the page
/// (`td img` in `site.css`).
const SMALL_W: u32 = 256;

/// The large and the small picture of a sample, as JPEG.
type Made = Option<[Vec<u8>; 2]>;

/// The JPEG bytes of [`sample_picture`], made one time. (Thread is as a
/// photo: a PNG of it is six times as large.)
fn sample_jpeg(name: &str, small: bool) -> Option<Vec<u8>> {
    static MADE: std::sync::Mutex<BTreeMap<String, Made>> = std::sync::Mutex::new(BTreeMap::new());
    let mut made = MADE.lock().unwrap();
    let both = made.entry(name.to_string()).or_insert_with(|| {
        let p = sample_picture(name)?;
        let img = image::RgbaImage::from_raw(p.width, p.height, p.rgba)?;
        let img = image::DynamicImage::ImageRgba8(img).to_rgb8();
        let filter = image::imageops::FilterType::CatmullRom;
        let little = image::imageops::resize(&img, SMALL_W, SMALL_W * img.height() / img.width(), filter);
        let jpeg = |img: &image::RgbImage| {
            let mut out = Vec::new();
            let mut to = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88);
            to.encode_image(img).ok()?;
            Some(out)
        };
        Some([jpeg(&img)?, jpeg(&little)?])
    });
    both.as_ref().map(|b| b[usize::from(small)].clone())
}

/// The files of the site: the path from its folder, and the bytes.
pub type Files = BTreeMap<String, Vec<u8>>;

/// The site in one language.
struct Site<'a> {
    code: &'a str,
    topics: &'a [Topic],
    ids: BTreeSet<&'a str>,
    words: Words,
    /// The tutorials that have a movie.
    movies: &'a BTreeSet<String>,
    /// The address of the site, for search engines.
    base: Option<&'a str>,
    files: &'a mut Files,
}

impl Site<'_> {
    /// A picture as HTML; its file goes on the site.
    fn image(&mut self, text: &str, name: &str, small: bool) -> String {
        let Some((path, bytes)) = picture(name, self.code, small) else {
            panic!("{}: no picture {name}", self.code);
        };
        let size = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .ok()
            .and_then(|r| r.into_dimensions().ok());
        let (w, h) = size.expect("a picture of the help has a size");
        self.files.entry(path.clone()).or_insert(bytes);
        format!(
            r#"<img src="../{path}" alt="{}" width="{w}" height="{h}" loading="lazy">"#,
            escape(text)
        )
    }

    fn line(&mut self, text: &str) -> String {
        let mut out = String::new();
        for s in help::spans(text) {
            match s {
                Span::Text(t) => out.push_str(&escape(&t)),
                Span::Bold(t) => {
                    let _ = write!(out, "<strong>{}</strong>", escape(&t));
                }
                Span::Code(t) => {
                    let _ = write!(out, "<code>{}</code>", escape(&t));
                }
                Span::Link(t, id) if self.ids.contains(id.as_str()) => {
                    let _ = write!(out, r#"<a href="{id}.html">{}</a>"#, escape(&t));
                }
                Span::Link(t, id) if id.starts_with("https://") => {
                    let _ = write!(out, r#"<a href="{}">{}</a>"#, escape(&id), escape(&t));
                }
                // A link that does something in the program.
                Span::Link(t, _) => {
                    let _ = write!(out, "<strong>{}</strong>", escape(&t));
                }
                // (Its name is in the text next to it: a screen reader does
                // not say it two times.)
                Span::Picture(_, name) => out.push_str(&self.image("", &name, true)),
            }
        }
        out
    }

    fn card(&mut self, topic: &Topic) -> String {
        if topic.card == Card::default() {
            return String::new();
        }
        let mut about = Vec::new();
        if let Some(m) = topic.card.minutes {
            about.push(crate::i18n::fill("About {} minutes", &[&m]));
        }
        if let Some(l) = &topic.card.level {
            about.push(help::level_name(l).to_string());
        }
        if let Some(p) = &topic.card.path {
            about.push(crate::i18n::fill("Path: {}", &[&help::path_name(p)]));
        }
        let mut out = format!(r#"<div class="card"><p>{}</p>"#, escape(&about.join(" · ")));
        let before = topic.card.before.as_ref();
        if let Some(t) = before.and_then(|b| self.topics.iter().find(|t| t.id == *b)) {
            let _ = write!(
                out,
                r#"<p>{} <a href="{}.html">{}</a></p>"#,
                escape(crate::i18n::tr("Do this tutorial first:")),
                t.id,
                escape(&t.title)
            );
        }
        if self.movies.contains(&topic.id) {
            let _ = write!(
                out,
                r#"<details class="movie"><summary>{}</summary><img src="movies/{}.gif" alt="{}" loading="lazy"></details>"#,
                escape(self.words.movie),
                topic.id,
                escape(&topic.title)
            );
        }
        out + "</div>\n"
    }

    fn body(&mut self, topic: &Topic) -> String {
        let mut out = String::new();
        let mut number = 0;
        for b in help::blocks(&topic.body) {
            match b {
                Block::Heading(1, t) => {
                    let _ = writeln!(out, "<h1>{}</h1>", escape(&help::plain(&t)));
                    out.push_str(&self.card(topic));
                }
                Block::Heading(level, t) => {
                    number += 1;
                    let _ = writeln!(
                        out,
                        r#"<h{level} id="s{number}">{}</h{level}>"#,
                        escape(&help::plain(&t))
                    );
                }
                Block::Para(t) => {
                    let t = self.line(&t);
                    let _ = writeln!(out, "<p>{t}</p>");
                }
                Block::List(first, items) => {
                    let (open, close) = match first {
                        Some(n) => (format!(r#"<ol start="{n}">"#), "</ol>"),
                        None => ("<ul>".to_string(), "</ul>"),
                    };
                    let _ = writeln!(out, "{open}");
                    for i in items {
                        let i = self.line(&i);
                        let _ = writeln!(out, "<li>{i}</li>");
                    }
                    let _ = writeln!(out, "{close}");
                }
                Block::Table(rows) => {
                    out.push_str(r#"<div class="table"><table>"#);
                    for (k, row) in rows.iter().enumerate() {
                        let tag = if k == 0 { "th" } else { "td" };
                        out.push_str("<tr>");
                        for cell in row {
                            let cell = self.line(cell);
                            let _ = write!(out, "<{tag}>{cell}</{tag}>");
                        }
                        out.push_str("</tr>\n");
                    }
                    out.push_str("</table></div>\n");
                }
                Block::Picture(text, name) => {
                    let img = self.image(&text, &name, false);
                    let _ = writeln!(out, "<figure>{img}<figcaption>{}</figcaption></figure>", escape(&text));
                }
                Block::Code(c) => {
                    let _ = writeln!(out, "<pre><code>{}</code></pre>", escape(&c));
                }
            }
        }
        out
    }

    /// The list of the topics by group. The group of `now` is open.
    fn side(&self, now: Option<&Topic>) -> String {
        let mut out = String::new();
        for g in Group::ALL {
            let open = now.is_none_or(|t| t.group == g);
            let _ = write!(
                out,
                "<details{}><summary>{}</summary><ul>",
                if open { " open" } else { "" },
                escape(g.label())
            );
            for t in self.topics.iter().filter(|t| t.group == g) {
                let here = now.is_some_and(|n| n.id == t.id);
                let _ = write!(
                    out,
                    r#"<li><a href="{}.html"{}>{}</a></li>"#,
                    t.id,
                    if here { r#" aria-current="page""# } else { "" },
                    escape(&t.title)
                );
            }
            out.push_str("</ul></details>\n");
        }
        out
    }

    /// A page with the frame of the site. `id`: its file name.
    fn page(&self, id: &str, title: &str, about: &str, now: Option<&Topic>, body: &str) -> String {
        let w = &self.words;
        let code = self.code;
        let mut head = String::new();
        if let Some(base) = self.base {
            let _ = writeln!(head, r#"<link rel="canonical" href="{base}{code}/{id}.html">"#);
            for (c, _) in LANGUAGES {
                let _ = writeln!(
                    head,
                    r#"<link rel="alternate" hreflang="{c}" href="{base}{c}/{id}.html">"#
                );
            }
        }
        let other: Vec<String> = LANGUAGES
            .iter()
            .filter(|(c, _)| *c != code)
            .map(|(c, name)| format!(r#"<a href="../{c}/{id}.html" lang="{c}" hreflang="{c}">{name}</a>"#))
            .collect();
        format!(
            r#"<!DOCTYPE html>
<html lang="{code}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{about}">
{head}<link rel="stylesheet" href="../site.css">
</head>
<body>
<header>
<a class="name" href="index.html">{help}</a>
<input id="q" type="search" placeholder="{search}" aria-label="{search}" autocomplete="off">
<nav>{other}</nav>
</header>
<div class="page">
<div id="found"></div>
<p id="count" class="hidden" role="status" data-none="{none}"></p>
<main>
{body}</main>
<nav class="side" aria-label="{contents}">
{side}<p><a href="../manual-{code}.pdf">{manual} (PDF)</a></p>
<p><a href="{repo}">{program}</a></p>
<p class="soft">{newer}</p>
</nav>
</div>
<script src="../site.js"></script>
</body>
</html>
"#,
            title = escape(title),
            about = escape(about),
            help = escape(w.help),
            search = escape(w.search),
            other = other.join(" "),
            side = self.side(now),
            manual = escape(w.manual),
            repo = REPOSITORY,
            program = escape(w.program),
            none = escape(w.none),
            contents = escape(w.contents),
            newer = escape(w.newer),
        )
    }

    /// Writes the pages, the index and the search of the language.
    fn write(&mut self) {
        let help = self.words.help;
        for t in self.topics {
            let body = self.body(t);
            let about = about(t);
            let page = self.page(&t.id, &format!("{} – {help}", t.title), &about, Some(t), &body);
            let path = format!("{}/{}.html", self.code, t.id);
            self.files.insert(path, page.into_bytes());
        }
        let mut body = format!("<h1>{}</h1>\n<p>{}</p>\n", escape(help), escape(self.words.about));
        for id in [
            "getting-started",
            help::TUTORIALS_ID,
            "troubleshooting",
            "stitch-types",
            "lettering",
        ] {
            if let Some(t) = self.topics.iter().find(|t| t.id == id) {
                let _ = writeln!(
                    body,
                    r#"<h2><a href="{id}.html">{}</a></h2><p>{}</p>"#,
                    escape(&t.title),
                    escape(&about(t))
                );
            }
        }
        let page = self.page("index", help, self.words.about, None, &body);
        self.files
            .insert(format!("{}/index.html", self.code), page.into_bytes());
        self.files.insert(
            format!("{}/search.js", self.code),
            search_index(self.topics).into_bytes(),
        );
    }
}

/// The page of the program.
const REPOSITORY: &str = "https://github.com/K1ngNatsu/ShokujoDX";

/// The first text of a topic, for a list and for search engines: whole
/// sentences, to about 200 characters.
fn about(t: &Topic) -> String {
    let first = help::blocks(&t.body).into_iter().find_map(|b| match b {
        Block::Para(p) => Some(help::plain(&p)),
        Block::List(_, items) => items.first().map(|i| help::plain(i)),
        _ => None,
    });
    let text = first.unwrap_or_else(|| t.title.clone());
    let mut out = String::new();
    for part in text.split_inclusive(['.', '。']) {
        if !out.is_empty() && out.chars().count() + part.chars().count() > 200 {
            break;
        }
        out.push_str(part);
    }
    out.trim().to_string()
}

/// The index of the search as a script (`HELP_INDEX`).
fn search_index(topics: &[Topic]) -> String {
    let index = help::Index::new(topics);
    let (stop, same) = help::search_words();
    let sections: Vec<serde_json::Value> = index
        .sections
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let t = &topics[s.topic];
            let place = if s.number > 0 {
                format!("#s{}", s.number)
            } else {
                String::new()
            };
            let (terms, len) = index.words_of(i);
            let terms: BTreeMap<&String, &f32> = terms.iter().collect();
            serde_json::json!({
                "url": format!("{}.html{place}", t.id),
                "title": t.title,
                "heading": s.heading,
                "text": s.passages,
                "terms": terms,
                "len": len,
            })
        })
        .collect();
    let (df, avg) = index.counts();
    let df: BTreeMap<&String, &usize> = df.iter().collect();
    format!(
        "const HELP_INDEX = {{\"stop\":{},\"same\":{},\"df\":{},\"avg\":{avg},\"sections\":{}}};\nif (typeof module !== \"undefined\") module.exports = HELP_INDEX;\n",
        json(&stop),
        json(&same),
        json(&df),
        json(&sections)
    )
}

/// The first page: it goes to the language of the reader.
fn first_page() -> String {
    let links: String = LANGUAGES
        .iter()
        .map(|(c, name)| {
            format!(r#"<li><a href="{c}/index.html" lang="{c}">{name}</a> · <a href="manual-{c}.pdf">PDF</a></li>"#)
        })
        .collect();
    let codes = json(&LANGUAGES.map(|(c, _)| c));
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ShokujoDX Help</title>
<meta name="description" content="{}">
<link rel="stylesheet" href="site.css">
</head>
<body>
<main>
<h1>ShokujoDX Help</h1>
<ul>{links}</ul>
<p class="soft">{}</p>
</main>
<script>
const own = (navigator.languages || [navigator.language || "en"]).map((l) => l.slice(0, 2));
const code = own.find((l) => {codes}.includes(l));
if (code && location.hash !== '#languages') location.replace(code + "/index.html");
</script>
</body>
</html>
"#,
        escape(words("en").about),
        escape(words("en").newer)
    )
}

/// The addresses of all pages, for search engines.
fn site_map(files: &Files, base: &str) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for path in files.keys().filter(|p| p.ends_with(".html") && p.contains('/')) {
        let _ = writeln!(out, "<url><loc>{}{path}</loc></url>", escape(base));
    }
    out + "</urlset>\n"
}

/// All files of the site but the manuals and the movies. `movies`: the
/// tutorials with a movie in each language.
pub fn site(movies: &BTreeSet<String>, base: Option<&str>) -> Files {
    let before = crate::i18n::current().to_string();
    let mut files = Files::new();
    let ctx = egui::Context::default();
    for (code, _) in LANGUAGES {
        crate::i18n::set_language(code);
        let topics = help::all_topics(&ctx);
        Site {
            code,
            ids: topics.iter().map(|t| t.id.as_str()).collect(),
            topics: &topics,
            words: words(code),
            movies,
            base,
            files: &mut files,
        }
        .write();
    }
    crate::i18n::set_language(&before);
    files.insert("index.html".into(), first_page().into_bytes());
    files.insert("site.css".into(), STYLE.as_bytes().to_vec());
    files.insert("site.js".into(), SCRIPT.as_bytes().to_vec());
    if let Some(base) = base {
        files.insert("sitemap.xml".into(), site_map(&files, base).into_bytes());
    }
    // GitHub Pages: the files as they are.
    files.insert(".nojekyll".into(), Vec::new());
    files
}

/// The places that a page refers to (`href` and `src`).
fn places(html: &str) -> Vec<&str> {
    ["href=\"", "src=\""]
        .iter()
        .flat_map(|key| html.split(key).skip(1).filter_map(|p| p.split('"').next()))
        .collect()
}

/// The path of `place` from the folder of the page `from`.
fn resolve(from: &str, place: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for p in place.split('/') {
        match p {
            ".." => {
                assert!(parts.pop().is_some(), "{from}: {place} goes out of the site");
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Each page refers only to files of the site, with places that are there.
/// `more`: the files that another step writes.
fn check(files: &Files, more: &dyn Fn(&str) -> bool) {
    for (path, bytes) in files.iter().filter(|(p, _)| p.ends_with(".html")) {
        let html = std::str::from_utf8(bytes).unwrap();
        for place in places(html) {
            if place.starts_with("https://") {
                continue;
            }
            assert!(!place.starts_with('/') && !place.contains(':'), "{path}: {place}");
            let (file, anchor) = place.split_once('#').unwrap_or((place, ""));
            let to = resolve(path, file);
            assert!(
                files.contains_key(&to) || more(&to),
                "{path}: {place} is not on the site"
            );
            if !anchor.is_empty() {
                let page = std::str::from_utf8(&files[&to]).unwrap();
                assert!(page.contains(&format!("id=\"{anchor}\"")), "{path}: {place}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// The site has each topic in each language, and no link goes to
    /// nothing. The places of the search are places of the pages.
    #[test]
    fn the_site_has_each_topic_and_no_dead_link() {
        let movies = BTreeSet::from(["tutorial-first-design".to_string()]);
        let files = site(&movies, Some("https://example.org/x/help/"));
        let ctx = egui::Context::default();
        let topics = help::all_topics(&ctx);
        for (code, _) in LANGUAGES {
            for t in &topics {
                let page = &files[&format!("{code}/{}.html", t.id)];
                let page = std::str::from_utf8(page).unwrap();
                assert!(page.contains(&format!("<html lang=\"{code}\">")));
            }
        }
        check(&files, &|p| p.ends_with(".pdf") || p.ends_with(".gif"));
        let index = help::Index::new(&topics);
        for s in index.sections.iter().filter(|s| s.number > 0) {
            let page = std::str::from_utf8(&files[&format!("en/{}.html", topics[s.topic].id)]).unwrap();
            let mark = format!("id=\"s{}\">{}</h", s.number, escape(&s.heading));
            assert!(page.contains(&mark), "{}: {mark}", topics[s.topic].id);
        }
        let map = std::str::from_utf8(&files["sitemap.xml"]).unwrap();
        assert!(map.contains("<loc>https://example.org/x/help/ja/lettering.html</loc>"));
        // With no address, no page names one.
        assert!(!first_page().contains("canonical"));
        // The page with a picture in each row of its tables is small enough
        // for a phone, and the index of the search (over 1 MB) comes only
        // when the reader searches.
        let page = std::str::from_utf8(&files["en/stitch-types.html"]).unwrap();
        let small: usize = files
            .iter()
            .filter(|(p, _)| p.starts_with("samples/small/") && page.contains(p.as_str()))
            .map(|(_, b)| b.len())
            .sum();
        assert!(small > 100_000 && small < 1_500_000, "{small}");
        assert!(!page.contains("search.js"));
        // The text is before the list of the topics: for the keyboard and for
        // a screen reader, and as a phone shows it.
        assert!(page.find("<main>") < page.find("class=\"side\""));
        assert!(page.contains(&escape(words("en").newer)));
    }

    #[test]
    fn a_text_cannot_be_html() {
        assert_eq!(escape("a < b & \"c\""), "a &lt; b &amp; &quot;c&quot;");
        assert_eq!(resolve("de/x.html", "../pictures/a.png"), "pictures/a.png");
        assert_eq!(resolve("de/x.html", "y.html"), "de/y.html");
    }

    /// Writes the site, the manuals and the movies (see the top of this
    /// file).
    #[test]
    #[ignore = "writes the help as a website and manuals; run it by hand in a release build"]
    fn write_help_site() {
        let out = out_dir();
        let put = |path: &str, bytes: &[u8]| {
            let path = out.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        };
        let mb = |bytes: usize| bytes as f64 / 1e6;
        let which = std::env::var("EMB_HELP_MOVIES").unwrap_or_default();
        assert!(
            matches!(which.as_str(), "" | "0") || LANGUAGES.iter().any(|(c, _)| *c == which),
            "EMB_HELP_MOVIES: 0 or a language"
        );
        if which != "0" {
            // (Each thread has its own language and its own program.)
            let all: Vec<_> = LANGUAGES
                .iter()
                .filter(|(code, _)| which.is_empty() || *code == which)
                .flat_map(|(code, _)| movie::lessons().into_iter().map(move |l| (*code, l)))
                .collect();
            let (next, size) = (AtomicUsize::new(0), AtomicUsize::new(0));
            let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 8));
            std::thread::scope(|s| {
                for _ in 0..threads {
                    s.spawn(|| {
                        while let Some((code, (id, text))) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                            let gif = movie::of(id, text, code).unwrap_or_else(|e| panic!("{id} in {code}: {e}"));
                            size.fetch_add(gif.len(), Ordering::Relaxed);
                            put(&format!("{code}/movies/{id}.gif"), &gif);
                        }
                    });
                }
            });
            println!("{} movies: {:.1} MB", all.len(), mb(size.into_inner()));
        }
        if !matches!(which.as_str(), "" | "0") {
            return;
        }
        let there = |code: &str, id: &str| out.join(code).join("movies").join(format!("{id}.gif")).is_file();
        // (All tutorials, also when only one gets its movie again.)
        let movies: BTreeSet<String> = crate::tutorial_steps::step_files()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| LANGUAGES.iter().all(|(c, _)| there(c, id)))
            .collect();
        let base = std::env::var("EMB_HELP_URL").ok();
        assert!(
            (base.iter()).all(|b| b.starts_with("https://") && b.ends_with('/')),
            "EMB_HELP_URL: https://…/"
        );
        let mut files = site(&movies, base.as_deref());
        for (code, _) in LANGUAGES {
            let (pdf, pages) = manual::pdf(code);
            println!("The manual in {code}: {pages} pages, {:.1} MB", mb(pdf.len()));
            files.insert(format!("manual-{code}.pdf"), pdf);
        }
        check(&files, &|p| p.ends_with(".gif") && out.join(p).is_file());
        // The samples of before (PNG files) go.
        let samples = out.join("samples");
        for f in std::fs::read_dir(samples).into_iter().flatten().flatten() {
            if f.path().is_file() && !files.contains_key(&format!("samples/{}", f.file_name().to_string_lossy())) {
                std::fs::remove_file(f.path()).unwrap();
            }
        }
        // The pages of topics that are not there any more go.
        for (code, _) in LANGUAGES {
            for f in std::fs::read_dir(out.join(code)).into_iter().flatten().flatten() {
                let name = format!("{code}/{}", f.file_name().to_string_lossy());
                if name.ends_with(".html") && !files.contains_key(&name) {
                    std::fs::remove_file(f.path()).unwrap();
                }
            }
        }
        for (path, bytes) in &files {
            put(path, bytes);
        }
        println!(
            "{} files, {:.1} MB with no movies; {} tutorials with a movie. Open {}",
            files.len(),
            mb(files.values().map(Vec::len).sum()),
            movies.len(),
            out.join("index.html").display()
        );
        the_search_of_the_web_is_the_search_of_the_program(&out);
    }

    /// The questions of the help test give the same first answer on the web
    /// (only with Node.js on this computer).
    fn the_search_of_the_web_is_the_search_of_the_program(out: &std::path::Path) {
        const ASK: &str = "const [,site,code,...qs]=process.argv;const {helpSearch}=require(site+'/site.js');const d=require(site+'/'+code+'/search.js');for(const q of qs){const h=helpSearch(d,q,1)[0];console.log(h?d.sections[h.section].url+' '+JSON.stringify(h.passage):'-')}";
        let ctx = egui::Context::default();
        for (code, _) in LANGUAGES {
            crate::i18n::set_language(code);
            let topics = help::all_topics(&ctx);
            let index = help::Index::new(&topics);
            let questions: Vec<&str> = help::questions_of_users(code);
            let out = std::fs::canonicalize(out).unwrap();
            let site = out.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/");
            let run = std::process::Command::new("node")
                .args(["-e", ASK, site.as_str(), code])
                .args(&questions)
                .output();
            let Ok(run) = run else {
                println!("Node.js is not on this computer: the search of the web is not checked.");
                break;
            };
            assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
            let text = String::from_utf8(run.stdout).unwrap();
            let answers: Vec<&str> = text.lines().collect();
            assert_eq!(answers.len(), questions.len());
            for (q, a) in questions.iter().zip(answers) {
                let hit = &index.search(q, 1)[0];
                let want = format!("{}.html", topics[hit.topic].id);
                assert!(a.starts_with(&want), "{code}: {q}: {a}, not {want}");
                assert!(
                    a.ends_with(&json(&hit.snippet)),
                    "{code}: {q}: {a}, not {}",
                    hit.snippet
                );
            }
            println!("The search in {code}: {} questions as in the program.", questions.len());
        }
        crate::i18n::set_language("en");
    }
}
