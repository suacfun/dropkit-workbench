use crate::{
    Code, Problem, Result, images, media,
    model::{Kind, Plan, Resources},
};
use serde::{Deserialize, Serialize};

#[derive(schemars::JsonSchema, Debug, Clone, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    tag = "tool",
    content = "options"
)]
pub enum Action {
    Rename(crate::files::Options),
    Classify(crate::files::Options),
    Duplicates(crate::files::Options),
    Checksum(crate::files::Options),
    PdfMerge(crate::pdf::Options),
    PdfSplit(crate::pdf::Options),
    PdfExtract(crate::pdf::Options),
    PdfReorder(crate::pdf::Options),
    PdfRotate(crate::pdf::Options),
    VideoConvert(media::Options),
    VideoCompress(media::Options),
    VideoTrim(media::Options),
    Gif(media::Options),
    Extract(media::Options),
    AudioConvert(media::Options),
    AudioTrim(media::Options),
    AudioJoin(media::Options),
    Volume(media::Options),
    StripAudio(media::Options),
    Convert(images::Options),
    Compress(images::Options),
    Resize(images::Options),
    StripImage(images::Options),
}
#[derive(schemars::JsonSchema, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub enabled: bool,
    pub action: Action,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spec {
    pub id: &'static str,
    pub category: &'static str,
    pub icon: &'static str,
    pub inputs: Vec<Kind>,
    pub output: Option<Kind>,
    pub engine: &'static str,
    pub group: bool,
    pub batch: bool,
    pub preview: bool,
    pub cancel: bool,
    pub available: bool,
    pub version: u32,
    pub resources: Resources,
    pub defaults: Action,
    pub schema: &'static str,
}
impl Action {
    pub fn id(&self) -> &'static str {
        match self {
            Self::Rename(_) => "rename",
            Self::Classify(_) => "classify",
            Self::Duplicates(_) => "duplicates",
            Self::Checksum(_) => "checksum",
            Self::PdfMerge(_) => "pdfMerge",
            Self::PdfSplit(_) => "pdfSplit",
            Self::PdfExtract(_) => "pdfExtract",
            Self::PdfReorder(_) => "pdfReorder",
            Self::PdfRotate(_) => "pdfRotate",
            Self::VideoConvert(_) => "videoConvert",
            Self::VideoCompress(_) => "videoCompress",
            Self::VideoTrim(_) => "videoTrim",
            Self::Gif(_) => "gif",
            Self::Extract(_) => "extract",
            Self::AudioConvert(_) => "audioConvert",
            Self::AudioTrim(_) => "audioTrim",
            Self::AudioJoin(_) => "audioJoin",
            Self::Volume(_) => "volume",
            Self::StripAudio(_) => "stripAudio",
            Self::Convert(_) => "convert",
            Self::Compress(_) => "compress",
            Self::Resize(_) => "resize",
            Self::StripImage(_) => "stripImage",
        }
    }
    pub fn validate(&self) -> Result<()> {
        match self {
            Action::Rename(o)
            | Action::Classify(o)
            | Action::Duplicates(o)
            | Action::Checksum(o) => o.validate(),
            Action::PdfMerge(o)
            | Action::PdfSplit(o)
            | Action::PdfExtract(o)
            | Action::PdfReorder(o)
            | Action::PdfRotate(o) => o.validate(),
            Action::VideoConvert(o)
            | Action::VideoCompress(o)
            | Action::VideoTrim(o)
            | Action::Gif(o)
            | Action::Extract(o)
            | Action::AudioConvert(o)
            | Action::AudioTrim(o)
            | Action::AudioJoin(o)
            | Action::Volume(o)
            | Action::StripAudio(o) => o.validate_for(self.id()),
            Self::Convert(o) | Self::Compress(o) | Self::Resize(o) | Self::StripImage(o) => {
                o.validate()
            }
        }
    }
    pub fn spec(&self) -> Spec {
        let (category, icon, inputs, output, engine, group, preview, memory, schema) = match self {
            Action::Rename(_)
            | Action::Classify(_)
            | Action::Duplicates(_)
            | Action::Checksum(_) => (
                "files",
                "files",
                vec![
                    Kind::Image,
                    Kind::Pdf,
                    Kind::Video,
                    Kind::Audio,
                    Kind::Other,
                ],
                None,
                "files",
                true,
                false,
                64,
                "files",
            ),
            Action::PdfMerge(_)
            | Action::PdfSplit(_)
            | Action::PdfExtract(_)
            | Action::PdfReorder(_)
            | Action::PdfRotate(_) => (
                "pdf",
                "pdf",
                vec![Kind::Pdf],
                if matches!(self, Self::PdfSplit(_)) {
                    None
                } else {
                    Some(Kind::Pdf)
                },
                "lopdf",
                matches!(self, Self::PdfMerge(_)),
                false,
                768,
                "pdf",
            ),
            Self::VideoConvert(_) | Self::VideoCompress(_) | Self::VideoTrim(_) => (
                "video",
                "video",
                vec![Kind::Video],
                Some(Kind::Video),
                "ffmpeg",
                false,
                false,
                1024,
                "media",
            ),
            Self::Gif(_) => (
                "video",
                "video",
                vec![Kind::Video],
                None,
                "ffmpeg",
                false,
                false,
                1536,
                "media",
            ),
            Self::Extract(_) => (
                "video",
                "audio",
                vec![Kind::Video],
                Some(Kind::Audio),
                "ffmpeg",
                false,
                false,
                256,
                "media",
            ),
            Self::AudioConvert(_)
            | Self::AudioTrim(_)
            | Self::AudioJoin(_)
            | Self::Volume(_)
            | Self::StripAudio(_) => (
                "audio",
                "audio",
                vec![Kind::Audio],
                Some(Kind::Audio),
                "ffmpeg",
                matches!(self, Self::AudioJoin(_)),
                false,
                256,
                "media",
            ),
            Self::Convert(_) | Self::Compress(_) | Self::Resize(_) | Self::StripImage(_) => (
                "image",
                "image",
                vec![Kind::Image],
                Some(Kind::Image),
                "image",
                false,
                true,
                1024,
                "image",
            ),
        };
        Spec {
            id: self.id(),
            category,
            icon,
            inputs,
            output,
            engine,
            group,
            batch: true,
            preview,
            cancel: true,
            available: true,
            version: 1,
            resources: Resources {
                cpu: memory >= 256,
                memory_mb: memory,
                external: engine == "ffmpeg",
            },
            defaults: self.clone(),
            schema,
        }
    }
}
pub fn registry() -> Vec<Spec> {
    use Action::*;
    [
        Convert(images::Options {
            format: images::Format::Webp,
            ..Default::default()
        }),
        Compress(images::Options::default()),
        Resize(images::Options::default()),
        StripImage(images::Options::default()),
        VideoConvert(media::Options::default()),
        VideoCompress(media::Options::default()),
        VideoTrim(media::Options::default()),
        Gif(media::Options::gif()),
        Extract(media::Options::audio()),
        AudioConvert(media::Options::audio()),
        AudioTrim(media::Options::audio()),
        AudioJoin(media::Options::audio()),
        Volume(media::Options::audio()),
        StripAudio(media::Options::audio()),
        PdfMerge(crate::pdf::Options::default()),
        PdfSplit(crate::pdf::Options::default()),
        PdfExtract(crate::pdf::Options::default()),
        PdfReorder(crate::pdf::Options::default()),
        PdfRotate(crate::pdf::Options::default()),
        Rename(crate::files::Options::default()),
        Classify(crate::files::Options::default()),
        Duplicates(crate::files::Options::default()),
        Checksum(crate::files::Options::default()),
    ]
    .iter()
    .map(|a| {
        let mut spec = a.spec();
        if spec.engine == "ffmpeg" {
            spec.available = media::engine().is_ok_and(|m| {
                let caps = &m.caps;
                let fmt = if spec.id == "stripAudio" {
                    Some("copy".into())
                } else if spec.category == "audio" || spec.id == "extract" {
                    caps.audio_formats
                        .first()
                        .cloned()
                        .or_else(|| (spec.id == "extract").then(|| "copy".into()))
                } else if spec.id == "gif" {
                    caps.gif.then(|| "gif".into())
                } else {
                    caps.video_formats
                        .iter()
                        .find(|fmt| !fmt.video.is_empty() && !fmt.audio.is_empty())
                        .or_else(|| caps.video_formats.iter().find(|fmt| !fmt.video.is_empty()))
                        .map(|fmt| fmt.name.clone())
                };
                if let Some(fmt) = fmt {
                    match &mut spec.defaults {
                        Action::VideoConvert(o)
                        | Action::VideoCompress(o)
                        | Action::VideoTrim(o)
                        | Action::Gif(o)
                        | Action::Extract(o)
                        | Action::AudioConvert(o)
                        | Action::AudioTrim(o)
                        | Action::AudioJoin(o)
                        | Action::Volume(o)
                        | Action::StripAudio(o) => o.format = fmt,
                        _ => {}
                    }
                    true
                } else {
                    false
                }
            });
        }
        spec
    })
    .collect()
}
impl Plan {
    pub fn active(&self) -> impl Iterator<Item = &Action> {
        self.steps.iter().filter(|s| s.enabled).map(|s| &s.action)
    }
    pub fn validate(&self) -> Result<()> {
        if self.version != 1
            || self.steps.len() > 24
            || self.active().next().is_none()
            || self.name.len() > 240
            || self.id.len() > 100
            || self.id.is_empty()
        {
            return Err(Problem::invalid("workflow version, name or step count"));
        }
        for step in &self.steps {
            step.action.validate()?;
            if let Action::Rename(o) = &step.action
                && o.in_place
                && (self.steps.len() > 1 || self.id != "single")
            {
                return Err(Problem::new(
                    Code::Unauthorized,
                    "in-place operation requires standalone confirmation",
                ));
            }
        }
        let mut previous = None;
        for (i, action) in self.active().enumerate() {
            let spec = action.spec();
            let rename = matches!(action,Action::Rename(o) if !o.in_place&&o.extension.is_empty());
            if i > 0
                && ((spec.group && !rename) || previous.is_none_or(|k| !spec.inputs.contains(&k)))
            {
                return Err(Problem::new(Code::Incompatible, action.id()));
            }
            previous = spec.output;
        }
        Ok(())
    }
    pub fn first(&self) -> Result<&Action> {
        self.active()
            .next()
            .ok_or_else(|| Problem::invalid("empty plan"))
    }
    pub fn resources(&self) -> Resources {
        self.active().map(|a| a.spec().resources).fold(
            Resources {
                cpu: false,
                memory_mb: 1,
                external: false,
            },
            |x, y| Resources {
                cpu: x.cpu || y.cpu,
                external: x.external || y.external,
                memory_mb: x.memory_mb.max(y.memory_mb),
            },
        )
    }
}
