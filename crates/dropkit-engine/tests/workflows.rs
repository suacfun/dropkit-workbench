use dropkit_engine::{
    Code,
    control::Control,
    execute::execute,
    images::Format,
    model::{Failure, Policy, Request},
    registry::Action,
    workflow::{self, Portable},
};
use std::{fs, sync::Arc};
fn request(file: &std::path::Path) -> Request {
    Request {
        files: vec![file.to_owned()],
        plan: workflow::examples().remove(0),
        directory: None,
        priority: 0,
        suffix: String::new(),
        policy: Policy::Number,
    }
}
#[test]
fn schemas_and_compatibility() {
    for p in workflow::examples() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../docs/user-guide/workflows/{}.json", p.id));
        let disk = fs::read(file).unwrap();
        let portable = Portable::new(p).unwrap();
        assert_eq!(serde_json::to_vec_pretty(&portable).unwrap(), disk);
        let mut plan = Portable::parse(&disk).unwrap();
        plan.version = 2;
        assert!(plan.validate().is_err());
        let mut value = serde_json::to_value(&portable).unwrap();
        value["plan"]["steps"][0]["action"]["options"]["executable"] = "not allowed".into();
        assert!(Portable::parse(&serde_json::to_vec(&value).unwrap()).is_err());
    }
    let mut flows = workflow::examples();
    let mut plan = flows.remove(0);
    plan.steps[1] = flows[0].steps[0].clone();
    assert_eq!(plan.validate().unwrap_err().code, Code::Incompatible);
    plan.steps[1].enabled = false;
    plan.validate().unwrap();
    let mut sound = flows.remove(1);
    if let Action::Rename(o) = &mut sound.steps[2].action {
        o.in_place = true
    }
    assert!(Portable::new(sound).is_err())
}
#[test]
fn image_flow_and_middle_failure() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("test.png");
    image::RgbaImage::new(200, 180).save(&p).unwrap();
    let mut r = request(&p);
    let out = execute(&r, &mut Control::default()).unwrap();
    assert!(out.output_files[0].ends_with("test.webp"));
    assert_eq!(image::open(&out.output_files[0]).unwrap().width(), 200);
    let outputs = d.path().join("DropKit");
    r.policy = Policy::Ask;
    assert_eq!(
        execute(&r, &mut Control::default()).unwrap_err().code,
        Code::OutputConflict
    );
    if let Action::Convert(o) = &mut r.plan.steps[2].action {
        o.format = Format::Jpeg;
        o.background = None
    }
    let mut ctx = Control::default();
    assert_eq!(execute(&r, &mut ctx).unwrap_err().code, Code::Transparency);
    assert_eq!(ctx.step, 2);
    assert_eq!(outputs.read_dir().unwrap().count(), 1);
}
#[test]
fn cancellation_after_first_step() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("图 片.png");
    image::RgbImage::new(120, 80).save(&p).unwrap();
    let token = Arc::new(std::sync::Mutex::new(None::<Control>));
    let copy = token.clone();
    let mut ctx = Control::new(move |step, _, _| {
        if step == 1 {
            copy.lock().unwrap().take().unwrap().cancel();
        }
    });
    *token.lock().unwrap() = Some(ctx.clone());
    assert_eq!(
        execute(&request(&p), &mut ctx).unwrap_err().code,
        Code::Cancelled
    );
    assert_eq!(tmp.path().join("DropKit").read_dir().unwrap().count(), 0)
}
#[tokio::test]
async fn stop_batch() {
    use dropkit_engine::{model::Status, scheduler::Scheduler, storage::Store};
    let d = tempfile::tempdir().unwrap();
    let mut r = request(&d.path().join("missing"));
    r.files.push(d.path().join("second.png"));
    image::RgbImage::new(10, 10).save(&r.files[1]).unwrap();
    r.plan.failure = Failure::StopBatch;
    let q = Scheduler::new(
        Store::open(&d.path().join("test.sqlite")).unwrap(),
        1,
        |_| {},
    );
    q.submit(r, None).unwrap();
    for _ in 0..200 {
        if q.active().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await
    }
    let tasks = q.with_store(|s| s.history(0, 10)).unwrap();
    assert_eq!(tasks.len(), 2);
    assert!(tasks.iter().any(|x| x.status == Status::Cancelled));
    assert!(tasks.iter().any(|x| x.status == Status::Failed));
}

#[test]
fn preview_and_named_workflow_share_the_final_image() {
    use dropkit_engine::execute::image_plan_preview;
    use dropkit_engine::{files, registry::Step};
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("长文件名 输入.png");
    image::RgbImage::new(220, 110).save(&p).unwrap();
    let mut req = request(&p);
    req.suffix = "-published".into();
    if let Action::Resize(o) = &mut req.plan.steps[0].action {
        o.width = 100;
    }
    req.plan.steps.push(Step {
        enabled: true,
        action: Action::Rename(files::Options {
            date: true,
            sequence: true,
            ..Default::default()
        }),
    });
    let preview = image_plan_preview(&p, req.plan.clone(), &Control::default()).unwrap();
    assert_eq!(preview["data"]["width"], 100);
    assert_eq!(preview["data"]["height"], 50);
    assert_eq!(preview["data"]["format"], "webp");
    assert!(!tmp.path().join("DropKit").exists());
    let out = execute(&req, &mut Control::default()).unwrap();
    assert_eq!(out.output_bytes, preview["size"]);
    assert!(
        out.output_files[0]
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("输入-published.webp")
    );
    let mut wrong = workflow::examples().remove(1);
    assert!(image_plan_preview(&p, wrong.clone(), &Control::default()).is_err());
    wrong.steps.clear();
    assert!(image_plan_preview(&p, wrong, &Control::default()).is_err());
}
