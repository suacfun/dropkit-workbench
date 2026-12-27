use crate::{Code, Problem, Result, control::Control, model::Kind, paths, process};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, RwLock},
    time::Duration,
};
const VIDEO: &[&str] = &["libx264", "libx265", "libvpx-vp9"];
const AUDIO: &[(&str, &str)] = &[
    ("mp3", "libmp3lame"),
    ("wav", "pcm_s16le"),
    ("flac", "flac"),
    ("aac", "aac"),
    ("ogg", "libvorbis"),
];
const DEMUX: &str =
    "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,mp3,wav,flac,ogg,aac,avi,mpegts,mpeg,flv,gif";
const TIMEOUT: Duration = Duration::from_secs(24 * 3600);
type Args = Vec<OsString>;
fn add(a: &mut Args, x: &[&str]) {
    a.extend(x.iter().map(OsString::from))
}
fn args(x: &[&str]) -> Args {
    x.iter().map(OsString::from).collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Identity {
    pub directory: PathBuf,
    pub ffmpeg_hash: String,
    pub ffprobe_hash: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct VideoFormat {
    pub name: String,
    pub video: Vec<String>,
    pub audio: Vec<String>,
}
fn audio_encoders(container: &str) -> &'static [&'static str] {
    match container {
        "mp4" => &["aac", "libmp3lame"],
        "mov" => &["aac", "pcm_s16le"],
        "mkv" => &[
            "aac",
            "libopus",
            "flac",
            "libvorbis",
            "libmp3lame",
            "pcm_s16le",
        ],
        "webm" => &["libopus", "libvorbis"],
        _ => &[],
    }
}
fn muxer(fmt: &str) -> &str {
    match fmt {
        "mkv" | "mka" => "matroska",
        "aac" => "adts",
        "m4a" => "ipod",
        _ => fmt,
    }
}
fn video_formats(encoders: &BTreeSet<String>, muxers: &BTreeSet<String>) -> Vec<VideoFormat> {
    ["mp4", "mov", "mkv", "webm"]
        .into_iter()
        .filter(|fmt| muxers.contains(muxer(fmt)))
        .map(|fmt| VideoFormat {
            name: fmt.into(),
            video: VIDEO
                .iter()
                .copied()
                .filter(|enc| {
                    encoders.contains(*enc)
                        && (fmt == "mkv" || (fmt == "webm") == (*enc == "libvpx-vp9"))
                })
                .map(str::to_owned)
                .collect(),
            audio: audio_encoders(fmt)
                .iter()
                .copied()
                .filter(|enc| encoders.contains(*enc))
                .map(str::to_owned)
                .collect(),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub identity: Identity,
    pub ffmpeg: String,
    pub ffprobe: String,
    pub encoders: BTreeSet<String>,
    pub audio_formats: Vec<String>,
    pub video_formats: Vec<VideoFormat>,
    pub muxers: BTreeSet<String>,
    pub video_encoders: Vec<String>,
    pub gif: bool,
}
pub struct Engine {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
    pub caps: Capabilities,
    _guards: [File; 2],
}
static ENGINE: OnceLock<RwLock<Option<Arc<Engine>>>> = OnceLock::new();
pub fn engine() -> Result<Arc<Engine>> {
    ENGINE
        .get_or_init(Default::default)
        .read()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .ok_or_else(|| Problem::new(Code::EngineNotFound, "FFmpeg + FFprobe"))
}
pub fn set(engine: Option<Engine>) {
    *ENGINE
        .get_or_init(Default::default)
        .write()
        .unwrap_or_else(|p| p.into_inner()) = engine.map(Arc::new)
}
fn checked_engine(p: &Path) -> Result<(File, String)> {
    if !p.is_file() {
        return Err(Problem::new(
            Code::EngineNotFound,
            "expected ffmpeg and ffprobe in one directory",
        ));
    }
    let mut f = paths::file(p)?;
    if f.metadata()?.len() > 512 * 1024 * 1024 {
        return Err(Problem::limit("engine size"));
    }
    let mut hasher = Sha256::new();
    let mut buf = vec![0; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher
        .finalize()
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect();
    Ok((f, digest))
}
impl Engine {
    pub fn detect(dir: &Path, expected: Option<&Identity>) -> Result<Self> {
        let ffmpeg = dir.join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX));
        let ffprobe = dir.join(format!("ffprobe{}", std::env::consts::EXE_SUFFIX));
        let (a, ffmpeg_hash) = checked_engine(&ffmpeg)?;
        let (b, ffprobe_hash) = checked_engine(&ffprobe)?;
        if let Some(e) = expected
            && (e.ffmpeg_hash != ffmpeg_hash
                || e.ffprobe_hash != ffprobe_hash
                || e.directory != dir)
        {
            return Err(Problem::new(
                Code::Changed,
                "media engine changed, reauthorize",
            ));
        }
        let identity = Identity {
            directory: dir.into(),
            ffmpeg_hash,
            ffprobe_hash,
        };
        let query = |exe: &Path, params: &[&str]| {
            process::run(
                exe,
                &args(params),
                &Control::default(),
                Duration::from_secs(12),
                None,
            )
        };
        let version = |p: &Path, name: &str| -> Result<String> {
            let text = query(p, &["-version"])?;
            let v = text.lines().next().unwrap_or_default();
            if !v.starts_with(name) {
                return Err(Problem::new(
                    Code::EngineExecutionFailed,
                    "unexpected version output",
                ));
            }
            Ok(v.chars().take(180).collect())
        };
        let version_ffmpeg = version(&ffmpeg, "ffmpeg version")?;
        let version_ffprobe = version(&ffprobe, "ffprobe version")?;
        let listing = query(&ffmpeg, &["-hide_banner", "-encoders"])?;
        let encoders = listing
            .lines()
            .filter_map(|ln| {
                let mut fields = ln.split_whitespace();
                let flags = fields.next()?;
                let name = fields.next()?;
                (flags.len() == 6 && flags.starts_with(['V', 'A']) && name != "=")
                    .then(|| name.to_owned())
            })
            .collect::<BTreeSet<_>>();
        let filters = query(&ffmpeg, &["-hide_banner", "-filters"])?;
        let muxers = query(&ffmpeg, &["-hide_banner", "-muxers"])?
            .lines()
            .filter_map(|ln| {
                let mut fields = ln.split_whitespace();
                let flags = fields.next()?;
                let name = fields.next()?;
                (flags == "E" && name != "=").then(|| name.to_owned())
            })
            .collect::<BTreeSet<_>>();
        let video_formats = video_formats(&encoders, &muxers);
        let gif = encoders.contains("gif")
            && encoders.contains("png")
            && muxers.contains("gif")
            && muxers.contains("image2pipe")
            && ["palettegen", "paletteuse", "fps", "scale"]
                .iter()
                .all(|s| {
                    filters
                        .lines()
                        .any(|l| l.split_whitespace().nth(1) == Some(*s))
                });
        let audio_formats = AUDIO
            .iter()
            .filter(|(f, e)| encoders.contains(*e) && muxers.contains(muxer(f)))
            .map(|(x, _)| x.to_string())
            .collect();
        let video_encoders = VIDEO
            .iter()
            .filter(|x| encoders.contains(**x))
            .map(|x| x.to_string())
            .collect();
        Ok(Self {
            ffmpeg,
            ffprobe,
            _guards: [a, b],
            caps: Capabilities {
                identity,
                ffmpeg: version_ffmpeg,
                ffprobe: version_ffprobe,
                encoders,
                audio_formats,
                video_encoders,
                video_formats,
                muxers,
                gif,
            },
        })
    }
    pub fn probe(&self, p: &Path, ctx: &Control) -> Result<(Kind, Value)> {
        let _guard = paths::file(p)?;
        let mut a = args(&[
            "-v",
            "error",
            "-max_alloc",
            "268435456",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            DEMUX,
            "-show_streams",
            "-show_format",
            "-show_entries",
            "format=duration,bit_rate,format_name:stream=index,codec_type,codec_name,width,height,avg_frame_rate,color_transfer,color_primaries,pix_fmt,channels,sample_rate,duration:stream_disposition=attached_pic:stream_side_data=rotation:stream_tags=language,rotate",
            "-of",
            "json",
            "-i",
        ]);
        a.push(p.into());
        let text = process::run(&self.ffprobe, &a, ctx, Duration::from_secs(35), None).map_err(
            |mut e| {
                if e.code == Code::EngineExecutionFailed {
                    e.code = Code::CorruptedFile
                }
                e
            },
        )?;
        let v: Value = serde_json::from_str(&text)?;
        let streams = v["streams"]
            .as_array()
            .ok_or_else(|| Problem::new(Code::CorruptedFile, "no streams"))?;
        if streams.len() > 256 {
            return Err(Problem::limit("256 streams"));
        }
        let video = streams
            .iter()
            .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
        let sound=streams.iter().filter(|s|s["codec_type"]=="audio").map(|s|json!({"codec":s["codec_name"],"language":s["tags"]["language"],"channels":s["channels"],"sampleRate":s["sample_rate"]})).collect::<Vec<_>>();
        let subs = streams
            .iter()
            .filter(|s| s["codec_type"] == "subtitle")
            .count();
        let kind = if video.is_some() {
            Kind::Video
        } else if !sound.is_empty() {
            Kind::Audio
        } else {
            return Err(Problem::new(
                Code::UnsupportedFormat,
                "no audio/video tracks",
            ));
        };
        let video = video.unwrap_or(&Value::Null);
        let duration = v["format"]["duration"]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|x| x.is_finite() && *x > 0.);
        let w = video["width"].as_u64().unwrap_or(0);
        let h = video["height"].as_u64().unwrap_or(0);
        if w.saturating_mul(h) > 40_000_000 || w > 16384 || h > 16384 {
            return Err(Problem::limit("media dimensions"));
        }
        let rotation = video["side_data_list"]
            .as_array()
            .and_then(|l| l.iter().find_map(|s| s["rotation"].as_i64()))
            .or_else(|| {
                video["tags"]["rotate"]
                    .as_str()
                    .and_then(|s| s.parse().ok())
            })
            .unwrap_or_default();
        Ok((
            kind,
            json!({"container":v["format"]["format_name"],"duration":duration,"bitrate":v["format"]["bit_rate"],"width":w,"height":h,"fps":video["avg_frame_rate"],"videoCodec":video["codec_name"],"tracks":sound,"subtitles":subs,"colorTransfer":video["color_transfer"],"pixelFormat":video["pix_fmt"],"rotation":rotation,"hdr":matches!(video["color_transfer"].as_str(),Some("smpte2084"|"arib-std-b67"))}),
        ))
    }
    fn require(&self, name: &str) -> Result<()> {
        if !self.caps.encoders.contains(name) {
            return Err(Problem::new(Code::Unavailable, name));
        }
        Ok(())
    }
}
#[derive(schemars::JsonSchema, Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
#[schemars(rename = "MediaOptions")]
pub struct Options {
    pub format: String,
    pub codec: String,
    pub audio_codec: String,
    pub quality: String,
    pub crf: u8,
    pub preset: String,
    pub width: u32,
    pub fps: u16,
    pub video_kbps: u32,
    pub audio_kbps: u32,
    pub track: u16,
    pub start: f64,
    pub end: f64,
    pub fast: bool,
    pub colors: u16,
    pub dither: String,
    pub loops: i16,
    pub volume: f64,
    pub subtitles: bool,
    pub allow_hdr_loss: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            format: "mp4".into(),
            codec: "auto".into(),
            audio_codec: "auto".into(),
            quality: "balanced".into(),
            crf: 23,
            preset: "medium".into(),
            width: 0,
            fps: 0,
            video_kbps: 0,
            audio_kbps: 160,
            track: 0,
            start: 0.,
            end: 0.,
            fast: false,
            colors: 256,
            dither: "sierra2_4a".into(),
            loops: 0,
            volume: 1.,
            subtitles: false,
            allow_hdr_loss: false,
        }
    }
}
impl Options {
    pub fn validate(&self) -> Result<()> {
        if ![
            "mp4", "mov", "mkv", "webm", "gif", "mp3", "wav", "flac", "ogg", "aac", "copy",
        ]
        .contains(&self.format.as_str())
            || (self.codec != "auto" && !VIDEO.contains(&self.codec.as_str()))
            || (self.audio_codec != "auto"
                && !audio_encoders(&self.format).contains(&self.audio_codec.as_str()))
            || !["high", "balanced", "small", "custom"].contains(&self.quality.as_str())
            || !["fast", "medium", "slow", "veryfast"].contains(&self.preset.as_str())
            || !["sierra2_4a", "bayer", "none", "floyd_steinberg"].contains(&self.dither.as_str())
            || self.crf > 51
            || self.width > 8192
            || (self.width > 0 && self.width < 16)
            || self.fps > 240
            || self.video_kbps > 200000
            || !(32..=512).contains(&self.audio_kbps)
            || self.track > 255
            || !(0.0..=864000.).contains(&self.start)
            || !(0.0..=864000.).contains(&self.end)
            || (self.end > 0. && self.end <= self.start)
            || !(4..=256).contains(&self.colors)
            || self.loops < -1
            || !(0.0..=8.).contains(&self.volume)
        {
            return Err(Problem::invalid("media options"));
        }
        Ok(())
    }
    pub fn validate_for(&self, tool: &str) -> Result<()> {
        self.validate()?;
        let ok = match tool {
            "videoConvert" | "videoCompress" | "videoTrim" => {
                !audio_encoders(&self.format).is_empty()
                    && (self.codec == "auto"
                        || self.format == "mkv"
                        || (self.format == "webm") == (self.codec == "libvpx-vp9"))
            }
            "gif" => {
                self.format == "gif"
                    && (16..=1920).contains(&self.width)
                    && (1..=60).contains(&self.fps)
            }
            "volume" | "audioJoin" | "audioConvert" | "stripAudio" | "audioTrim" | "extract" => {
                AUDIO.iter().any(|(f, _)| *f == self.format)
                    || (matches!(tool, "extract" | "stripAudio") && self.format == "copy")
            }
            _ => false,
        };
        if !ok || (tool == "audioJoin" && self.track != 0) || (self.fast && tool != "videoTrim") {
            return Err(Problem::new(
                Code::Incompatible,
                "container, encoder or mode",
            ));
        }
        Ok(())
    }
    pub fn audio() -> Self {
        Self {
            format: "mp3".into(),
            ..Self::default()
        }
    }
    pub fn gif() -> Self {
        Self {
            format: "gif".into(),
            width: 480,
            fps: 12,
            end: 3.,
            ..Self::default()
        }
    }
}
fn input(a: &mut Args, p: &Path) {
    add(
        a,
        &[
            "-threads",
            "2",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            DEMUX,
            "-i",
        ],
    );
    a.push(p.into());
}
fn base() -> Args {
    args(&[
        "-v",
        "error",
        "-nostdin",
        "-n",
        "-xerror",
        "-max_alloc",
        "268435456",
        "-filter_threads",
        "2",
        "-filter_complex_threads",
        "2",
        "-progress",
        "pipe:1",
        "-nostats",
    ])
}
impl Engine {
    pub fn process(
        &self,
        inputs: &[PathBuf],
        dest: &Path,
        tool: &str,
        o: &Options,
        ctx: &Control,
    ) -> Result<(PathBuf, Vec<String>, Value)> {
        o.validate_for(tool)?;
        let mut warnings = vec![];
        ctx.update("probe", None)?;
        let path = &inputs[0];
        let (kind, meta) = self.probe(path, ctx)?;
        let mut a = base();
        let trim = matches!(tool, "videoTrim" | "audioTrim" | "gif");
        let fast = tool == "videoTrim" && o.fast;
        let start = if trim { o.start } else { 0. };
        let duration = meta["duration"].as_f64().unwrap_or(0.);
        let end = if trim && o.end > 0. {
            if duration > 0. {
                o.end.min(duration)
            } else {
                o.end
            }
        } else {
            duration
        };
        if duration > 0. && start >= duration {
            return Err(Problem::invalid("start outside media"));
        }
        let mut length = (end - start).max(0.);
        let sound = meta["tracks"].as_array().map_or(0, Vec::len);
        let track = format!("0:a:{}", o.track);
        let audio = matches!(
            tool,
            "audioConvert" | "audioTrim" | "extract" | "audioJoin" | "volume" | "stripAudio"
        );
        let mut ext = o.format.clone();
        if (fast || tool == "gif") && start > 0. {
            add(&mut a, &["-ss", &start.to_string()])
        }
        if tool == "gif" && length > 0. {
            // Restrict the input before palettegen buffers frames for the whole clip.
            add(&mut a, &["-t", &length.to_string()]);
        }
        input(&mut a, path);
        if tool == "audioJoin" {
            if inputs.len() < 2 || inputs.len() > 64 {
                return Err(Problem::invalid("join 2–64 files"));
            }
            for p in &inputs[1..] {
                let (k, m) = self.probe(p, ctx)?;
                if k != Kind::Audio {
                    return Err(Problem::new(Code::Incompatible, "audio inputs"));
                }
                length += m["duration"].as_f64().unwrap_or(0.);
                input(&mut a, p)
            }
        }
        if !fast && tool != "gif" && start > 0. {
            add(&mut a, &["-ss", &start.to_string()])
        }
        if trim && o.end > 0. {
            add(&mut a, &["-t", &length.to_string()]);
        }
        add(&mut a, &["-map_metadata", "-1", "-map_chapters", "-1"]);
        if audio {
            if sound <= o.track as usize {
                return Err(Problem::invalid("audio track"));
            }
            if tool == "audioJoin" {
                let mut filter = String::new();
                for i in 0..inputs.len() {
                    filter.push_str(&format!("[{i}:a:0]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo[s{i}];"))
                }
                for i in 0..inputs.len() {
                    filter.push_str(&format!("[s{i}]"))
                }
                filter.push_str(&format!("concat=n={}:v=0:a=1[out]", inputs.len()));
                add(&mut a, &["-filter_complex", &filter, "-map", "[out]"]);
            } else {
                add(&mut a, &["-map", &track])
            }
            add(&mut a, &["-vn", "-sn", "-dn"]);
            if o.format == "copy" && matches!(tool, "extract" | "stripAudio") {
                ext = match meta["tracks"][o.track as usize]["codec"].as_str() {
                    Some("aac") => "m4a",
                    Some("mp3") => "mp3",
                    Some("flac") => "flac",
                    Some("opus" | "vorbis") => "ogg",
                    _ => "mka",
                }
                .into();
                add(&mut a, &["-c:a", "copy"]);
            } else {
                let enc = AUDIO
                    .iter()
                    .find(|(f, _)| *f == o.format)
                    .ok_or_else(|| Problem::invalid("audio format"))?
                    .1;
                self.require(enc)?;
                add(&mut a, &["-c:a", enc]);
                if !matches!(enc, "flac" | "pcm_s16le") {
                    add(&mut a, &["-b:a", &format!("{}k", o.audio_kbps)])
                }
                if tool == "volume" {
                    add(&mut a, &["-af", &format!("volume={}", o.volume)])
                }
            }
        } else if kind != Kind::Video {
            return Err(Problem::new(Code::Incompatible, "video required"));
        } else if tool == "gif" {
            if !self.caps.gif
                || o.width < 16
                || o.width > 1920
                || o.fps == 0
                || o.fps > 60
                || length <= 0.
                || length > 90.
            {
                return Err(Problem::invalid("GIF: 90 s, 1920 px, 60 fps"));
            }
            if meta["hdr"] == true && !o.allow_hdr_loss {
                return Err(Problem::new(Code::ColorProfile, "HDR to 8 bit GIF"));
            }
            // Two bounded passes keep palette generation from buffering the full
            // clip. The palette is owned by the same per-task staging directory.
            let common = format!("fps={},scale={}:-1:flags=lanczos", o.fps, o.width);
            let palette = dest.with_extension("palette.png");
            let filter = format!("{common},palettegen=max_colors={}", o.colors);
            add(
                &mut a,
                &[
                    "-map",
                    "0:V:0",
                    "-an",
                    "-sn",
                    "-vf",
                    &filter,
                    "-frames:v",
                    "1",
                    "-threads",
                    "2",
                    "-c:v",
                    "png",
                    "-f",
                    "image2pipe",
                ],
            );
            a.push(palette.as_os_str().into());
            ctx.update("palette", None)?;
            process::run(&self.ffmpeg, &a, ctx, TIMEOUT, Some(("palette", length)))?;
            let _palette = paths::file(&palette)?;
            a = base();
            if start > 0. {
                add(&mut a, &["-ss", &start.to_string()]);
            }
            add(&mut a, &["-t", &length.to_string()]);
            input(&mut a, path);
            add(
                &mut a,
                &[
                    "-protocol_whitelist",
                    "file",
                    "-f",
                    "image2pipe",
                    "-c:v",
                    "png",
                    "-i",
                ],
            );
            a.push(palette.as_os_str().into());
            let graph = format!(
                "[0:V:0]{common}[x];[x][1:v:0]paletteuse=dither={}[out]",
                o.dither
            );
            add(
                &mut a,
                &[
                    "-filter_complex",
                    &graph,
                    "-map",
                    "[out]",
                    "-map_metadata",
                    "-1",
                    "-an",
                    "-sn",
                    "-loop",
                    &o.loops.to_string(),
                ],
            );
            ext = "gif".into();
        } else {
            let webm = o.format == "webm";
            if !matches!(o.format.as_str(), "mp4" | "mov" | "webm" | "mkv") {
                return Err(Problem::invalid("video container"));
            }
            add(&mut a, &["-map", "0:V:0"]);
            if sound > 0 {
                if o.track as usize >= sound {
                    return Err(Problem::invalid("audio track"));
                }
                add(&mut a, &["-map", &track]);
                if sound > 1 {
                    warnings.push("oneTrack".into())
                }
            }
            if o.subtitles {
                add(&mut a, &["-map", "0:s?", "-c:s", "copy"])
            } else if meta["subtitles"].as_u64().unwrap_or_default() > 0 {
                warnings.push("subsRemoved".into())
            }
            if fast {
                add(&mut a, &["-c", "copy", "-avoid_negative_ts", "make_zero"]);
                warnings.push("keyframes".into())
            } else {
                if meta["hdr"] == true && !o.allow_hdr_loss {
                    return Err(Problem::new(Code::ColorProfile, "HDR to 8 bit"));
                }
                let enc = if o.codec == "auto" {
                    self.caps
                        .video_encoders
                        .iter()
                        .find(|enc| o.format == "mkv" || webm == (*enc == "libvpx-vp9"))
                        .ok_or_else(|| {
                            Problem::new(Code::UnsupportedFormat, "no compatible video encoder")
                        })?
                        .as_str()
                } else {
                    &o.codec
                };
                if webm && enc != "libvpx-vp9" || !webm && o.format != "mkv" && enc == "libvpx-vp9"
                {
                    return Err(Problem::new(Code::Incompatible, "codec / container"));
                }
                self.require(enc)?;
                let vp = enc == "libvpx-vp9";
                let crf = match o.quality.as_str() {
                    "high" => {
                        if vp {
                            24
                        } else {
                            18
                        }
                    }
                    "balanced" => {
                        if vp {
                            31
                        } else {
                            23
                        }
                    }
                    "small" => {
                        if vp {
                            40
                        } else {
                            30
                        }
                    }
                    _ => o.crf,
                };
                let scale = if o.width > 0 {
                    format!("scale={}:-2", o.width / 2 * 2)
                } else {
                    "pad=ceil(iw/2)*2:ceil(ih/2)*2".into()
                };
                add(&mut a, &["-vf", &scale, "-pix_fmt", "yuv420p", "-c:v", enc]);
                if o.quality == "custom" && o.video_kbps > 0 {
                    add(&mut a, &["-b:v", &format!("{}k", o.video_kbps)])
                } else {
                    add(&mut a, &["-crf", &crf.to_string()]);
                    if vp {
                        add(&mut a, &["-b:v", "0"])
                    }
                }
                if !vp {
                    add(&mut a, &["-preset", &o.preset])
                }
                if o.fps > 0 {
                    add(&mut a, &["-r", &o.fps.to_string()])
                }
                if sound > 0 {
                    let codec = if o.audio_codec == "auto" {
                        audio_encoders(&o.format)
                            .iter()
                            .copied()
                            .find(|enc| self.caps.encoders.contains(*enc))
                            .ok_or_else(|| {
                                Problem::new(Code::Unavailable, "no compatible audio encoder")
                            })?
                    } else {
                        &o.audio_codec
                    };
                    self.require(codec)?;
                    add(&mut a, &["-c:a", codec]);
                    if !matches!(codec, "flac" | "pcm_s16le") {
                        add(&mut a, &["-b:a", &format!("{}k", o.audio_kbps)]);
                    }
                }
                if o.format == "mp4" {
                    add(&mut a, &["-movflags", "+faststart"])
                }
            }
        }
        if !self.caps.muxers.contains(muxer(&ext)) {
            return Err(Problem::new(
                Code::Unavailable,
                "container writer unavailable",
            ));
        }
        let out = dest.with_extension(&ext);
        add(&mut a, &["-threads", "3"]);
        a.push(out.clone().into_os_string());
        ctx.update("encode", None)?;
        process::run(&self.ffmpeg, &a, ctx, TIMEOUT, Some(("encode", length)))?;
        ctx.update("verify", None)?;
        let (output_kind, details) = self.probe(&out, ctx)?;
        if output_kind != if audio { Kind::Audio } else { Kind::Video }
            || out.metadata()?.len() == 0
            || details["duration"].as_f64() == Some(0.)
        {
            return Err(Problem::new(Code::CorruptedFile, "unexpected media output"));
        }
        let mut check = base();
        input(&mut check, &out);
        add(
            &mut check,
            &["-map", "0:V?", "-map", "0:a?", "-f", "null", "-"],
        );
        process::run(
            &self.ffmpeg,
            &check,
            ctx,
            TIMEOUT,
            Some(("verify", details["duration"].as_f64().unwrap_or(0.))),
        )?;
        Ok((out, warnings, details))
    }
}
