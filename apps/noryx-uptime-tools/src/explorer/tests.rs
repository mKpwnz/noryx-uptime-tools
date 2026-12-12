use super::*;
use serde_json::json;

#[test]
fn model_search_handles_ports_without_requiring_a_mesh() {
    let root = Path::new("synthetic");
    let row = json!({"id":"nx-1","name":"Server 1","arch":"Arm64","ports":[{"count":4,"speed_gbps":200,"media":"qsfp56"}]});
    let model = Model::parse(&row, "Server", root).unwrap();
    assert!(model.matches("arm64 200g qsfp56"));
    assert!(!model.matches("400g"));
    assert!(model.path.is_none());
    for bad in ["../bad", "E:/file", "x\\y", "", "bad:name"] {
        assert!(Model::parse(&json!({"id":bad}), "Switch", root).is_err());
    }
}
#[test]
fn bad_manifest_does_not_hide_unrelated_packages() -> Result<()> {
    let root = std::env::current_dir()?
        .join("../../target")
        .canonicalize()?
        .join(format!("synthetic-packs-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&root)?;
    for (folder, manifest) in [
        (
            "ok",
            json!({"id":"test","version":"1.0.0","dependencies":{"missing":"^1","old":"^2"}}),
        ),
        ("old", json!({"id":"old","version":"1.0.0"})),
        ("conflict", json!({"id":"old","version":"1.1.0"})),
        ("bad", Value::Null),
    ] {
        let path = root.join(folder);
        std::fs::create_dir(&path)?;
        std::fs::write(path.join("manifest.json"), serde_json::to_vec(&manifest)?)?;
    }
    let c = Catalog::scan(std::slice::from_ref(&root));
    for folder in ["ok", "old", "conflict", "bad"] {
        std::fs::remove_file(root.join(folder).join("manifest.json"))?;
        std::fs::remove_dir(root.join(folder))?;
    }
    std::fs::remove_dir(root)?;
    assert_eq!(c.packages.len(), 3);
    assert_eq!(c.warnings.len(), 1);
    assert!(c.packages[0].warnings[0].contains("Conflicting"));
    assert_eq!(c.packages[2].warnings.len(), 2);
    Ok(())
}
