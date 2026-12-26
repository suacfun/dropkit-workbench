use dropkit_engine::workflow::{self, Portable};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/user-guide/workflows");
    std::fs::create_dir_all(&root)?;
    for plan in workflow::examples() {
        let p = root.join(format!("{}.json", plan.id));
        let d = Portable::new(plan)?;
        std::fs::write(p, serde_json::to_vec_pretty(&d)?)?;
    }
    std::fs::write(
        root.join("workflow.schema.json"),
        serde_json::to_vec_pretty(&workflow::json_schema())?,
    )?;
    Ok(())
}
