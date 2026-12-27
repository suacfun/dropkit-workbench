//! Filesystem policy shared by all engines. Nothing in a plan can grant a path.
use crate::{Code, Problem, Result, model::Policy};
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

pub fn valid_leaf(s: &str) -> Result<()> {
    let base = s
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let device = ["CON", "NUL", "AUX", "PRN", "CONIN$", "CONOUT$", "CLOCK$"]
        .contains(&base.as_str())
        || ["COM", "LPT"].iter().any(|p| {
            base.strip_prefix(p)
                .is_some_and(|x| x.chars().count() == 1 && "0123456789¹²³".contains(x))
        });
    if s.trim().is_empty()
        || s.ends_with(['.', ' '])
        || s.encode_utf16().count() > 240
        || s.chars()
            .any(|x| x.is_control() || "\\/:*?\"<>|".contains(x))
        || device
    {
        return Err(Problem::invalid("invalid or reserved filename"));
    }
    Ok(())
}
pub fn key(p: &Path) -> String {
    p.to_string_lossy().to_uppercase()
}
pub fn check_len(p: &Path) -> Result<()> {
    if p.to_str().is_none_or(|s| s.encode_utf16().count() > 32000) {
        return Err(Problem::invalid("path length or encoding"));
    }
    Ok(())
}
pub fn validate_local(p: &Path) -> Result<()> {
    check_len(p)?;
    if !p.is_absolute() {
        return Err(Problem::invalid("absolute path required"));
    }
    for c in p.components() {
        match c {
            Component::Normal(name) => {
                let s = name.to_string_lossy();
                if s.contains(':') || s.ends_with(['.', ' ']) {
                    return Err(Problem::invalid("ambiguous path component"));
                }
            }
            Component::RootDir => {}
            Component::Prefix(prefix)
                if matches!(
                    prefix.kind(),
                    std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
                ) => {}
            _ => return Err(Problem::invalid("local paths without traversal only")),
        }
    }
    Ok(())
}

pub fn validate_path(p: &Path) -> Result<()> {
    validate_local(p)?;
    for a in p.ancestors() {
        let md = fs::symlink_metadata(a)?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if md.file_attributes() & 0x400 != 0 {
                return Err(Problem::new(Code::Unauthorized, "reparse point"));
            }
        }
        if md.is_symlink() {
            return Err(Problem::new(Code::Unauthorized, "symbolic link"));
        }
    }
    Ok(())
}
pub fn file(p: &Path) -> Result<fs::File> {
    validate_path(p)?;
    if !p.metadata()?.is_file() {
        return Err(Problem::invalid("regular file required"));
    }
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1).custom_flags(0x00200000);
    }
    let f = opts.open(p)?;
    if !f.metadata()?.is_file() {
        return Err(Problem::invalid("regular file required"));
    }
    Ok(f)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp(u64, SystemTime, Option<SystemTime>);
impl Stamp {
    pub fn read(p: &Path) -> Result<Self> {
        let f = file(p)?;
        let md = f.metadata()?;
        Ok(Self(md.len(), md.modified()?, md.created().ok()))
    }
    pub fn check(&self, p: &Path) -> Result<()> {
        if &Self::read(p)? != self {
            return Err(Problem::new(Code::Changed, "input metadata changed"));
        }
        Ok(())
    }
    pub fn bytes(&self) -> u64 {
        self.0
    }
}

pub fn output_root(first: &Path, chosen: Option<&Path>) -> Result<PathBuf> {
    let dir = match chosen {
        Some(d) => d.to_owned(),
        None => {
            let parent = first.parent().ok_or_else(|| Problem::invalid("parent"))?;
            validate_path(parent)?;
            let dir = parent.join("DropKit");
            if let Err(e) = fs::create_dir(&dir)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err(e.into());
            }
            dir
        }
    };
    validate_path(&dir)?;
    if !dir.is_dir() {
        return Err(Problem::invalid("output directory required"));
    }
    Ok(dir)
}

pub fn check_space(bytes: u64, available: u64) -> Result<()> {
    if available < bytes {
        return Err(Problem::new(Code::DiskFull, "insufficient free space"));
    }
    Ok(())
}

#[cfg(windows)]
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let src = wide(from);
    let dst = wide(to);
    // SAFETY: pointers refer to live NUL-terminated UTF-16 buffers. No REPLACE_EXISTING.
    if unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)?;
    if let Err(e) = fs::remove_file(from) {
        fs::remove_file(to)?;
        return Err(e);
    }
    Ok(())
}

pub fn publish(
    temp: &Path,
    dir: &Path,
    name: &str,
    policy: Policy,
    protected: &[PathBuf],
) -> Result<Option<PathBuf>> {
    valid_leaf(name)?;
    validate_path(dir)?;
    let leaf = Path::new(name);
    let stem = leaf.file_stem().unwrap_or_default().to_string_lossy();
    let ext = leaf
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for n in 0..10000 {
        let candidate = if n == 0 {
            name.to_owned()
        } else {
            format!("{stem} ({n}){ext}")
        };
        valid_leaf(&candidate)?;
        let dst = dir.join(&candidate);
        check_len(&dst)?;
        match move_new(temp, &dst) {
            Ok(()) => return Ok(Some(dst)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists || dst.try_exists()? => match policy
            {
                Policy::Number => continue,
                Policy::Skip => return Ok(None),
                Policy::Ask => {
                    return Err(Problem::new(Code::OutputConflict, "choose conflict policy"));
                }
                Policy::Overwrite => {
                    validate_path(&dst)?;
                    let canonical = dst.canonicalize()?;
                    if !dst.is_file()
                        || protected.iter().any(|p| {
                            p.canonicalize()
                                .map_or(true, |p| key(&p) == key(&canonical))
                        })
                    {
                        return Err(Problem::new(
                            Code::OutputConflict,
                            "source or non-file is protected",
                        ));
                    }
                    fs::rename(temp, &dst)?;
                    return Ok(Some(dst));
                }
            },
            Err(e) => return Err(e.into()),
        }
    }
    Err(Problem::new(Code::OutputConflict, "too many conflicts"))
}

/// Recover only private, flat stage files tied to an interrupted task. Never recurse.
pub fn recover_stage(task: &crate::model::Task) -> Result<()> {
    let Ok(id) = uuid::Uuid::parse_str(&task.id) else {
        return Ok(());
    };
    let Some(first) = task.request.files.first() else {
        return Ok(());
    };
    let Some(parent) = first.parent() else {
        return Ok(());
    };
    let root = task
        .request
        .directory
        .clone()
        .unwrap_or_else(|| parent.join("DropKit"));
    let stage = root.join(format!(".dropkit-{id}"));
    if !stage.try_exists()? {
        return Ok(());
    }
    validate_path(&stage)?;
    let marker = stage.join("owner");
    validate_path(&marker)?;
    if marker.metadata()?.len() != 36 || fs::read_to_string(&marker)? != task.id {
        return Err(Problem::new(Code::Unauthorized, "stage ownership"));
    }
    let mut entries = Vec::new();
    for entry in stage.read_dir()? {
        let entry = entry?;
        if entry.path() == marker {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("step-")
            || !name[5..]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.')
            || !entry.file_type()?.is_file()
        {
            return Err(Problem::new(Code::Unauthorized, "unknown stage item"));
        }
        validate_path(&entry.path())?;
        entries.push(entry.path());
    }
    for entry in entries {
        fs::remove_file(entry)?
    }
    fs::remove_file(marker)?;
    fs::remove_dir(stage)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filenames() {
        for bad in [
            "", "..", "CON.txt", "aux", "lPt1.PDF", "COM²", "..\\x", "x:secret", "a.", "a ", "a/b",
            "x?",
        ] {
            assert!(valid_leaf(bad).is_err(), "{bad}")
        }
        valid_leaf("中文 图像.png").unwrap();
    }
    #[test]
    fn disk_pressure() {
        assert_eq!(check_space(100, 99).unwrap_err().code, Code::DiskFull);
    }
    #[test]
    fn no_clobber() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let src = p.join("a.txt");
        let t = p.join("tmp");
        fs::write(&src, "a").unwrap();
        fs::write(&t, "b").unwrap();
        assert!(
            publish(
                &t,
                p,
                "a.txt",
                Policy::Overwrite,
                std::slice::from_ref(&src)
            )
            .is_err()
        );
        assert_eq!(publish(&t, p, "a.txt", Policy::Skip, &[]).unwrap(), None);
        assert_eq!(
            publish(&t, p, "a.txt", Policy::Number, &[]).unwrap(),
            Some(p.join("a (1).txt"))
        );
        assert_eq!(fs::read(src).unwrap(), b"a")
    }
}
