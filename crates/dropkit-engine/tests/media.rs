use dropkit_engine::{
    Code,
    control::Control,
    execute::execute,
    media::{self, Engine, Options},
    model::*,
    registry::{Action::*, Step},
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
fn engine_path() -> PathBuf {
    PathBuf::from(
        std::env::var_os("DROPKIT_TEST_MEDIA")
            .expect("set DROPKIT_TEST_MEDIA to an approved FFmpeg bin directory"),
    )
}
fn fixture(p: &Path, seconds: &str) {
    let result =
        Command::new(engine_path().join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX)))
            .args([
                "-nostdin",
                "-n",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x180:rate=24",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=44100",
                "-t",
                seconds,
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-c:a",
                "aac",
            ])
            .arg(p)
            .status()
            .unwrap();
    assert!(result.success())
}
#[test]
fn missing_engine_and_invalid_parameters() {
    assert!(
        Options {
            format: "wav".into(),
            ..Default::default()
        }
        .validate_for("videoTrim")
        .is_err()
    );
    assert!(
        Options {
            audio_codec: "anything".into(),
            ..Default::default()
        }
        .validate_for("videoConvert")
        .is_err()
    );
    assert!(
        Options {
            format: "webm".into(),
            audio_codec: "aac".into(),
            ..Default::default()
        }
        .validate_for("videoConvert")
        .is_err()
    );
    let d = tempfile::tempdir().unwrap();
    assert_eq!(
        Engine::detect(d.path(), None).err().unwrap().code,
        Code::EngineNotFound
    );
    assert!(
        Options {
            codec: "-i file".into(),
            ..Default::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        Options {
            format: "../mp4".into(),
            ..Default::default()
        }
        .validate()
        .is_err()
    );
}
#[test]
#[ignore = "requires explicitly selected FFmpeg and FFprobe"]
fn transcode_probe_and_decode() {
    let engine = Engine::detect(&engine_path(), None).unwrap();
    assert!(engine.caps.gif);
    assert!(engine.caps.video_encoders.contains(&"libx264".into()));
    media::set(Some(engine));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("-视频 空格 & test.mp4");
    fixture(&path, "2");
    let info = dropkit_engine::inspect::identify(&path).unwrap();
    assert_eq!(info.kind, Kind::Video);
    assert_eq!(info.properties["width"], 320);
    assert_eq!(info.properties["tracks"][0]["codec"], "aac");
    let run = |files: Vec<PathBuf>, action, ctrl: &mut Control| {
        let r = Request {
            files,
            directory: None,
            policy: Policy::Number,
            priority: 0,
            suffix: String::new(),
            plan: Plan {
                version: 1,
                id: "media".into(),
                name: "test".into(),
                failure: Failure::Continue,
                steps: vec![Step {
                    action,
                    enabled: true,
                }],
            },
        };
        execute(&r, ctrl)
    };
    let ctrl = || Control::default();
    for format in ["mp4", "mkv", "mov", "webm"] {
        let action = VideoConvert(Options {
            format: format.into(),
            width: 240,
            ..Default::default()
        });
        let out = run(vec![path.clone()], action, &mut ctrl()).unwrap();
        assert_eq!(out.data["width"], 240);
        assert_eq!(out.output_files[0].extension().unwrap(), format)
    }
    let trim = Options {
        start: 0.25,
        end: 1.25,
        ..Default::default()
    };
    for action in [
        VideoCompress(Options {
            quality: "small".into(),
            ..Default::default()
        }),
        VideoTrim(trim.clone()),
        VideoTrim(Options {
            fast: true,
            ..trim.clone()
        }),
        Gif(Options {
            start: 0.25,
            end: 1.25,
            width: 160,
            ..Options::gif()
        }),
    ] {
        let accurate = matches!(&action,VideoTrim(o) if !o.fast) || matches!(&action, Gif(_));
        let out = run(vec![path.clone()], action, &mut ctrl()).unwrap();
        if accurate {
            assert!((out.data["duration"].as_f64().unwrap() - 1.).abs() < 0.15)
        }
        assert!(out.output_bytes > 20)
    }
    let opus = run(
        vec![path.clone()],
        VideoConvert(Options {
            format: "mkv".into(),
            audio_codec: "libopus".into(),
            ..Default::default()
        }),
        &mut ctrl(),
    )
    .unwrap();
    assert_eq!(opus.data["tracks"][0]["codec"], "opus");
    let extracted = run(
        vec![path.clone()],
        Extract(Options {
            format: "copy".into(),
            ..Options::audio()
        }),
        &mut ctrl(),
    )
    .unwrap();
    assert_eq!(extracted.data["tracks"][0]["codec"], "aac");
    let audio = extracted.output_files[0].clone();
    let clean = run(
        vec![audio.clone()],
        StripAudio(Options {
            format: "copy".into(),
            ..Options::audio()
        }),
        &mut ctrl(),
    )
    .unwrap();
    assert_eq!(clean.data["tracks"][0]["codec"], "aac");
    for f in ["mp3", "wav", "flac", "ogg", "aac"] {
        let o = Options {
            format: f.into(),
            ..Options::audio()
        };
        let out = run(vec![audio.clone()], AudioConvert(o), &mut ctrl()).unwrap();
        assert_eq!(out.output_files[0].extension().unwrap(), f)
    }
    for action in [
        Volume(Options {
            volume: 0.5,
            ..Options::audio()
        }),
        StripAudio(Options::audio()),
        AudioTrim(Options {
            start: 0.25,
            end: 1.25,
            ..Options::audio()
        }),
    ] {
        let out = run(vec![audio.clone()], action, &mut ctrl()).unwrap();
        assert!(out.output_bytes > 0);
    }
    let joined = run(
        vec![audio.clone(), audio],
        AudioJoin(Options::audio()),
        &mut ctrl(),
    )
    .unwrap();
    assert!(joined.data["duration"].as_f64().unwrap() > 3.8);
    let bad = dir.path().join("broken.mp4");
    fs::write(&bad, b"broken").unwrap();
    assert_eq!(
        run(vec![bad], VideoConvert(Options::default()), &mut ctrl())
            .unwrap_err()
            .code,
        Code::CorruptedFile
    );
    for plan in dropkit_engine::workflow::examples()
        .into_iter()
        .filter(|p| matches!(p.id.as_str(), "share" | "sound"))
    {
        let audio = plan.id == "sound";
        let request = Request {
            files: vec![path.clone()],
            directory: None,
            policy: Policy::Number,
            priority: 0,
            suffix: String::new(),
            plan,
        };
        let out = execute(&request, &mut ctrl()).unwrap();
        assert_eq!(
            out.output_files[0].extension().unwrap(),
            if audio { "mp3" } else { "mp4" }
        );
        assert!(out.output_bytes > 0);
    }
    let long = dir.path().join("cancel.mp4");
    fixture(&long, "14");
    let mut ctrl = ctrl();
    let token = ctrl.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(350));
        token.cancel()
    });
    let err = run(
        vec![long],
        VideoConvert(Options {
            width: 1920,
            preset: "slow".into(),
            ..Default::default()
        }),
        &mut ctrl,
    )
    .unwrap_err();
    assert_eq!(err.code, Code::Cancelled);
    assert!(t.join().unwrap());
    assert!(dir.path().join("DropKit").read_dir().unwrap().all(|e| {
        !e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".dropkit-")
    }));
}
