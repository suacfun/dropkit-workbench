use crate::{
    Code, Problem, Result, images,
    model::{FileInfo, Kind, millis},
    paths,
    registry::registry,
};
use std::{io::Read, path::Path};

pub fn identify(path: &Path) -> Result<FileInfo> {
    identify_with_control(path, &crate::control::Control::default())
}
pub(crate) fn identify_with_control(
    path: &Path,
    ctx: &crate::control::Control,
) -> Result<FileInfo> {
    ctx.check()?;
    let f = paths::file(path)?;
    let md = f.metadata()?;
    let mut head = Vec::new();
    f.take(65536).read_to_end(&mut head)?;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let sig = infer::get(&head);
    let mime = sig
        .map(|t| t.mime_type())
        .unwrap_or("application/octet-stream")
        .to_string();
    let mut kind = Kind::Other;
    let mut properties = serde_json::Value::Null;
    let mut problem = None;
    if head.is_empty() {
        problem = Some(Problem::new(Code::CorruptedFile, "empty file"))
    } else if head.starts_with(b"%PDF-")
        || extension == "pdf"
            && head
                .iter()
                .take(1024)
                .copied()
                .collect::<Vec<_>>()
                .windows(5)
                .any(|x| x == b"%PDF-")
    {
        kind = Kind::Pdf;
        match crate::pdf::inspect(path) {
            Ok(v) => properties = v,
            Err(e) => problem = Some(e),
        }
    } else if matches!(
        image::guess_format(&head),
        Ok(image::ImageFormat::Png
            | image::ImageFormat::Jpeg
            | image::ImageFormat::WebP
            | image::ImageFormat::Bmp)
    ) {
        kind = Kind::Image;
        match images::inspect(path) {
            Ok(v) => {
                if v["animated"] == true {
                    problem = Some(Problem::new(Code::Animation, "animated PNG/WebP"))
                }
                properties = v
            }
            Err(e) => problem = Some(e),
        }
    } else if mime.starts_with("audio/")
        || mime.starts_with("video/")
        || matches!(
            extension.as_str(),
            "mp4"
                | "mov"
                | "mkv"
                | "webm"
                | "avi"
                | "mp3"
                | "aac"
                | "ogg"
                | "wav"
                | "m4a"
                | "flac"
                | "opus"
                | "mka"
        )
    {
        kind = if mime.starts_with("audio/")
            || matches!(
                extension.as_str(),
                "mp3" | "aac" | "wav" | "flac" | "m4a" | "ogg" | "opus"
            ) {
            Kind::Audio
        } else {
            Kind::Video
        };
        match crate::media::engine().and_then(|m| m.probe(path, ctx)) {
            Ok((k, v)) => {
                kind = k;
                properties = v
            }
            Err(e) => problem = Some(e),
        }
    } else if extension == "pdf" {
        problem = Some(Problem::new(Code::CorruptedFile, "PDF header"))
    } else if mime_guess::from_path(path)
        .first_raw()
        .is_some_and(|x| x.starts_with("image/"))
    {
        problem = Some(Problem::new(
            Code::UnsupportedFormat,
            "unsupported or mismatched image header",
        ))
    }
    let recommended = registry()
        .into_iter()
        .filter(|t| {
            t.available
                && t.inputs.contains(&kind)
                && (t.engine == "files" || problem.is_none())
                && !(t.id == "extract"
                    && properties["tracks"]
                        .as_array()
                        .is_some_and(|x| x.is_empty()))
        })
        .map(|t| t.id.to_string())
        .collect::<Vec<_>>();
    Ok(FileInfo {
        path: path.into(),
        name,
        size: md.len(),
        kind,
        mime,
        extension,
        created: md.created().ok().map(millis),
        modified: md.modified().ok().map(millis),
        readable: true,
        symlink: false,
        supported: !recommended.is_empty(),
        properties,
        recommended,
        problem,
    })
}
pub fn describe(p: &Path) -> FileInfo {
    identify(p).unwrap_or_else(|e| FileInfo {
        path: p.into(),
        name: p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        size: 0,
        kind: Kind::Other,
        mime: String::new(),
        extension: String::new(),
        created: None,
        modified: None,
        readable: false,
        symlink: p.is_symlink(),
        supported: false,
        properties: serde_json::Value::Null,
        recommended: vec![],
        problem: Some(e),
    })
}
