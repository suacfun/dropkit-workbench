use crate::{Code, Problem, Result, control::Control, paths};
use base64::prelude::*;
use image::{
    DynamicImage, GenericImageView, ImageDecoder, ImageEncoder, ImageFormat, ImageReader,
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType, PngDecoder, PngEncoder},
        webp::{WebPDecoder, WebPEncoder},
    },
    imageops::FilterType::Lanczos3,
    metadata::Orientation,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Write},
    path::Path,
};
const MAX_PIXELS: u64 = 40_000_000;
const MAX_BYTES: u64 = 256 * 1024 * 1024;

#[derive(schemars::JsonSchema, Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Keep,
    Png,
    Jpeg,
    #[default]
    Webp,
    Bmp,
}
impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Keep => "",
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
        }
    }
    pub fn detect(f: ImageFormat) -> Result<Self> {
        match f {
            ImageFormat::Png => Ok(Self::Png),
            ImageFormat::Jpeg => Ok(Self::Jpeg),
            ImageFormat::WebP => Ok(Self::Webp),
            ImageFormat::Bmp => Ok(Self::Bmp),
            _ => Err(Problem::new(
                Code::UnsupportedFormat,
                "static PNG/JPEG/WebP/BMP only",
            )),
        }
    }
}
#[derive(schemars::JsonSchema, Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Fit {
    #[default]
    Bounds,
    Width,
    Height,
    Percent,
    Exact,
    Fill,
    Crop,
}
#[derive(schemars::JsonSchema, Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
#[schemars(rename = "ImagesOptions")]
pub struct Options {
    pub format: Format,
    pub quality: u8,
    pub fit: Fit,
    pub width: u32,
    pub height: u32,
    pub percent: u32,
    pub left: u32,
    pub top: u32,
    pub upscale: bool,
    pub background: Option<String>,
    pub keep_exif: bool,
    pub allow_color_loss: bool,
    pub target_kb: Option<u32>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            format: Format::Keep,
            quality: 85,
            fit: Fit::Bounds,
            width: 1920,
            height: 1080,
            percent: 50,
            left: 0,
            top: 0,
            upscale: false,
            background: None,
            keep_exif: false,
            allow_color_loss: false,
            target_kb: None,
        }
    }
}
impl Options {
    pub fn validate(&self) -> Result<()> {
        if !(1..=100).contains(&self.quality)
            || !(1..=500).contains(&self.percent)
            || self.target_kb.is_some_and(|x| !(1..=262144).contains(&x))
        {
            return Err(Problem::invalid("quality / scale / target"));
        }
        dimensions(self.width, self.height)?;
        if let Some(c) = &self.background {
            color(c)?;
        }
        Ok(())
    }
}
fn dimensions(w: u32, h: u32) -> Result<()> {
    if w == 0 || h == 0 || w > 32768 || h > 32768 || w as u64 * h as u64 > MAX_PIXELS {
        return Err(Problem::limit("40 MP, 32768 px/side"));
    }
    Ok(())
}
fn color(s: &str) -> Result<[u8; 3]> {
    if s.len() != 7 || !s.starts_with('#') || !s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Problem::invalid("#RRGGBB"));
    }
    let v = u32::from_str_radix(&s[1..], 16)
        .map_err(|_| Problem::invalid("color"))?
        .to_be_bytes();
    Ok([v[1], v[2], v[3]])
}
fn reader(p: &Path) -> Result<ImageReader<BufReader<File>>> {
    let f = paths::file(p)?;
    if f.metadata()?.len() > MAX_BYTES {
        return Err(Problem::limit("256 MiB encoded image"));
    }
    let mut r = ImageReader::new(BufReader::new(f)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(32768);
    limits.max_image_height = Some(32768);
    limits.max_alloc = Some(384 * 1024 * 1024);
    r.limits(limits);
    Ok(r)
}
fn animated(p: &Path, f: Format) -> Result<bool> {
    let input = BufReader::new(paths::file(p)?);
    Ok(match f {
        Format::Png => PngDecoder::new(input)?.is_apng()?,
        Format::Webp => WebPDecoder::new(input)?.has_animation(),
        _ => false,
    })
}
pub fn inspect(p: &Path) -> Result<serde_json::Value> {
    let r = reader(p)?;
    let f = Format::detect(
        r.format()
            .ok_or_else(|| Problem::new(Code::CorruptedFile, "image header"))?,
    )?;
    let mut dec = r.into_decoder()?;
    let (mut w, mut h) = dec.dimensions();
    dimensions(w, h)?;
    let orientation = dec.orientation()?.to_exif();
    if orientation >= 5 {
        std::mem::swap(&mut w, &mut h)
    }
    let mut tags = std::collections::BTreeMap::new();
    if let Some(bytes) = dec.exif_metadata()?
        && bytes.len() < 4_194_304
        && let Ok(exif) = exif::Reader::new().read_raw(bytes)
    {
        for f in exif.fields().take(128) {
            tags.insert(
                f.tag.to_string(),
                f.display_value()
                    .with_unit(&exif)
                    .to_string()
                    .chars()
                    .take(256)
                    .collect::<String>(),
            );
        }
    }
    Ok(
        serde_json::json!({"width":w,"height":h,"color":format!("{:?}",dec.color_type()),"alpha":dec.color_type().has_alpha(),"animated":animated(p,f)?,"exif":tags,"orientation":orientation,"icc":dec.icc_profile()?.is_some(),"format":f}),
    )
}
fn resize(im: DynamicImage, o: &Options) -> Result<DynamicImage> {
    let (w, h) = im.dimensions();
    let (x, y) = (o.width, o.height);
    if o.fit == Fit::Crop {
        if o.left.saturating_add(x) > w || o.top.saturating_add(y) > h {
            return Err(Problem::invalid("crop exceeds source"));
        }
        return Ok(im.crop_imm(o.left, o.top, x, y));
    }
    let (sx, sy) = (x as f64 / w as f64, y as f64 / h as f64);
    if matches!(o.fit, Fit::Fill | Fit::Exact) {
        if !o.upscale && (sx > 1. || sy > 1.) {
            return Err(Problem::invalid("upscale disabled"));
        }
        if o.fit == Fit::Exact {
            return Ok(im.resize_exact(x, y, Lanczos3));
        }
        let scale = sx.max(sy);
        let cw = (x as f64 / scale).round().clamp(1., w as f64) as u32;
        let ch = (y as f64 / scale).round().clamp(1., h as f64) as u32;
        return Ok(im
            .crop_imm((w - cw) / 2, (h - ch) / 2, cw, ch)
            .resize_exact(x, y, Lanczos3));
    }
    let factor = match o.fit {
        Fit::Width => sx,
        Fit::Height => sy,
        Fit::Percent => o.percent as f64 / 100.,
        _ => sx.min(sy),
    };
    let scale = if o.upscale { factor } else { factor.min(1.) };
    let nw = (w as f64 * scale).round().max(1.) as u32;
    let nh = (h as f64 * scale).round().max(1.) as u32;
    dimensions(nw, nh)?;
    if (w, h) == (nw, nh) {
        return Ok(im);
    }
    Ok(im.resize_exact(nw, nh, Lanczos3))
}

fn flatten(im: DynamicImage, bg: Option<&str>) -> Result<DynamicImage> {
    let Some(bg) = bg else {
        return Err(Problem::new(
            Code::Transparency,
            "select an opaque background",
        ));
    };
    let rgb = color(bg)?;
    let mut out = image::RgbImage::new(im.width(), im.height());
    for (x, y, p) in im.pixels() {
        let a = p.0[3] as u32;
        let mut v = rgb;
        for (i, b) in v.iter_mut().enumerate() {
            *b = ((p.0[i] as u32 * a + *b as u32 * (255 - a) + 127) / 255) as u8
        }
        out.put_pixel(x, y, image::Rgb(v));
    }
    Ok(DynamicImage::ImageRgb8(out))
}
struct Render {
    im: DynamicImage,
    format: Format,
    icc: Option<Vec<u8>>,
    exif: Option<Vec<u8>>,
    warnings: Vec<String>,
}
impl Render {
    fn encode(&self, q: u8) -> Result<Vec<u8>> {
        let mut buf = Vec::new();
        fn write<E: ImageEncoder>(mut enc: E, render: &Render, pix: &DynamicImage) -> Result<()> {
            if let Some(c) = &render.icc {
                enc.set_icc_profile(c.clone())
                    .map_err(|_| Problem::new(Code::ColorProfile, "ICC"))?
            }
            if let Some(e) = &render.exif {
                enc.set_exif_metadata(e.clone())
                    .map_err(|_| Problem::new(Code::UnsupportedFormat, "EXIF"))?
            }
            enc.write_image(
                pix.as_bytes(),
                pix.width(),
                pix.height(),
                pix.color().into(),
            )?;
            Ok(())
        }
        match self.format {
            Format::Jpeg => write(JpegEncoder::new_with_quality(&mut buf, q), self, &self.im)?,
            Format::Png => write(
                PngEncoder::new_with_quality(&mut buf, CompressionType::Best, FilterType::Adaptive),
                self,
                &self.im,
            )?,
            Format::Webp => write(WebPEncoder::new_lossless(&mut buf), self, &self.im)?,
            Format::Bmp => write(
                image::codecs::bmp::BmpEncoder::new(&mut buf),
                self,
                &self.im,
            )?,
            Format::Keep => return Err(Problem::invalid("no output format")),
        }
        Ok(buf)
    }
}
pub fn process(
    path: &Path,
    dest: &Path,
    tool: &str,
    o: &Options,
    ctx: &Control,
) -> Result<(std::path::PathBuf, Vec<String>, serde_json::Value)> {
    o.validate()?;
    ctx.update("decode", None)?;
    let r = reader(path)?;
    let src = Format::detect(
        r.format()
            .ok_or_else(|| Problem::new(Code::UnsupportedFormat, "image signature"))?,
    )?;
    let format = if o.format == Format::Keep {
        src
    } else {
        o.format
    };
    if animated(path, src)? {
        return Err(Problem::new(Code::Animation, "multiple frames"));
    }
    let mut dec = r.into_decoder()?;
    let (w, h) = dec.dimensions();
    dimensions(w, h)?;
    let orientation = dec.orientation()?;
    let mut warnings = vec![];
    let mut exif = dec.exif_metadata()?;
    if !o.keep_exif || tool == "stripImage" {
        if exif.is_some() {
            warnings.push("exifRemoved".into())
        }
        exif = None;
    }
    if let Some(e) = &mut exif {
        let _previous = Orientation::remove_from_exif_chunk(e);
    }
    let mut icc = dec.icc_profile()?;
    if format == Format::Bmp && icc.is_some() {
        if !o.allow_color_loss {
            return Err(Problem::new(Code::ColorProfile, "BMP ICC"));
        }
        icc = None;
        warnings.push("colorLoss".into())
    }
    let mut im = DynamicImage::from_decoder(dec)?;
    im.apply_orientation(orientation);
    if tool == "resize" {
        ctx.update("resize", None)?;
        im = resize(im, o)?;
    }
    let depth = im.color().bits_per_pixel() / im.color().channel_count() as u16;
    if depth > 8 && format != Format::Png {
        if !o.allow_color_loss {
            return Err(Problem::new(Code::ColorProfile, "16 bit to 8 bit"));
        }
        warnings.push("colorLoss".into());
    }
    if matches!(format, Format::Jpeg | Format::Bmp) && im.color().has_alpha() {
        im = flatten(im, o.background.as_deref())?;
    }
    if format != Format::Png {
        im = if im.color().has_alpha() {
            DynamicImage::ImageRgba8(im.into_rgba8())
        } else {
            DynamicImage::ImageRgb8(im.into_rgb8())
        };
    }
    let mut out = Render {
        im,
        format,
        icc,
        exif,
        warnings,
    };
    ctx.update("encode", None)?;
    let mut q = o.quality;
    let mut bytes = out.encode(q)?;
    if let Some(kb) = o.target_kb {
        if format != Format::Jpeg {
            return Err(Problem::invalid("target size requires JPEG"));
        }
        let limit = kb as usize * 1024;
        if bytes.len() > limit {
            let (mut lo, mut hi) = (1, q.saturating_sub(1));
            for _ in 0..7 {
                if lo > hi {
                    break;
                }
                ctx.check()?;
                let mid = lo + (hi - lo) / 2;
                let trial = out.encode(mid)?;
                let fits = trial.len() <= limit;
                if fits || bytes.len() > limit && trial.len() < bytes.len() {
                    bytes = trial;
                    q = mid
                }
                if fits { lo = mid + 1 } else { hi = mid - 1 }
            }
            if bytes.len() > limit {
                out.warnings.push("targetMiss".into())
            }
        }
    }
    let (width, height) = out.im.dimensions();
    drop(out.im);
    ctx.update("verify", None)?;
    let decoded = image::load_from_memory(&bytes)?;
    if decoded.dimensions() != (width, height)
        || Format::detect(image::guess_format(&bytes)?)? != format
    {
        return Err(Problem::new(Code::CorruptedFile, "image output mismatch"));
    }
    let file = dest.with_extension(format.ext());
    let mut f = BufWriter::new(File::create_new(&file)?);
    f.write_all(&bytes)?;
    f.flush()?;
    f.get_ref().sync_all()?;
    Ok((
        file,
        out.warnings,
        serde_json::json!({"width":width,"height":height,"format":format,"quality":if format==Format::Jpeg{Some(q)}else{None}}),
    ))
}
pub fn thumbnail(path: &Path) -> Result<String> {
    let r = reader(path)?;
    let mut d = r.into_decoder()?;
    let (w, h) = d.dimensions();
    dimensions(w, h)?;
    let o = d.orientation()?;
    let mut im = DynamicImage::from_decoder(d)?;
    im.apply_orientation(o);
    let mut data = std::io::Cursor::new(Vec::new());
    im.thumbnail(640, 480)
        .write_to(&mut data, ImageFormat::Png)?;
    Ok(format!(
        "data:image/png;base64,{}",
        BASE64_STANDARD.encode(data.into_inner())
    ))
}
