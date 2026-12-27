use crate::{
    Code, Problem, Result,
    control::Control,
    images, inspect,
    model::{Outcome, Request},
    paths::{self, Stamp},
    registry::Action,
};
use std::path::Path;

pub fn validate(req: &Request) -> Result<()> {
    req.plan.validate()?;
    if req.files.is_empty()
        || req.files.len() > 5000
        || !(-5..=5).contains(&req.priority)
        || req.suffix.len() > 128
    {
        return Err(Problem::invalid("selection, priority or suffix"));
    }
    paths::valid_leaf(&format!("a{}.txt", req.suffix))?;
    Ok(())
}

pub fn execute(req: &Request, ctx: &mut Control) -> Result<Outcome> {
    validate(req)?;
    ctx.update("prepare", None)?;
    let first = &req.files[0];
    let mut stamps = Vec::new();
    let spec = req.plan.first()?.spec();
    for (n, path) in req.files.iter().enumerate() {
        ctx.check()?;
        let current = Stamp::read(path)?;
        if let Some(baseline) = ctx.stamps.get(n)
            && &current != baseline.as_ref().map_err(Clone::clone)?
        {
            return Err(Problem::new(Code::Changed, "input changed while waiting"));
        }
        stamps.push(current);
        if spec.engine == "files" {
            continue;
        }
        let info = inspect::identify_with_control(path, ctx)?;
        if let Some(e) = info.problem {
            return Err(e);
        }
        if !spec.inputs.contains(&info.kind) {
            return Err(Problem::new(Code::Incompatible, info.mime));
        }
    }
    if !spec.group && req.files.len() != 1 {
        return Err(Problem::invalid("one file per task"));
    }
    if spec.engine == "files" {
        if req.plan.active().count() != 1 {
            return Err(Problem::new(
                Code::Incompatible,
                "file tools must run independently",
            ));
        }
        return crate::files::process(req, &stamps, ctx);
    }
    let root = paths::output_root(first, req.directory.as_deref())?;
    paths::check_space(4096, fs2::available_space(&root)?)?;
    let stage_id = ctx
        .id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let temp = tempfile::Builder::new()
        .prefix(&format!(".dropkit-{stage_id}"))
        .rand_bytes(0)
        .tempdir_in(&root)?;
    std::fs::write(temp.path().join("owner"), stage_id)?;
    let mut inputs = req.files.clone();
    let mut outcome = Outcome::default();
    let mut stem = first
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    stem.push_str(&req.suffix);
    for (i, action) in req.plan.active().enumerate() {
        ctx.step = i;
        ctx.update("prepare", None)?;
        let dest = temp.path().join(format!("step-{i}"));
        let source = &inputs[0];
        match action {
            Action::Rename(o) => {
                if o.in_place || !o.extension.is_empty() || inputs.len() != 1 {
                    return Err(Problem::new(Code::Unauthorized, "workflow naming only"));
                }
                ctx.update("rename", None)?;
                let ext = source
                    .extension()
                    .and_then(|x| x.to_str())
                    .ok_or_else(|| Problem::invalid("extension"))?;
                let name = o.changed_with_date(
                    first,
                    &first.with_file_name(format!("{stem}.{ext}")),
                    ctx.sequence,
                    o.pattern()?.as_ref(),
                )?;
                stem = Path::new(&name)
                    .file_stem()
                    .and_then(|x| x.to_str())
                    .ok_or_else(|| Problem::invalid("name"))?
                    .to_string();
            }
            Action::Classify(_) | Action::Duplicates(_) | Action::Checksum(_) => {
                return Err(Problem::invalid("file operation cannot run at this step"));
            }
            Action::PdfMerge(o)
            | Action::PdfSplit(o)
            | Action::PdfExtract(o)
            | Action::PdfReorder(o)
            | Action::PdfRotate(o) => {
                let (out, warnings, data) =
                    crate::pdf::process(&inputs, &dest, action.id(), o, ctx)?;
                inputs = out;
                outcome.warnings.extend(warnings);
                outcome.data = data
            }
            Action::VideoConvert(o)
            | Action::VideoCompress(o)
            | Action::VideoTrim(o)
            | Action::Gif(o)
            | Action::Extract(o)
            | Action::AudioConvert(o)
            | Action::AudioTrim(o)
            | Action::AudioJoin(o)
            | Action::Volume(o)
            | Action::StripAudio(o) => {
                let (out, warnings, data) =
                    crate::media::engine()?.process(&inputs, &dest, action.id(), o, ctx)?;
                inputs = vec![out];
                outcome.warnings.extend(warnings);
                outcome.data = data
            }
            Action::Convert(o)
            | Action::Resize(o)
            | Action::Compress(o)
            | Action::StripImage(o) => {
                let (output, warnings, data) = images::process(source, &dest, action.id(), o, ctx)?;
                inputs = vec![output];
                outcome.data = data;
                outcome.warnings.extend(warnings)
            }
        }
    }
    for (p, s) in req.files.iter().zip(&stamps) {
        s.check(p)?
    }
    ctx.update("publish", None)?;
    let mut planned = Vec::new();
    for (i, p) in inputs.iter().enumerate() {
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .ok_or_else(|| Problem::invalid("extension"))?;
        let name = if inputs.len() > 1 {
            format!("{stem}-{:03}.{ext}", i + 1)
        } else {
            format!("{stem}.{ext}")
        };
        paths::valid_leaf(&name)?;
        if !p.starts_with(temp.path()) || !p.is_file() || p.metadata()?.len() == 0 {
            return Err(Problem::new(Code::CorruptedFile, "empty output"));
        }
        planned.push((p, name, p.metadata()?.len()))
    }
    if planned.len() > 1
        && req.policy == crate::model::Policy::Ask
        && planned.iter().any(|(_, name, _)| root.join(name).exists())
    {
        return Err(Problem::new(Code::OutputConflict, "existing output"));
    }
    ctx.commit()?;
    for (temp_path, name, size) in planned {
        let published = ctx.publish(temp_path, &root, &name, req);
        if let Err(ref e) = published
            && !outcome.output_files.is_empty()
        {
            return Err(Problem::new(
                Code::PartialCommit,
                format!("{} published, {:?}", outcome.output_files.len(), e.code),
            ));
        }
        if let Some(dst) = published? {
            outcome.output_bytes += size;
            outcome.output_files.push(dst)
        } else {
            outcome.warnings.push("skipped".into())
        }
    }
    if temp.close().is_err() {
        outcome.warnings.push("cleanup".into())
    }
    Ok(outcome)
}
pub fn image_preview(path: &Path, action: &Action) -> Result<serde_json::Value> {
    let plan = crate::model::Plan {
        version: 1,
        id: "single".into(),
        name: String::new(),
        steps: vec![crate::registry::Step {
            enabled: true,
            action: action.clone(),
        }],
        failure: Default::default(),
    };
    image_plan_preview(path, plan, &Control::default())
}

/// Run all enabled steps with the production engine. Only an isolated temporary
/// destination is permitted, including when the last step adjusts the file name.
pub fn image_plan_preview(
    path: &Path,
    plan: crate::model::Plan,
    control: &Control,
) -> Result<serde_json::Value> {
    plan.validate()?;
    if !plan.first()?.spec().preview
        || plan.active().any(|action| {
            !action.spec().preview
                && !matches!(action, Action::Rename(o) if !o.in_place && o.extension.is_empty())
        })
    {
        return Err(Problem::invalid("image preview only"));
    }
    let temp = tempfile::tempdir()?;
    let req = Request {
        files: vec![path.to_owned()],
        plan,
        directory: Some(temp.path().into()),
        policy: Default::default(),
        suffix: String::new(),
        priority: 0,
    };
    let result = execute(&req, &mut control.clone())?;
    let out = result
        .output_files
        .first()
        .ok_or_else(|| Problem::invalid("preview output"))?;
    let image = images::thumbnail(out)?;
    temp.close()?;
    Ok(
        serde_json::json!({"thumbnail":image, "size":result.output_bytes, "data":result.data, "warnings":result.warnings}),
    )
}
