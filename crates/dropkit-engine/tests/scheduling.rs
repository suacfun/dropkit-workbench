use dropkit_engine::{
    Code,
    images::Options,
    model::*,
    registry::{Action, Step},
    scheduler::Scheduler,
    storage::Store,
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

fn plan(files: Vec<PathBuf>) -> Request {
    Request {
        files,
        directory: None,
        priority: 0,
        suffix: String::new(),
        policy: Policy::Number,
        plan: Plan {
            version: 1,
            id: "single".into(),
            name: "private plan name".into(),
            steps: vec![Step {
                enabled: true,
                action: Action::Compress(Options::default()),
            }],
            failure: Failure::Continue,
        },
    }
}
fn make(p: &Path, w: u32) {
    image::RgbImage::from_fn(w, w, |x, y| image::Rgb([x as u8, y as u8, (x * y) as u8]))
        .save(p)
        .unwrap()
}
async fn drain(q: &Scheduler) -> usize {
    let start = Instant::now();
    let mut peak = 0;
    loop {
        let active = q.active();
        if active.is_empty() {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "{:?}",
            q.storage_error()
        );
        peak = peak.max(
            active
                .iter()
                .filter(|t| t.status == Status::Running)
                .count(),
        );
        tokio::time::sleep(Duration::from_millis(4)).await;
    }
    peak
}
fn queue(p: &Path, n: usize) -> Scheduler {
    Scheduler::new(Store::open(&p.join("history.sqlite")).unwrap(), n, |_| {})
}

#[tokio::test]
async fn scheduling_pressure() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("private origin.png");
    make(&p, 600);
    let q = queue(dir.path(), 4);
    let now = Instant::now();
    q.submit(plan(vec![p.clone(); 8]), None).unwrap();
    let peak = drain(&q).await;
    let tasks = q.with_store(|db| db.history(0, 20)).unwrap();
    assert_eq!(tasks.len(), 8);
    assert!(tasks.iter().all(|x| x.status == Status::Completed));
    assert!((1..=2).contains(&peak));
    let outputs = tasks
        .iter()
        .map(|x| x.outcome.output_files.first().unwrap())
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(outputs.len(), 8);
    println!(
        "8 × 600x600 RGB PNG debug/test elapsed_ms={} peak_running={peak}",
        now.elapsed().as_millis()
    );
    assert_eq!(q.with_store(|db| db.usage()).unwrap()["compress"], 8);
    assert_eq!(
        q.with_store(|db| db.search("private", "Completed", "compress", 0))
            .unwrap()
            .len(),
        8
    );
    let log = q.with_store(|db| db.diagnostics()).unwrap().to_string();
    assert!(!log.contains("private") && !log.contains("png") && !log.contains("sqlite"));
    let bad = q
        .submit(plan(vec![dir.path().join("missing.png"); 4]), None)
        .unwrap();
    drain(&q).await;
    let failed = q.with_store(|db| db.search(&bad, "Failed", "", 0)).unwrap();
    assert_eq!(failed.len(), 4);
    let old = &failed[0];
    make(&old.request.files[0], 12);
    q.submit(old.request.clone(), Some(old.id.clone())).unwrap();
    drain(&q).await;
    assert_eq!(
        q.with_store(|db| db.get(&old.id)).unwrap().status,
        Status::Failed
    );
    let new = q.with_store(|db| db.history(0, 1)).unwrap().pop().unwrap();
    assert_eq!(new.retry_of, Some(old.id.clone()));
    assert_eq!(new.status, Status::Completed);
}
#[tokio::test]
async fn priority_cancellation_and_change() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let a = d.join("a.png");
    let b = d.join("b.png");
    make(&a, 128);
    make(&b, 200);
    let q = queue(d, 1);
    q.pause(true);
    q.submit(plan(vec![a.clone(), b.clone()]), None).unwrap();
    let first = q.active()[0].id.clone();
    let second = q.active()[1].id.clone();
    q.set_priority(&second, 5).unwrap();
    make(&a, 17);
    q.pause(false);
    drain(&q).await;
    let tasks = q.with_store(|db| db.history(0, 10)).unwrap();
    let t1 = tasks.iter().find(|t| t.id == first).unwrap();
    let t2 = tasks.iter().find(|t| t.id == second).unwrap();
    assert_eq!(t1.error.as_ref().unwrap().code, Code::Changed);
    assert!(t2.finished_at.unwrap() <= t1.started_at.unwrap());
    assert_eq!(t2.status, Status::Completed);
    q.pause(true);
    let batch = q.submit(plan(vec![a.clone(); 6]), None).unwrap();
    assert_eq!(q.cancel(&batch, true).unwrap(), 6);
    assert!(q.active().is_empty());
    assert_eq!(
        q.with_store(|db| db.search(&batch, "Cancelled", "", 0))
            .unwrap()
            .len(),
        6
    );
    make(&a, 1500);
    q.pause(false);
    let id = q.submit(plan(vec![a; 3]), None).unwrap();
    let start = Instant::now();
    while !q.active().iter().any(|t| t.stage == "encode") {
        assert!(start.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(5)).await
    }
    q.shutdown().unwrap();
    drain(&q).await;
    assert_eq!(
        q.with_store(|db| db.search(&id, "Cancelled", "", 0))
            .unwrap()
            .len(),
        3
    );
    assert_eq!(fs::read_dir(d.join("DropKit")).unwrap().count(), 1)
}
#[tokio::test]
async fn crash_recovery() {
    if let Some(token) =
        std::env::args().find_map(|x| x.strip_prefix("dk-interrupt-").map(str::to_owned))
    {
        let id = uuid::Uuid::parse_str(&token).unwrap();
        let dir = std::env::temp_dir().join(format!("dk-interrupt-{id}"));
        let q = queue(&dir, 1);
        q.submit(plan(vec![dir.join("source.png"); 3]), None)
            .unwrap();
        let now = Instant::now();
        while !q.active().iter().any(|t| t.stage == "encode") {
            assert!(now.elapsed() < Duration::from_secs(20));
            tokio::time::sleep(Duration::from_millis(2)).await
        }
        std::process::exit(0)
    }
    let id = uuid::Uuid::new_v4();
    let marker = format!("dk-interrupt-{id}");
    let temp = tempfile::Builder::new()
        .prefix(&marker)
        .rand_bytes(0)
        .tempdir()
        .unwrap();
    make(&temp.path().join("source.png"), 1400);
    let out = temp.path().join("DropKit");
    fs::create_dir(&out).unwrap();
    fs::write(out.join(".dropkit-unrelated"), b"keep").unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "crash_recovery", "--skip", &marker])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(fs::read_dir(&out).unwrap().count() >= 2);
    let db = Store::open(&temp.path().join("history.sqlite")).unwrap();
    let tasks = db.history(0, 10).unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(
        tasks
            .iter()
            .all(|t| t.status == Status::Interrupted && t.outcome.output_files.is_empty())
    );
    assert_eq!(fs::read_dir(&out).unwrap().count(), 1);
    assert_eq!(fs::read(out.join(".dropkit-unrelated")).unwrap(), b"keep");
}
#[test]
fn disk_failure_classification() {
    let err = dropkit_engine::Problem::from(std::io::Error::from_raw_os_error(112));
    assert_eq!(err.code, Code::DiskFull);
}

#[tokio::test]
async fn overwrite_protects_selected_sources_and_sibling_outputs() {
    let root = tempfile::tempdir().unwrap();
    let q = queue(root.path(), 2);
    let p = root.path().join("名字.png");
    let dir = root.path().join("DropKit");
    fs::create_dir(&dir).unwrap();
    make(&p, 40);
    let dst = dir.join("名字.png");
    make(&dst, 50);
    let keep = fs::read(&dst).unwrap();
    q.protect_inputs(std::slice::from_ref(&dst));
    let mut task = plan(vec![p.clone()]);
    task.policy = Policy::Overwrite;
    q.submit(task, None).unwrap();
    drain(&q).await;
    assert_eq!(
        q.with_store(|db| db.history(0, 1)).unwrap()[0]
            .error
            .as_ref()
            .unwrap()
            .code,
        Code::OutputConflict
    );
    assert_eq!(fs::read(dst).unwrap(), keep);
    let mut batch = plan(vec![p.clone(), p.clone()]);
    batch.policy = Policy::Overwrite;
    batch.suffix = "-another".into();
    q.submit(batch, None).unwrap();
    drain(&q).await;
    let rows = q.with_store(|db| db.history(0, 2)).unwrap();
    assert_eq!(
        rows.iter()
            .filter(|r| r.status == Status::Completed)
            .count(),
        1
    );
    assert_eq!(
        rows.iter().filter(|r| r.status == Status::Failed).count(),
        1
    );
    assert_eq!(
        image::open(dir.join("名字-another.png")).unwrap().width(),
        40
    );
    assert!(p.exists());
}

#[tokio::test]
async fn compact_updates_and_persistent_recovery() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("waiting.png");
    make(&source, 100);
    let q = queue(root.path(), 1);
    q.pause(true);
    let batch = q.submit(plan(vec![source; 400]), None).unwrap();
    let delta = q.delta(0);
    assert_eq!(delta.order.as_ref().unwrap().len(), 400);
    assert_eq!(delta.updates.len(), 400);
    let after = delta.cursor;
    q.set_priority(&delta.updates[0].id, 5).unwrap();
    let changed = q.delta(after);
    assert_eq!(changed.updates.len(), 1);
    assert!(changed.order.is_none());
    assert!(q.delta(changed.cursor).updates.is_empty());
    assert_eq!(q.cancel(&batch, true).unwrap(), 400);
    assert!(q.delta(changed.cursor).order.unwrap().is_empty());

    let source = root.path().join("new.png");
    make(&source, 20);
    q.submit(plan(vec![source]), None).unwrap();
    let db = rusqlite::Connection::open(root.path().join("history.sqlite")).unwrap();
    db.execute_batch("CREATE TRIGGER deny_reservation BEFORE UPDATE ON tasks BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
    q.pause(false);
    assert!(q.storage_error().is_some());
    assert_eq!(q.active()[0].status, Status::Pending);
    db.execute_batch("DROP TRIGGER deny_reservation; CREATE TRIGGER deny_completion BEFORE UPDATE ON tasks WHEN NEW.terminal=1 BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
    q.retry_storage().unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while q.storage_error().is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await
        }
    })
    .await
    .unwrap();
    assert_eq!(q.active()[0].status, Status::Completed);
    let before = fs::read(root.path().join("DropKit/new.png")).unwrap();
    assert!(q.retry_storage().is_err());
    db.execute_batch("DROP TRIGGER deny_completion").unwrap();
    q.retry_storage().unwrap();
    assert!(q.is_idle());
    assert_eq!(
        q.with_store(|db| db.history(0, 1)).unwrap()[0].status,
        Status::Completed
    );
    assert_eq!(root.path().join("DropKit").read_dir().unwrap().count(), 1);
    assert_eq!(
        fs::read(root.path().join("DropKit/new.png")).unwrap(),
        before
    );
}
