//! Page-level edits keep original content streams and resources. No rendering to bitmaps.
use crate::{Code, Problem, Result, control::Control, paths};
use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId, dictionary};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

const MAX_DOC: u64 = 128 * 1024 * 1024;
#[derive(schemars::JsonSchema, Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
#[schemars(rename = "PdfOptions")]
pub struct Options {
    pub pages: String,
    pub degrees: u16,
    pub chunk: usize,
    pub accept_signature: bool,
    pub plain_output: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            pages: String::new(),
            degrees: 90,
            chunk: 1,
            accept_signature: false,
            plain_output: false,
        }
    }
}
impl Options {
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.degrees, 90 | 180 | 270)
            || self.pages.len() > 8192
            || self.chunk == 0
            || self.chunk > 10000
        {
            return Err(Problem::invalid("PDF settings"));
        }
        if !self
            .pages
            .bytes()
            .all(|x| x.is_ascii_digit() || b", -".contains(&x))
        {
            return Err(Problem::invalid("page list"));
        }
        Ok(())
    }
}
fn invalid() -> Problem {
    Problem::new(Code::CorruptedFile, "invalid PDF structure")
}
fn load(p: &Path, password: Option<&str>) -> Result<Document> {
    let f = paths::file(p)?;
    if f.metadata()?.len() > MAX_DOC {
        return Err(Problem::limit("128 MiB PDF"));
    }
    let opts = LoadOptions {
        password: password.map(str::to_owned),
        max_decompressed_size: Some(32 * 1024 * 1024),
        ..Default::default()
    };
    let doc = Document::load_from_with_options(f, opts).map_err(|e| match e {
        lopdf::Error::InvalidPassword | lopdf::Error::Decryption(_) => {
            Problem::new(Code::Encrypted, "password required or incorrect")
        }
        _ => invalid(),
    })?;
    if doc.is_encrypted() {
        return Err(Problem::new(Code::Encrypted, "password required"));
    }
    if doc.objects.len() > 400000 || doc.max_id > 2_000_000 {
        return Err(Problem::limit("PDF object count"));
    }
    Ok(doc)
}
fn signed(doc: &Document) -> bool {
    doc.objects.values().any(|obj| {
        obj.as_dict().is_ok_and(|d| {
            d.has(b"ByteRange")
                || [b"Type".as_slice(), b"FT"].iter().any(|k| {
                    d.get(k)
                        .and_then(Object::as_name)
                        .is_ok_and(|t| t == b"Sig")
                })
        })
    })
}
fn attribute(doc: &Document, id: ObjectId, k: &[u8]) -> Result<Option<Object>> {
    let mut seen = HashSet::new();
    let mut current = id;
    loop {
        if !seen.insert(current) || seen.len() > 100 {
            return Err(invalid());
        }
        let d = doc.get_dictionary(current).map_err(|_| invalid())?;
        if let Ok(v) = d.get(k)
            && !matches!(v, Object::Null)
        {
            return Ok(Some(v.clone()));
        }
        match d.get(b"Parent") {
            Ok(Object::Reference(p)) => current = *p,
            _ => return Ok(None),
        }
    }
}
fn materialize(doc: &Document, id: ObjectId) -> Result<Dictionary> {
    let mut page = doc.get_dictionary(id).map_err(|_| invalid())?.clone();
    for key in [b"MediaBox".as_slice(), b"Resources", b"CropBox", b"Rotate"] {
        if let Some(value) = attribute(doc, id, key)? {
            page.set(key.to_vec(), value)
        }
    }
    if !page.has(b"MediaBox") {
        return Err(invalid());
    }
    Ok(page)
}
fn page_ids(d: &Document) -> Result<Vec<ObjectId>> {
    let pages = d.page_iter().take(10001).collect::<Vec<_>>();
    if pages.is_empty() {
        return Err(invalid());
    }
    if pages.len() > 10000 {
        return Err(Problem::limit("10000 pages"));
    }
    Ok(pages)
}
pub fn inspect(p: &Path) -> Result<Value> {
    let doc = match load(p, None) {
        Ok(d) => d,
        Err(e) if e.code == Code::Encrypted => return Ok(json!({"encrypted":true,"locked":true})),
        Err(e) => return Err(e),
    };
    let pages = page_ids(&doc)?;
    let sz = attribute(&doc, pages[0], b"MediaBox")?.and_then(|v| {
        let arr = doc.dereference(&v).ok()?.1.as_array().ok()?;
        if arr.len() != 4 {
            return None;
        }
        Some([
            arr[2].as_float().ok()? - arr[0].as_float().ok()?,
            arr[3].as_float().ok()? - arr[1].as_float().ok()?,
        ])
    });
    let form = doc.catalog().is_ok_and(|d| d.has(b"AcroForm"));
    let title = doc
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, i)| i.as_dict().ok())
        .and_then(|i| i.get(b"Title").ok())
        .and_then(|v| v.as_str().ok())
        .map(|x| {
            String::from_utf8_lossy(x)
                .chars()
                .take(150)
                .collect::<String>()
        });
    Ok(
        json!({"pages":pages.len(),"encrypted":doc.was_encrypted(),"locked":false,"signed":signed(&doc),"form":form,"version":doc.version,"pagePt":sz,"title":title}),
    )
}
pub fn selection(s: &str, total: usize) -> Result<Vec<usize>> {
    if total == 0 || total > 10000 {
        return Err(Problem::limit("pages"));
    }
    if s.trim().is_empty() {
        return Ok((0..total).collect());
    }
    let num = |x: &str| {
        x.trim()
            .parse::<usize>()
            .ok()
            .filter(|&p| p > 0 && p <= total)
            .ok_or_else(|| Problem::invalid("page out of range"))
    };
    let mut out = vec![];
    let mut used = HashSet::new();
    for part in s.split(',') {
        let (a, b) = if let Some((a, b)) = part.split_once('-') {
            (num(a)?, num(b)?)
        } else {
            let x = num(part)?;
            (x, x)
        };
        for i in 0..=a.abs_diff(b) {
            let page = if b >= a { a + i } else { a - i };
            if !used.insert(page) {
                return Err(Problem::invalid("duplicate page"));
            }
            out.push(page - 1);
        }
    }
    Ok(out)
}
fn restructure(doc: &mut Document, ids: &[ObjectId]) -> Result<()> {
    let parent = doc.new_object_id();
    for &id in ids {
        let mut page = materialize(doc, id)?;
        page.set("Parent", parent);
        doc.objects.insert(id, Object::Dictionary(page));
    }
    let kids = ids
        .iter()
        .map(|p| Object::Reference(*p))
        .collect::<Vec<_>>();
    doc.objects.insert(
        parent,
        Object::Dictionary(dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>ids.len() as i64}),
    );
    let root = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>parent});
    doc.trailer.set("Root", root);
    doc.trailer.remove(b"Prev");
    doc.trailer.remove(b"XRefStm");
    doc.prune_objects();
    Ok(())
}
fn write(mut doc: Document, p: &Path, count: usize, ctx: &Control) -> Result<()> {
    ctx.check()?;
    if doc.was_encrypted() {
        doc.encryption_state = None;
        doc.trailer.remove(b"Encrypt");
    }
    let mut f = std::fs::File::create_new(p)?;
    doc.save_to(&mut f)?;
    f.sync_all()?;
    drop(f);
    drop(doc);
    if page_ids(&load(p, None)?)?.len() != count {
        return Err(invalid());
    }
    Ok(())
}
fn authorized(p: &Path, o: &Options, ctx: &Control) -> Result<Document> {
    let doc = load(p, ctx.password(p))?;
    if doc.was_encrypted() && !o.plain_output {
        return Err(Problem::new(Code::Encrypted, "confirm unencrypted output"));
    }
    if signed(&doc) && !o.accept_signature {
        return Err(Problem::new(Code::Signed, "confirmation required"));
    }
    Ok(doc)
}
pub fn process(
    files: &[PathBuf],
    dest: &Path,
    tool: &str,
    o: &Options,
    ctx: &Control,
) -> Result<(Vec<PathBuf>, Vec<String>, Value)> {
    o.validate()?;
    let mut warnings = Vec::new();
    let mut outputs = Vec::new();
    let path = dest.with_extension("pdf");
    let count;
    if tool == "pdfMerge" {
        if !(2..=128).contains(&files.len()) {
            return Err(Problem::invalid("merge 2–128 PDFs"));
        }
        let mut merged = Document::with_version("1.7");
        let mut pages = Vec::new();
        let mut size = 0;
        for (i, p) in files.iter().enumerate() {
            ctx.update("pages", Some(i as f64 / files.len() as f64))?;
            size += p.metadata()?.len();
            if size > MAX_DOC {
                return Err(Problem::limit("128 MiB PDF batch"));
            }
            let mut d = authorized(p, o, ctx)?;
            if signed(&d) && !warnings.iter().any(|w| w == "Signed") {
                warnings.push("Signed".to_string())
            }
            for id in page_ids(&d)? {
                let fixed = materialize(&d, id)?;
                d.objects.insert(id, Object::Dictionary(fixed));
            }
            d.renumber_objects_with(merged.max_id + 1);
            pages.extend(page_ids(&d)?);
            if pages.len() > 10000 {
                return Err(Problem::limit("10000 pages"));
            }
            merged.max_id = d.max_id;
            merged.objects.extend(d.objects);
        }
        count = pages.len();
        restructure(&mut merged, &pages)?;
        write(merged, &path, count, ctx)?;
        outputs.push(path);
    } else {
        let mut doc = authorized(&files[0], o, ctx)?;
        if signed(&doc) {
            warnings.push("Signed".into())
        }
        let ids = page_ids(&doc)?;
        let selected = selection(&o.pages, ids.len())?;
        if tool == "pdfReorder" && selected.len() != ids.len() {
            return Err(Problem::invalid("reorder requires every page once"));
        }
        if tool == "pdfRotate" {
            count = ids.len();
            for (i, num) in selected.iter().enumerate() {
                ctx.update("pages", Some(i as f64 / selected.len() as f64))?;
                let id = ids[*num];
                let rotation = attribute(&doc, id, b"Rotate")?
                    .and_then(|r| doc.dereference(&r).ok()?.1.as_i64().ok())
                    .unwrap_or_default()
                    .rem_euclid(360);
                doc.get_dictionary_mut(id)
                    .map_err(|_| invalid())?
                    .set("Rotate", (rotation + i64::from(o.degrees)) % 360);
            }
            write(doc, &path, count, ctx)?;
            outputs.push(path)
        } else {
            let chosen = selected.iter().map(|i| ids[*i]).collect::<Vec<_>>();
            count = chosen.len();
            if tool == "pdfSplit" {
                let n = count.div_ceil(o.chunk);
                if n > 500
                    || files[0].metadata()?.len().saturating_mul(n as u64) > 4 * 1024 * 1024 * 1024
                {
                    return Err(Problem::limit("split workload"));
                }
                for (i, group) in chosen.chunks(o.chunk).enumerate() {
                    ctx.update("pages", Some(i as f64 / n as f64))?;
                    let mut part = doc.clone();
                    restructure(&mut part, group)?;
                    let file = dest.with_extension(format!("{i}.pdf"));
                    write(part, &file, group.len(), ctx)?;
                    outputs.push(file)
                }
            } else {
                restructure(&mut doc, &chosen)?;
                write(doc, &path, count, ctx)?;
                outputs.push(path)
            }
        }
    }
    if tool != "pdfRotate" {
        warnings.push("pdfStructure".into())
    }
    Ok((outputs, warnings, json!({"pages":count})))
}
