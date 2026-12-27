//! Bounded reverse dependency graph for the proposed snapshot, not all installed packs.
use super::{Manifest, Pack};
use crate::save::ActivePack;
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub fn required_by(
    active: &[ActivePack],
    installed: &[Pack],
    additions: &BTreeSet<String>,
    removals: &BTreeSet<String>,
) -> Result<BTreeMap<String, Vec<String>>> {
    ensure!(
        active.len() <= 256
            && installed.len() <= 1024
            && additions.len() <= 128
            && removals.len() <= 128,
        "Dependency graph exceeds its bounds"
    );
    let index: BTreeMap<&str, &Manifest> = installed
        .iter()
        .map(|pack| (pack.manifest.id.as_str(), &pack.manifest))
        .collect();
    ensure!(
        index.len() == installed.len(),
        "Duplicate installed mod IDs"
    );
    let roots: BTreeSet<&str> = active
        .iter()
        .filter(|pack| !removals.contains(&pack.id))
        .map(|pack| pack.id.as_str())
        .chain(additions.iter().map(String::as_str))
        .collect();
    let mut result: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for root in roots {
        let mut visited = BTreeSet::from([root]);
        let mut queue = VecDeque::from([root]);
        for _ in 0..=1024 {
            let Some(id) = queue.pop_front() else {
                break;
            };
            let Some(manifest) = index.get(id) else {
                anyhow::bail!(
                    "Dependency information unavailable for {id}; install that mod first"
                );
            };
            ensure!(
                manifest.dependencies.len() <= 128,
                "Too many dependencies for {id}"
            );
            for dependency in manifest.dependencies.keys() {
                if dependency != root {
                    let owners = result.entry(dependency.clone()).or_default();
                    if !owners.iter().any(|owner| owner == root) {
                        owners.push(root.to_owned());
                    }
                }
                if visited.insert(dependency.as_str()) {
                    queue.push_back(dependency);
                }
            }
        }
        ensure!(
            queue.is_empty(),
            "Dependency graph traversal exceeded its bound"
        );
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn installed(id: &str, deps: &[&str]) -> Pack {
        Pack {
            path: id.into(),
            aliases: vec![],
            blocked: None,
            manifest: Manifest {
                script: None,
                id: id.into(),
                version: "1.0.0".into(),
                content: vec!["hardware".into()],
                kind: vec!["content".into()],
                affects_gameplay: true,
                dependencies: deps
                    .iter()
                    .map(|id| (id.to_string(), "^1".into()))
                    .collect(),
            },
        }
    }
    fn active(id: &str) -> ActivePack {
        ActivePack {
            id: id.into(),
            version: "1.0.0".into(),
            affects_gameplay: true,
            hash: String::new(),
            workshop_id: 0,
            client_required: true,
            kinds: vec!["content".into()],
        }
    }
    #[test]
    fn active_scenario_protects_ai_and_servers_but_an_unselected_install_does_not() {
        let packs = [
            installed("servers", &[]),
            installed("ai", &[]),
            installed("scenario", &["ai", "servers"]),
        ];
        let empty = BTreeSet::new();
        let guards = required_by(
            &[active("servers"), active("ai"), active("scenario")],
            &packs,
            &empty,
            &empty,
        )
        .unwrap();
        assert_eq!(guards["servers"], vec!["scenario"]);
        assert_eq!(guards["ai"], vec!["scenario"]);
        assert!(
            required_by(&[active("servers"), active("ai")], &packs, &empty, &empty)
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn pending_additions_transitive_dependencies_cycles_and_undo_are_bounded() {
        let packs = [
            installed("servers", &[]),
            installed("bundle", &["servers"]),
            installed("scenario", &["bundle"]),
        ];
        let guards = required_by(
            &[active("servers")],
            &packs,
            &BTreeSet::from(["scenario".into()]),
            &BTreeSet::from(["servers".into()]),
        )
        .unwrap();
        assert!(guards["servers"].contains(&"scenario".to_owned()));
        let cycles = [installed("a", &["b"]), installed("b", &["a"])];
        assert!(
            required_by(
                &[active("a"), active("b")],
                &cycles,
                &BTreeSet::new(),
                &BTreeSet::new()
            )
            .is_ok()
        );
        assert!(
            required_by(
                &[active("missing")],
                &packs,
                &BTreeSet::new(),
                &BTreeSet::new()
            )
            .is_err()
        );
    }
}
