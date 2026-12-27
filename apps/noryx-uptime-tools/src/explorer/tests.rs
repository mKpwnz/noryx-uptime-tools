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
fn cable_managers_have_searchable_technical_previews() -> Result<()> {
    let root = std::env::current_dir()?
        .join("../../target")
        .canonicalize()?;
    let dir = tempfile::tempdir_in(root)?;
    let pack = dir.path().join("fixture");
    std::fs::create_dir_all(pack.join("hardware"))?;
    std::fs::write(
        pack.join("manifest.json"),
        br#"{"id":"test.cables","version":"1.0.0","content":["hardware"]}"#,
    )?;
    std::fs::write(pack.join("hardware/cable_managers.json"),br#"{"cable_managers":[{"id":"test-cable","name":"Panel","model":"BP_Blank_1U","capex_dollars":40}]}"#)?;
    let lazy = Catalog::sources(&[dir.path().to_owned()]);
    assert_eq!(lazy.packages.len(), 1);
    assert!(lazy.packages[0].models.is_empty());
    let c = Catalog::scan(&[dir.path().to_owned()]);
    let p = &c.packages[0];
    assert!(!p.vanilla);
    assert_eq!(p.models.len(), 1);
    assert_eq!(p.models[0].category, "Blanking panel");
    assert!(p.models[0].matches("panel bp_blank 40"));
    assert!(p.models[0].path.is_none());
    Ok(())
}
#[test]
#[ignore = "Read-only installed NORYX models, offscreen render"]
fn installed_render() -> Result<()> {
    let root = PathBuf::from(std::env::var("NORYX_TEST_MODS")?);
    let catalog = Catalog::scan(&[root]);
    for id in ["nx-aero-1", "nx-c80", "nx-pl-10"] {
        let path = catalog
            .packages
            .iter()
            .flat_map(|p| &p.models)
            .find(|m| m.id == id)
            .and_then(|m| m.path.as_ref())
            .with_context(|| format!("Missing {id}"))?;
        let mesh = studio::Mesh::load(path)?;
        let frame = mesh.render(Default::default(), false, (960, 540))?;
        let whites = frame
            .pixels()
            .filter(|p| p[0] > 245 && p[1] > 245 && p[2] > 245)
            .count();
        let visible = frame
            .pixels()
            .filter(|p| p[0].max(p[1]).max(p[2]) > 55)
            .count();
        eprintln!("{id}: {visible} bright pixels, {whites} clipped white");
        ensure!(
            visible > 2000 && whites * 10 < visible,
            "Unexpected exposure on {id}"
        );
    }
    Ok(())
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

#[test]
#[ignore = "Read-only installed Modular Collection, offscreen render"]
fn modular_previews() -> Result<()> {
    let root = PathBuf::from(std::env::var("NORYX_TEST_MODS")?);
    let catalog = Catalog::scan(&[root]);
    let mut loaded = 0;
    let mut rendered = 0;
    for model in catalog
        .packages
        .iter()
        .flat_map(|p| &p.models)
        .filter(|m| m.id.starts_with("nx-mc-"))
    {
        let path = model.path.as_ref().context("Missing modular GLB")?;
        let mesh = studio::Mesh::load(path).with_context(|| model.id.clone())?;
        loaded += 1;
        if model.id == "nx-mc-b11" || model.id == "nx-mc-400q" {
            let frame = mesh.render(Default::default(), false, (960, 540))?;
            let visible = frame
                .pixels()
                .filter(|p| p[0].max(p[1]).max(p[2]) > 55)
                .count();
            eprintln!("{}: {visible} bright pixels", model.id);
            ensure!(visible > 2000, "Empty preview");
            rendered += 1;
        }
    }
    eprintln!("{loaded} modular previews loaded");
    ensure!(loaded > 0 && rendered >= 2, "Missing modular fixtures");
    Ok(())
}
