//! Read-only hash tools and staged operations on explicit file selections.
use crate::{
    Code, Problem, Result,
    control::Control,
    model::{Outcome, Policy, Request},
    paths::{self, Stamp},
    registry::Action,
};
use md5::Md5;
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256, Sha512};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;
const BLOCK: usize = 256 * 1024;
static WRITE_LOCK: Mutex<()> = Mutex::new(());

#[derive(schemars::JsonSchema, Clone, Copy, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Algorithm {
    #[default]
    Sha256,
    Blake3,
    Sha512,
    Md5,
}
#[derive(schemars::JsonSchema, Clone, Copy, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Casing {
    #[default]
    Keep,
    Upper,
    Lower,
}
#[derive(schemars::JsonSchema, Clone, Copy, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Rule {
    #[default]
    Extension,
    Type,
    Created,
    Modified,
    Size,
    Custom,
}
#[derive(schemars::JsonSchema, Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "FilesOptions")]
pub struct Options {
    pub algorithm: Algorithm,
    pub expected: String,
    pub export: bool,
    pub prefix: String,
    pub suffix: String,
    pub find: String,
    pub replace: String,
    pub regex: bool,
    pub insensitive: bool,
    pub sequence: bool,
    pub start: u32,
    pub digits: usize,
    pub date: bool,
    pub extension: String,
    pub casing: Casing,
    pub in_place: bool,
    pub rule: Rule,
    pub category: String,
}
impl Options {
    pub fn validate(&self) -> Result<()> {
        if self.digits > 9
            || self.start > 999_999_999
            || [
                &self.prefix,
                &self.suffix,
                &self.find,
                &self.replace,
                &self.extension,
                &self.category,
            ]
            .iter()
            .any(|v| v.len() > 240)
        {
            return Err(Problem::invalid("file parameters"));
        }
        if !self.expected.is_empty()
            && (!self.expected.bytes().all(|c| c.is_ascii_hexdigit())
                || self.expected.len()
                    != match self.algorithm {
                        Algorithm::Md5 => 32,
                        Algorithm::Sha512 => 128,
                        _ => 64,
                    })
        {
            return Err(Problem::invalid("expected digest length"));
        }
        if !self.extension.is_empty() && !self.extension.chars().all(|x| x.is_ascii_alphanumeric())
        {
            return Err(Problem::invalid("extension"));
        }
        if !self.category.is_empty() {
            paths::valid_leaf(&self.category)?
        }
        paths::valid_leaf(&format!("{}a{}.txt", self.prefix, self.suffix))?;
        self.pattern()?;
        Ok(())
    }
    pub fn pattern(&self) -> Result<Option<Regex>> {
        if self.find.is_empty() {
            return Ok(None);
        }
        let pat = if self.regex {
            self.find.clone()
        } else {
            regex::escape(&self.find)
        };
        Ok(Some(
            RegexBuilder::new(&pat)
                .case_insensitive(self.insensitive)
                .size_limit(2 * 1024 * 1024)
                .build()
                .map_err(|_| Problem::invalid("invalid or excessive regular expression"))?,
        ))
    }
    pub fn changed(&self, p: &Path, num: usize, re: Option<&Regex>) -> Result<String> {
        self.changed_with_date(p, p, num, re)
    }
    pub(crate) fn changed_with_date(
        &self,
        original: &Path,
        p: &Path,
        num: usize,
        re: Option<&Regex>,
    ) -> Result<String> {
        let mut stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| Problem::invalid("file name"))?
            .to_owned();
        if let Some(r) = re {
            stem = if self.regex {
                r.replace_all(&stem, self.replace.as_str())
            } else {
                r.replace_all(&stem, regex::NoExpand(&self.replace))
            }
            .into_owned();
        }
        let date = if self.date {
            format!("{}-", date(original, false)?)
        } else {
            String::new()
        };
        let seq = if self.sequence {
            format!(
                "{:0width$}-",
                self.start as usize + num,
                width = self.digits.clamp(1, 9)
            )
        } else {
            String::new()
        };
        let name = format!("{}{date}{seq}{stem}{}", self.prefix, self.suffix);
        let mut name = match self.casing {
            Casing::Keep => name,
            Casing::Upper => name.to_uppercase(),
            Casing::Lower => name.to_lowercase(),
        };
        let ext = if self.extension.is_empty() {
            p.extension().and_then(|s| s.to_str()).unwrap_or_default()
        } else {
            &self.extension
        };
        if !ext.is_empty() {
            name.push('.');
            name.push_str(ext)
        }
        paths::valid_leaf(&name)?;
        Ok(name)
    }
}
fn date(p: &Path, created: bool) -> Result<String> {
    let m = p.metadata()?;
    let clock = if created { m.created()? } else { m.modified()? };
    let instant = OffsetDateTime::from(clock);
    let local = UtcOffset::local_offset_at(instant)
        .map_err(|_| Problem::invalid("local time zone unavailable"))?;
    Ok(instant.to_offset(local).date().to_string())
}
fn hash(p: &Path, alg: Algorithm, ctx: &Control, report: bool) -> Result<String> {
    let mut f = paths::file(p)?;
    let size = f.metadata()?.len();
    let mut n = 0u64;
    let mut buf = vec![0; BLOCK];
    macro_rules! stream {
        ($h:expr) => {{
            let mut h = $h;
            loop {
                ctx.check()?;
                let count = f.read(&mut buf)?;
                if count == 0 {
                    break;
                }
                h.update(&buf[..count]);
                n += count as u64;
                if report {
                    ctx.update("hash", Some(n as f64 / size.max(1) as f64))?
                }
            }
            h.finalize()
        }};
    }
    Ok(match alg {
        Algorithm::Sha256 => stream!(Sha256::new())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        Algorithm::Sha512 => stream!(Sha512::new())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        Algorithm::Blake3 => stream!(blake3::Hasher::new()).to_hex().to_string(),
        Algorithm::Md5 => stream!(Md5::new())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    })
}
fn equal(p: &Path, q: &Path, ctx: &Control) -> Result<bool> {
    let (mut f, mut g) = (paths::file(p)?, paths::file(q)?);
    if f.metadata()?.len() != g.metadata()?.len() {
        return Ok(false);
    }
    let mut a = vec![0; BLOCK];
    let mut b = vec![0; BLOCK];
    loop {
        ctx.check()?;
        let n = f.read(&mut a)?;
        if n == 0 {
            return Ok(g.read(&mut b)? == 0);
        }
        g.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] {
            return Ok(false);
        }
    }
}
fn sample(p: &Path) -> Result<[u8; 32]> {
    let mut f = paths::file(p)?;
    let size = f.metadata()?.len();
    let mut data = vec![0; size.min(8192) as usize];
    if size <= 8192 {
        f.read_exact(&mut data)?
    } else {
        f.read_exact(&mut data[..4096])?;
        f.seek(SeekFrom::End(-4096))?;
        f.read_exact(&mut data[4096..])?;
    }
    Ok(*blake3::hash(&data).as_bytes())
}
fn groups(req: &Request, stamps: &[Stamp], ctx: &Control) -> Result<Outcome> {
    let mut sizes = BTreeMap::<u64, Vec<usize>>::new();
    for (i, s) in stamps.iter().enumerate() {
        sizes.entry(s.bytes()).or_default().push(i)
    }
    let mut samples = BTreeMap::new();
    let mut hashed = BTreeMap::new();
    let candidates = sizes
        .values()
        .filter(|v| v.len() > 1)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    for (n, &i) in candidates.iter().enumerate() {
        ctx.update("sample", Some(n as f64 / candidates.len() as f64))?;
        samples
            .entry((stamps[i].bytes(), sample(&req.files[i])?))
            .or_insert_with(Vec::new)
            .push(i);
    }
    let confirmed = samples
        .values()
        .filter(|v| v.len() > 1)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    for (n, &i) in confirmed.iter().enumerate() {
        ctx.update("hash", Some(n as f64 / confirmed.len() as f64))?;
        let h = hash(&req.files[i], Algorithm::Blake3, ctx, false)?;
        hashed.entry(h).or_insert_with(Vec::new).push(i);
    }
    let mut matches = vec![];
    let mut redundant = 0;
    for (h, ids) in hashed.iter().filter(|(_, g)| g.len() > 1) {
        ctx.update("compare", None)?;
        let p = &req.files[ids[0]];
        let mut files = vec![p];
        for &i in &ids[1..] {
            if equal(p, &req.files[i], ctx)? {
                files.push(&req.files[i]);
                redundant += stamps[i].bytes()
            }
        }
        if files.len() > 1 {
            matches.push(json!({"digest":h,"size":stamps[ids[0]].bytes(),"files":files}))
        }
    }
    stable(&req.files, stamps)?;
    ctx.commit()?;
    Ok(Outcome {
        data: json!({"groups":matches,"bytes":redundant}),
        ..Default::default()
    })
}
fn stable(files: &[PathBuf], stamps: &[Stamp]) -> Result<()> {
    for (p, s) in files.iter().zip(stamps) {
        s.check(p)?
    }
    Ok(())
}
fn checksum(req: &Request, o: &Options, stamps: &[Stamp], ctx: &Control) -> Result<Outcome> {
    let mut sums = Vec::new();
    let mut manifest = String::new();
    for (n, p) in req.files.iter().enumerate() {
        ctx.update("hash", Some(n as f64 / req.files.len() as f64))?;
        let digest = hash(p, o.algorithm, ctx, req.files.len() == 1)?;
        let matched = if o.expected.is_empty() {
            None
        } else {
            Some(o.expected.eq_ignore_ascii_case(&digest))
        };
        sums.push(json!({"file":p,"digest":digest,"matched":matched}));
        manifest.push_str(&format!(
            "{digest}  {}\n",
            p.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    stable(&req.files, stamps)?;
    let mut result = Outcome {
        data: json!({"hashes":sums,"algorithm":o.algorithm}),
        ..Default::default()
    };
    if o.export {
        let root = paths::output_root(&req.files[0], req.directory.as_deref())?;
        let mut tmp = tempfile::NamedTempFile::new_in(&root)?;
        tmp.write_all(manifest.as_bytes())?;
        tmp.as_file().sync_all()?;
        let path = tmp.into_temp_path();
        ctx.commit()?;
        let name = format!("checksums-{:?}.txt", o.algorithm);
        if let Some(dst) = ctx.publish(&path, &root, &name, req)? {
            result.output_files.push(dst);
            result.output_bytes = manifest.len() as u64;
        } else {
            result.warnings.push("skipped".into())
        }
    } else {
        ctx.commit()?
    }
    Ok(result)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mapping {
    pub source: PathBuf,
    pub target: PathBuf,
}
fn classify(p: &Path, o: &Options, re: Option<&Regex>) -> Result<String> {
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let folder = match o.rule {
        Rule::Type => {
            let mut bytes = Vec::new();
            paths::file(p)?.take(16384).read_to_end(&mut bytes)?;
            infer::get(&bytes)
                .and_then(|v| v.mime_type().split('/').next())
                .unwrap_or("other")
                .into()
        }
        Rule::Extension => {
            if ext.is_empty() {
                "other".into()
            } else {
                ext
            }
        }
        Rule::Created => date(p, true)?,
        Rule::Modified => date(p, false)?,
        Rule::Size => match p.metadata()?.len() {
            0..=1048575 => "under-1MiB",
            1048576..=104857599 => "1-100MiB",
            _ => "over-100MiB",
        }
        .into(),
        Rule::Custom => {
            if o.category.is_empty() || re.is_none() {
                return Err(Problem::invalid(
                    "custom rule requires pattern and category",
                ));
            }
            if re.is_some_and(|r| r.is_match(&p.file_name().unwrap_or_default().to_string_lossy()))
            {
                o.category.clone()
            } else {
                "other".into()
            }
        }
    };
    paths::valid_leaf(&folder)?;
    Ok(folder)
}
fn system_path(p: &Path) -> bool {
    [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
    ]
    .iter()
    .filter_map(std::env::var_os)
    .any(|x| paths::key(p).starts_with(&paths::key(Path::new(&x))))
}
pub fn preview(req: &Request) -> Result<Vec<Mapping>> {
    crate::execute::validate(req)?;
    let (o, rename) = match req.plan.first()? {
        Action::Rename(o) => (o, true),
        Action::Classify(o) => (o, false),
        _ => return Err(Problem::invalid("file mapping")),
    };
    let re = o.pattern()?;
    let src = req
        .files
        .iter()
        .map(|p| paths::key(p))
        .collect::<HashSet<_>>();
    if src.len() != req.files.len() {
        return Err(Problem::invalid("duplicate input path"));
    }
    let mut targets = HashSet::new();
    let mut result = Vec::new();
    for (i, p) in req.files.iter().enumerate() {
        paths::validate_path(p)?;
        let parent = p.parent().ok_or_else(|| Problem::invalid("parent"))?;
        let name = p
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| Problem::invalid("filename"))?;
        let in_place = rename && o.in_place;
        let root = if in_place {
            if parent != req.files[0].parent().unwrap_or(parent)
                || system_path(p)
                || p.metadata()?.permissions().readonly()
            {
                return Err(Problem::new(
                    Code::PermissionDenied,
                    "single writable non-system directory required",
                ));
            }
            parent.to_owned()
        } else {
            req.directory
                .clone()
                .unwrap_or_else(|| parent.join("DropKit"))
        };
        if root.try_exists()? {
            paths::validate_path(&root)?;
            if !root.is_dir() || root.metadata()?.permissions().readonly() {
                return Err(Problem::new(
                    Code::PermissionDenied,
                    "destination is not writable",
                ));
            }
        }
        let mut dst = if rename {
            root.join(o.changed(p, i, re.as_ref())?)
        } else {
            root.join(classify(p, o, re.as_ref())?).join(name)
        };
        paths::check_len(&dst)?;
        if let Some(parent) = dst.parent()
            && parent.try_exists()?
        {
            paths::validate_path(parent)?;
        }
        let mut k = paths::key(&dst);
        if !in_place && req.policy == Policy::Number {
            let original = dst.clone();
            let stem = original.file_stem().unwrap_or_default().to_string_lossy();
            let ext = original
                .extension()
                .map(|s| format!(".{}", s.to_string_lossy()))
                .unwrap_or_default();
            let mut n = 1;
            while dst.try_exists()? || targets.contains(&k) {
                if n > 10000 {
                    return Err(Problem::new(Code::OutputConflict, "too many collisions"));
                }
                dst = original.with_file_name(format!("{stem} ({n}){ext}"));
                k = paths::key(&dst);
                n += 1;
            }
        }
        if !targets.insert(k.clone())
            || dst.try_exists()?
                && !(in_place && src.contains(&k))
                && !(req.policy == Policy::Skip && !in_place)
        {
            return Err(Problem::new(
                Code::OutputConflict,
                format!("conflict at item {}", i + 1),
            ));
        }
        paths::valid_leaf(dst.file_name().and_then(|x| x.to_str()).unwrap_or_default())?;
        result.push(Mapping {
            source: p.clone(),
            target: dst,
        })
    }
    Ok(result)
}

fn inversions(ops: &[(PathBuf, PathBuf)]) -> bool {
    let mut ok = true;
    for (from, to) in ops.iter().rev() {
        if paths::move_new(to, from).is_err() {
            ok = false
        }
    }
    ok
}
/// Stage every input before any final move. This also handles cycles and case-only renames.
fn apply_map(map: &[Mapping], stamps: &[Stamp], ctx: &Control) -> Result<Outcome> {
    let dir = map[0]
        .source
        .parent()
        .ok_or_else(|| Problem::invalid("parent"))?;
    let id = Uuid::new_v4();
    let temps = (0..map.len())
        .map(|i| dir.join(format!(".dropkit-{id}-{i}.part")))
        .collect::<Vec<_>>();
    let journal = dir.join(format!(".dropkit-map-{id}.json"));
    let bytes = serde_json::to_vec_pretty(&json!({"version":1,"paths":map,"staging":temps}))?;
    stable(
        &map.iter().map(|m| m.source.clone()).collect::<Vec<_>>(),
        stamps,
    )?;
    ctx.commit()?;
    let mut jf = File::create_new(&journal)?;
    jf.write_all(&bytes)?;
    jf.sync_all()?;
    drop(jf);
    let mut ops = vec![];
    for pass in 0..2 {
        for (i, m) in map.iter().enumerate() {
            if m.source == m.target {
                continue;
            }
            let (from, to) = if pass == 0 {
                (&m.source, &temps[i])
            } else {
                (&temps[i], &m.target)
            };
            if let Err(e) = stamps[i]
                .check(from)
                .and_then(|_| paths::move_new(from, to).map_err(Problem::from))
            {
                if !inversions(&ops) {
                    return Err(Problem::new(Code::PartialCommit, journal.to_string_lossy()));
                }
                return Err(e);
            }
            ops.push((from.clone(), to.clone()));
        }
    }
    Ok(Outcome {
        output_files: map.iter().map(|m| m.target.clone()).collect(),
        output_bytes: stamps.iter().map(Stamp::bytes).sum(),
        data: json!({"mapping":map,"journal":journal}),
        ..Default::default()
    })
}
fn copy_mapped(req: &Request, map: &[Mapping], stamps: &[Stamp], ctx: &Control) -> Result<Outcome> {
    let mut staged = Vec::new();
    let mut out = Outcome::default();
    for (i, m) in map.iter().enumerate() {
        ctx.update("copying", Some(i as f64 / map.len() as f64))?;
        let dir = m
            .target
            .parent()
            .ok_or_else(|| Problem::invalid("parent"))?;
        let root = paths::output_root(&m.source, req.directory.as_deref())?;
        if dir != root
            && let Err(e) = fs::create_dir(dir)
            && e.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(e.into());
        }
        paths::validate_path(dir)?;
        if m.target.try_exists()? && req.policy == Policy::Skip {
            out.warnings.push("skipped".into());
            continue;
        }
        paths::check_space(stamps[i].bytes(), fs2::available_space(dir)?)?;
        let mut tmp = tempfile::Builder::new()
            .prefix(".dropkit-")
            .tempfile_in(dir)?;
        let mut f = paths::file(&m.source)?;
        let mut buf = vec![0; BLOCK];
        loop {
            ctx.check()?;
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            tmp.write_all(&buf[..n])?
        }
        tmp.as_file().sync_all()?;
        let path = tmp.into_temp_path();
        if !equal(&m.source, &path, ctx)? {
            return Err(Problem::new(Code::Changed, "copy mismatch"));
        }
        staged.push((path, &m.target, stamps[i].bytes()))
    }
    stable(&req.files, stamps)?;
    ctx.commit()?;
    for (path, dst, size) in staged {
        if let Err(e) = paths::move_new(&path, dst) {
            if !out.output_files.is_empty() {
                return Err(Problem::new(
                    Code::PartialCommit,
                    format!(
                        "{} copies published, sources preserved",
                        out.output_files.len()
                    ),
                ));
            }
            return Err(e.into());
        }
        out.output_files.push(dst.clone());
        out.output_bytes += size;
    }
    out.data = json!({"mapping":map});
    Ok(out)
}
pub fn process(req: &Request, stamps: &[Stamp], ctx: &Control) -> Result<Outcome> {
    match req.plan.first()? {
        Action::Checksum(o) => checksum(req, o, stamps, ctx),
        Action::Duplicates(_) => groups(req, stamps, ctx),
        Action::Rename(_) | Action::Classify(_) => {
            let _guard = WRITE_LOCK
                .lock()
                .map_err(|_| Problem::new(Code::Busy, "file operation"))?;
            ctx.check()?;
            let map = preview(req)?;
            if matches!(req.plan.first()?,Action::Rename(o) if o.in_place) {
                apply_map(&map, stamps, ctx)
            } else {
                copy_mapped(req, &map, stamps, ctx)
            }
        }
        _ => Err(Problem::invalid("file operation")),
    }
}
