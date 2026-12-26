use dropkit_engine::{
    Code,
    control::Control,
    execute::execute,
    files::{Algorithm, Options, Rule, preview},
    model::*,
    registry::{Action, Action::*, Step},
};
use std::{fs, path::PathBuf};
fn request(files: Vec<PathBuf>, action: Action) -> Request {
    Request {
        files,
        directory: None,
        priority: 0,
        suffix: String::new(),
        policy: Policy::Number,
        plan: Plan {
            version: 1,
            id: "single".into(),
            name: "test".into(),
            steps: vec![Step {
                enabled: true,
                action,
            }],
            failure: Failure::Continue,
        },
    }
}
#[test]
fn cycle_and_conflicts() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("甲乙.txt");
    let b = d.path().join("乙甲.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    let mut r = request(
        vec![a.clone(), b.clone()],
        Rename(Options {
            regex: true,
            find: "^(.)(.)$".into(),
            replace: "$2$1".into(),
            in_place: true,
            ..Default::default()
        }),
    );
    let m = preview(&r).unwrap();
    assert_eq!(m[0].target, b);
    let out = execute(&r, &mut Control::default()).unwrap();
    assert_eq!(fs::read(&a).unwrap(), b"B");
    assert_eq!(fs::read(&b).unwrap(), b"A");
    assert!(std::path::Path::new(out.data["journal"].as_str().unwrap()).exists());
    r.files.pop();
    assert_eq!(preview(&r).unwrap_err().code, Code::OutputConflict);
    let invalid = request(
        vec![a.clone()],
        Rename(Options {
            prefix: "../".into(),
            ..Default::default()
        }),
    );
    assert_eq!(preview(&invalid).unwrap_err().code, Code::InvalidInput);
    let mut perm = a.metadata().unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&a, perm).unwrap();
    assert_eq!(preview(&r).unwrap_err().code, Code::PermissionDenied);
}
#[test]
fn copy_and_classification() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("中文 data.TXT");
    fs::write(&a, "value").unwrap();
    let r = request(
        vec![a.clone()],
        Rename(Options {
            prefix: "copy-".into(),
            sequence: true,
            start: 1,
            digits: 3,
            ..Default::default()
        }),
    );
    let pre = preview(&r).unwrap();
    let out = execute(&r, &mut Control::default()).unwrap();
    assert_eq!(pre[0].target, out.output_files[0]);
    assert!(out.output_files[0].ends_with("copy-001-中文 data.TXT"));
    let r = request(
        vec![a.clone()],
        Classify(Options {
            rule: Rule::Extension,
            ..Default::default()
        }),
    );
    let out = execute(&r, &mut Control::default()).unwrap();
    assert!(out.output_files[0].ends_with("txt/中文 data.TXT"));
    assert_eq!(fs::read(a).unwrap(), b"value")
}
#[test]
fn full_content_not_samples() {
    let d = tempfile::tempdir().unwrap();
    let mut paths = vec![];
    for i in 0..3 {
        let p = d.path().join(format!("{i}.dat"));
        let mut bytes = vec![1; 16384];
        if i == 2 {
            bytes[8190] = 2
        };
        fs::write(&p, bytes).unwrap();
        paths.push(p)
    }
    let out = execute(
        &request(paths.clone(), Duplicates(Options::default())),
        &mut Control::default(),
    )
    .unwrap();
    assert_eq!(out.data["groups"][0]["files"].as_array().unwrap().len(), 2);
    assert_eq!(out.data["bytes"], 16384);
    assert!(paths.iter().all(|p| p.exists()))
}
#[test]
fn digest_known_values_and_empty_file() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("empty");
    fs::write(&a, b"").unwrap();
    for (algorithm, expected) in [
        (
            Algorithm::Sha256,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            Algorithm::Sha512,
            "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e",
        ),
        (Algorithm::Md5, "d41d8cd98f00b204e9800998ecf8427e"),
        (
            Algorithm::Blake3,
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
        ),
    ] {
        let out = execute(
            &request(
                vec![a.clone()],
                Checksum(Options {
                    algorithm,
                    expected: expected.into(),
                    export: true,
                    ..Default::default()
                }),
            ),
            &mut Control::default(),
        )
        .unwrap();
        assert_eq!(out.data["hashes"][0]["matched"], true);
        assert!(
            fs::read_to_string(&out.output_files[0])
                .unwrap()
                .starts_with(expected)
        );
    }
}
