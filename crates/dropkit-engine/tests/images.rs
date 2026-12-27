use dropkit_engine::{
    Code,
    control::Control,
    execute::{execute, image_preview},
    images::{Fit, Format, Options},
    inspect::identify,
    model::*,
    registry::{Action, Step},
    scheduler::Scheduler,
    storage::Store,
};
use image::{GenericImageView, ImageFormat, Rgba, RgbaImage};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

fn fixture(p: &Path, w: u32, h: u32) {
    RgbaImage::from_fn(w, h, |x, y| Rgba([x as u8, y as u8, 42, (x + y) as u8]))
        .save_with_format(p, ImageFormat::Png)
        .unwrap()
}
fn request(p: PathBuf, action: Action) -> Request {
    Request {
        directory: None,
        files: vec![p],
        policy: Policy::Number,
        priority: 0,
        suffix: String::new(),
        plan: Plan {
            version: 1,
            name: "".into(),
            id: "test".into(),
            failure: Failure::Continue,
            steps: vec![Step {
                enabled: true,
                action,
            }],
        },
    }
}
#[test]
fn content_based_and_non_destructive() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("春天 带空格.jpg");
    fixture(&p, 32, 18);
    let original = fs::read(&p).unwrap();
    let info = identify(&p).unwrap();
    assert_eq!(info.mime, "image/png");
    assert_eq!(info.properties["height"], 18);
    for format in [Format::Webp, Format::Jpeg, Format::Png, Format::Bmp] {
        let mut r = request(
            p.clone(),
            Action::Convert(Options {
                format,
                background: Some("#ffffff".into()),
                ..Default::default()
            }),
        );
        let a = execute(&r, &mut Control::default()).unwrap();
        let out = &a.output_files[0];
        assert_eq!(image::open(out).unwrap().dimensions(), (32, 18));
        assert_eq!(out.extension().unwrap(), format.ext());
        let b = execute(&r, &mut Control::default()).unwrap();
        assert_ne!(b.output_files[0], *out);
        r.policy = Policy::Skip;
        assert!(
            execute(&r, &mut Control::default())
                .unwrap()
                .output_files
                .is_empty()
        );
    }
    assert_eq!(original, fs::read(&p).unwrap())
}
#[test]
fn transparency_and_broken_input_are_safe() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("-image.png");
    fixture(&p, 48, 36);
    let r = request(
        p.clone(),
        Action::Convert(Options {
            format: Format::Jpeg,
            ..Default::default()
        }),
    );
    assert_eq!(
        execute(&r, &mut Control::default()).unwrap_err().code,
        Code::Transparency
    );
    assert_eq!(fs::read_dir(d.path().join("DropKit")).unwrap().count(), 0);
    fs::write(&p, b"\x89PNG\r\n\x1a\n").unwrap();
    assert!(execute(&r, &mut Control::default()).is_err());
    fs::write(&p, []).unwrap();
    assert_eq!(
        identify(&p).unwrap().problem.unwrap().code,
        Code::CorruptedFile
    );
}
#[test]
fn preview_agrees_and_compression_decodes() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("a.png");
    fixture(&p, 500, 300);
    let action = Action::Resize(Options {
        width: 150,
        height: 120,
        fit: Fit::Bounds,
        ..Default::default()
    });
    let preview = image_preview(&p, &action).unwrap();
    let out = execute(&request(p.clone(), action), &mut Control::default()).unwrap();
    assert_eq!(preview["size"], out.output_bytes);
    assert_eq!(preview["data"], out.data);
    assert_eq!(
        image::open(&out.output_files[0]).unwrap().dimensions(),
        (150, 90)
    );
    let o = Options {
        format: Format::Jpeg,
        quality: 95,
        background: Some("#336699".into()),
        target_kb: Some(6),
        ..Default::default()
    };
    let compressed = execute(&request(p, Action::Compress(o)), &mut Control::default()).unwrap();
    assert_eq!(
        image::open(&compressed.output_files[0])
            .unwrap()
            .dimensions(),
        (500, 300)
    );
    assert!(
        compressed.output_bytes <= 6144 || compressed.warnings.iter().any(|s| s == "targetMiss")
    )
}
#[tokio::test]
async fn queue_survives_failure_and_cancellation() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("测试.png");
    fixture(&p, 1300, 980);
    let q = Scheduler::new(Store::open(&d.path().join("queue.db")).unwrap(), 1, |_| {});
    let mut r = request(p.clone(), Action::Compress(Options::default()));
    r.files = vec![d.path().join("missing"), p.clone(), p.clone(), p];
    q.submit(r, None).unwrap();
    let last = q.active().last().unwrap().id.clone();
    assert_eq!(q.cancel(&last, false).unwrap(), 1);
    tokio::time::timeout(Duration::from_secs(40), async {
        while !q.active().is_empty() {
            tokio::time::sleep(Duration::from_millis(25)).await
        }
    })
    .await
    .unwrap();
    let tasks = q.with_store(|db| db.history(0, 100)).unwrap();
    assert_eq!(tasks.len(), 4);
    assert_eq!(
        tasks
            .iter()
            .filter(|t| t.status == Status::Completed)
            .count(),
        2
    );
    assert!(tasks.iter().any(|t| t.status == Status::Cancelled));
    assert!(tasks.iter().any(
        |t| t.status == Status::Failed && t.error.as_ref().unwrap().code == Code::FileNotFound
    ));
}
#[test]
fn webp_lossy_quality_and_lossless_round_trip() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("Noise 噪点.png");
    let mut state = 0x12345678u32;
    RgbaImage::from_fn(160, 120, |_, _| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        Rgba([(state >> 16) as u8, (state >> 8) as u8, state as u8, 255])
    })
    .save_with_format(&p, ImageFormat::Png)
    .unwrap();
    let run = |o: Options| {
        execute(
            &request(p.clone(), Action::Compress(o)),
            &mut Control::default(),
        )
    };
    let lossless = run(Options {
        format: Format::Webp,
        webp_lossless: true,
        ..Default::default()
    })
    .unwrap();
    let low = run(Options {
        format: Format::Webp,
        quality: 20,
        ..Default::default()
    })
    .unwrap();
    let high = run(Options {
        format: Format::Webp,
        quality: 90,
        ..Default::default()
    })
    .unwrap();
    assert!(low.output_bytes < high.output_bytes);
    assert!(low.output_bytes < lossless.output_bytes);
    assert_eq!(low.data["quality"].as_u64(), Some(20));
    assert_eq!(high.data["quality"].as_u64(), Some(90));
    assert!(lossless.data["quality"].is_null());
    for out in [&lossless, &low, &high] {
        assert_eq!(out.output_files[0].extension().unwrap(), "webp");
        assert_eq!(
            image::open(&out.output_files[0]).unwrap().dimensions(),
            (160, 120)
        );
        assert!(out.output_files[0].starts_with(d.path().join("DropKit")));
    }
    assert!(
        run(Options {
            format: Format::Webp,
            webp_lossless: true,
            target_kb: Some(20),
            ..Default::default()
        })
        .is_err()
    );
    let target = run(Options {
        format: Format::Webp,
        quality: 95,
        target_kb: Some(12),
        ..Default::default()
    })
    .unwrap();
    assert!(target.output_bytes <= 12 * 1024 || target.warnings.iter().any(|w| w == "targetMiss"));
}

#[test]
fn thumbnail_cache_is_keyed_invalidated_and_clearable() {
    use dropkit_engine::images::{clear_thumbnail_cache, thumbnail_cached};
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("缓存 测试.png");
    let cache = d.path().join("thumbs");
    fixture(&p, 64, 48);
    let a = thumbnail_cached(&p, &cache).unwrap();
    assert!(a.starts_with("data:image/png;base64,"));
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
    assert_eq!(thumbnail_cached(&p, &cache).unwrap(), a);
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
    std::thread::sleep(Duration::from_millis(20));
    RgbaImage::from_pixel(64, 48, Rgba([1, 200, 30, 255]))
        .save_with_format(&p, ImageFormat::Png)
        .unwrap();
    let b = thumbnail_cached(&p, &cache).unwrap();
    assert_ne!(a, b);
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 2);
    let victim = fs::read_dir(&cache)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(&victim, b"not a png").unwrap();
    assert_eq!(thumbnail_cached(&p, &cache).unwrap(), b);
    fs::write(cache.join("keep.txt"), b"keep").unwrap();
    assert_eq!(clear_thumbnail_cache(&cache).unwrap(), 2);
    assert!(cache.join("keep.txt").exists());
    assert_eq!(clear_thumbnail_cache(&cache).unwrap(), 0);
}

#[test]
fn rejects_invalid_options() {
    for o in [
        Options {
            width: 0,
            ..Default::default()
        },
        Options {
            quality: 0,
            ..Default::default()
        },
        Options {
            background: Some("#../abc".into()),
            ..Default::default()
        },
    ] {
        assert!(o.validate().is_err())
    }
}

#[test]
fn paste_png_and_dib_do_not_overwrite() {
    use dropkit_engine::images::save_pasted;
    let folder = tempfile::tempdir().unwrap();
    let img = image::RgbImage::from_pixel(37, 21, image::Rgb([10, 80, 50]));
    let bmp = folder.path().join("source.bmp");
    let png = folder.path().join("粘贴 图像.png");
    let copy = folder.path().join("another.png");
    img.save(&bmp).unwrap();
    let dib = std::fs::read(bmp).unwrap();
    save_pasted(&dib[14..], false, &png).unwrap();
    assert_eq!(image::open(&png).unwrap().into_rgb8(), img);
    let bytes = std::fs::read(&png).unwrap();
    let mut padded = bytes.clone();
    padded.extend_from_slice(b"clipboard padding");
    save_pasted(&padded, true, &copy).unwrap();
    assert_eq!(bytes, std::fs::read(&copy).unwrap());
    assert_eq!(
        save_pasted(&bytes, true, &copy).unwrap_err().code,
        dropkit_engine::Code::OutputConflict
    );
    let bad = folder.path().join("broken.png");
    assert!(save_pasted(&bytes[..30], true, &bad).is_err());
    assert!(!bad.exists());
    assert_eq!(folder.path().read_dir().unwrap().count(), 3);
}
