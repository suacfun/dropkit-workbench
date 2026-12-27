//! Portable workflows intentionally carry no drive paths, grants, executables or credentials.
use crate::{
    Code, Problem, Result, files, images, media,
    model::{Failure, Kind, Plan},
    pdf,
    registry::{Action, Step},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Mapping {
    PreviousOutput,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Destination {
    ChooseAtRun,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Cleanup {
    Always,
}
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Portable {
    pub plan: Plan,
    pub inputs: Vec<Kind>,
    pub mapping: Mapping,
    pub destination: Destination,
    pub cleanup: Cleanup,
}
pub fn validate_portable(plan: &Plan) -> Result<()> {
    plan.validate()?;
    if plan.id == "single"
        || plan.name.trim().is_empty()
        || plan.name.chars().any(char::is_control)
        || plan
            .id
            .chars()
            .any(|x| !x.is_ascii_alphanumeric() && x != '-' && x != '_')
    {
        return Err(Problem::invalid("workflow ID or name"));
    }
    for step in &plan.steps {
        if let Action::Rename(o) = &step.action
            && o.in_place
        {
            return Err(Problem::new(
                Code::Unauthorized,
                "in-place operation in workflow",
            ));
        }
    }
    Ok(())
}
impl Portable {
    pub fn new(plan: Plan) -> Result<Self> {
        validate_portable(&plan)?;
        Ok(Self {
            inputs: plan.first()?.spec().inputs,
            plan,
            mapping: Mapping::PreviousOutput,
            destination: Destination::ChooseAtRun,
            cleanup: Cleanup::Always,
        })
    }
    pub fn parse(bytes: &[u8]) -> Result<Plan> {
        if bytes.len() > 256 * 1024 {
            return Err(Problem::limit("workflow JSON"));
        }
        let data: Self = serde_json::from_slice(bytes)?;
        validate_portable(&data.plan)?;
        if data.inputs != data.plan.first()?.spec().inputs {
            return Err(Problem::new(
                Code::Incompatible,
                "input constraint mismatch",
            ));
        }
        Ok(data.plan)
    }
}
pub fn examples() -> Vec<Plan> {
    use Action::*;
    fn plan(id: &str, name: &str, actions: Vec<Action>) -> Plan {
        Plan {
            id: id.into(),
            name: name.into(),
            version: 1,
            failure: Failure::Continue,
            steps: actions
                .into_iter()
                .map(|action| Step {
                    enabled: true,
                    action,
                })
                .collect(),
        }
    }
    let rename = |suffix: &str| {
        Rename(files::Options {
            suffix: suffix.into(),
            ..Default::default()
        })
    };
    vec![
        plan(
            "web",
            "Web images",
            vec![
                Resize(images::Options {
                    width: 1600,
                    height: 1600,
                    ..Default::default()
                }),
                StripImage(Default::default()),
                Convert(images::Options {
                    format: images::Format::Webp,
                    webp_lossless: true,
                    ..Default::default()
                }),
                Compress(images::Options {
                    webp_lossless: true,
                    ..Default::default()
                }),
            ],
        ),
        plan(
            "share",
            "Video sharing",
            vec![
                VideoTrim(media::Options {
                    end: 30.,
                    fast: true,
                    ..Default::default()
                }),
                VideoConvert(media::Options {
                    quality: "high".into(),
                    ..Default::default()
                }),
                VideoCompress(Default::default()),
            ],
        ),
        plan(
            "sound",
            "Extract audio",
            vec![
                Extract(media::Options {
                    format: "copy".into(),
                    ..media::Options::audio()
                }),
                AudioConvert(media::Options::audio()),
                rename("-audio"),
            ],
        ),
        plan(
            "binder",
            "PDF binder",
            vec![PdfMerge(pdf::Options::default()), rename("-merged")],
        ),
    ]
}
pub fn json_schema() -> serde_json::Value {
    let mut schema = serde_json::json!(schemars::schema_for!(Portable));
    schema["definitions"]["Plan"]["properties"]["version"] =
        serde_json::json!({"type":"integer","const":1});
    let steps = &mut schema["definitions"]["Plan"]["properties"]["steps"];
    steps["minItems"] = 1.into();
    steps["maxItems"] = 24.into();
    schema
}
