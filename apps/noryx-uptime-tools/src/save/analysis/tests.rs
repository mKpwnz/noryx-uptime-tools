use super::*;
use crate::save::{
    self,
    editing::{self, Edit},
};
use rmpv::Value;
pub(crate) fn fixture() -> Vec<u8> {
    let mut root = rmpv::decode::read_value(&mut std::io::Cursor::new(
        &crate::editor::tests::fixture(b"CSIMD")[5..],
    ))
    .unwrap();
    let Value::Map(rows) = &mut root else {
        panic!("fixture map");
    };
    let mut replace = |key: &str, value: Value| {
        if let Some((_, old)) = rows.iter_mut().find(|(k, _)| k.as_str() == Some(key)) {
            *old = value;
        } else {
            rows.push((key.into(), value));
        }
    };
    replace(
        "pool",
        map(vec![
            (
                "hosts",
                Value::Array(vec![map(vec![
                    ("id", 1.into()),
                    ("display_name", "Host 1".into()),
                    ("display_name_plain", "Host 1".into()),
                    ("rack_id", 2.into()),
                    ("powered", true.into()),
                    (
                        "sku",
                        map(vec![("name", "Synthetic SKU".into()), ("vcpu", 8.into())]),
                    ),
                    ("unknown", Value::Binary(vec![0, 255, 1])),
                ])]),
            ),
            ("total_mem_mb", 16384.into()),
        ]),
    );
    replace(
        "racks",
        Value::Array(vec![map(vec![("id", 2.into()), ("name", "Rack A".into())])]),
    );
    replace(
        "components",
        Value::Map(vec![(
            1.into(),
            map(vec![
                ("id", 1.into()),
                ("owner", map(vec![("Host", 1.into())])),
                ("kind", "Psu".into()),
                ("health_pct", 95.into()),
                ("wear_hours", 1.25.into()),
                ("status", "Healthy".into()),
                ("spec", "Generic".into()),
            ]),
        )]),
    );
    replace(
        "service_settings",
        map(vec![
            (
                "db",
                map(vec![
                    ("auto_failover_enabled", true.into()),
                    ("default_backup_retention_days", 7.into()),
                ]),
            ),
            ("lb", map(vec![("algorithm", "RoundRobin".into())])),
        ]),
    );
    replace("unlocked_services", Value::Array(vec![]));
    replace("service_control_plane_replica_overrides", map(vec![]));
    replace(
        "config",
        map(vec![
            (
                "service_investment",
                map(vec![(
                    "function",
                    map(vec![("enabled_by_default", false.into())]),
                )]),
            ),
            (
                "service_plane",
                map(vec![(
                    "function",
                    map(vec![
                        ("control_plane_replicas", 1.into()),
                        ("min_control_plane_replicas", 1.into()),
                    ]),
                )]),
            ),
        ]),
    );
    replace(
        "customers",
        Value::Map(vec![(
            1.into(),
            map(vec![
                ("customer", map(vec![("name", "Synthetic customer".into())])),
                ("health", 0.8.into()),
                ("price_multiplier", Value::F32(1.0)),
            ]),
        )]),
    );
    let mut bytes = b"CSIMD".to_vec();
    rmpv::encode::write_value(&mut bytes, &root).unwrap();
    bytes
}
#[test]
fn workloads_match_by_customer_and_service_without_inventing_placement() {
    let customer = |cid: i32| {
        map(vec![
            (
                "customer",
                map(vec![
                    ("name", format!("Customer {cid}").into()),
                    ("id", cid.into()),
                ]),
            ),
            (
                "services",
                Value::Array(vec![map(vec![(
                    "Vms",
                    map(vec![
                        ("target_count", 1.into()),
                        (
                            "spec",
                            map(vec![("vcpu", 4.into()), ("memory_mb", 8192.into())]),
                        ),
                    ]),
                )])]),
            ),
        ])
    };
    let analysis = inspect(vec![
        ("customers", Value::Array(vec![customer(8), customer(4)])),
        (
            "units",
            Value::Array(vec![map(vec![
                ("id", 51.into()),
                ("customer_id", 4.into()),
                ("host_id", 1.into()),
                ("kind", "Vm".into()),
            ])]),
        ),
    ]);
    let records = analysis
        .records
        .iter()
        .filter(|r| r.area == Area::Workloads)
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 2);
    let vm = records.iter().find(|r| r.id == "units:51").unwrap();
    assert!(vm.facts.contains(&("Server".into(), "Host 1".into())));
    assert!(vm.facts.contains(&("Customer".into(), "Customer 4".into())));
    assert_eq!(vm.numbers["RAM (MB)"], 8192.);
    assert_eq!(vm.numbers["vCPU"], 4.);
    assert!(!vm.numbers.contains_key("Storage (GB)"));
    let req = records.iter().find(|r| r.id == "request:8:0").unwrap();
    assert_eq!(req.links, ["customers:8"]);
    assert!(req.fields.is_empty() && vm.fields.is_empty());
}
#[test]
fn allocated_vms_are_visible_without_units_and_reconcile_per_server() {
    let allocation = |vm: i32, cpu: i32| {
        map(vec![
            ("vm_id", vm.into()),
            ("customer_id", 8.into()),
            ("host_id", 1.into()),
            (
                "spec",
                map(vec![("vcpu", cpu.into()), ("memory_mb", 512.into())]),
            ),
            (
                "block",
                map(vec![("gb", 50.into()), ("provisioned_iops", 300.into())]),
            ),
        ])
    };
    let customer = map(vec![
        (
            "customer",
            map(vec![("id", 8.into()), ("name", "Test".into())]),
        ),
        (
            "services",
            Value::Array(vec![map(vec![(
                "Vms",
                map(vec![("target_count", 2.into())]),
            )])]),
        ),
    ]);
    let analysis = inspect(vec![
        ("customers", Value::Map(vec![(8.into(), customer)])),
        (
            "vm_allocations",
            Value::Map(vec![
                (11.into(), allocation(11, 2)),
                (13.into(), allocation(13, 1)),
            ]),
        ),
    ]);
    let vms = analysis
        .records
        .iter()
        .filter(|r| r.area == Area::Workloads)
        .collect::<Vec<_>>();
    assert_eq!(vms.len(), 2);
    assert_eq!(analysis.counts["Workload"], 2);
    for r in &vms {
        assert!(r.links.contains(&"pool:1".to_owned()));
        assert!(r.links.contains(&"customers:8".to_owned()));
        assert_eq!(r.numbers["IOPS"], 300.);
    }
    for (field, total) in [("RAM (MB)", 1024.), ("vCPU", 3.), ("Storage (GB)", 100.)] {
        assert_eq!(vms.iter().map(|r| r.numbers[field]).sum::<f64>(), total);
    }
}
#[test]
#[ignore = "Read-only check of one explicitly authorized populated snapshot"]
fn reconcile_saved_workloads() {
    let path = std::path::PathBuf::from(std::env::var_os("NORYX_WORKLOAD_FIXTURE").unwrap());
    let saved = save::read(&path).unwrap();
    let analysis = Analysis::read(&saved);
    let hosts = saved.section("pool").unwrap();
    let hosts = get(&hosts, "hosts").unwrap().as_array().unwrap();
    let units = saved.section("units").unwrap();
    let workloads = analysis
        .records
        .iter()
        .filter(|r| r.area == Area::Workloads && !r.id.starts_with("request:"))
        .collect::<Vec<_>>();
    assert_eq!(workloads.len(), units.as_map().unwrap().len());
    assert!(!workloads.is_empty());
    assert!(workloads.iter().all(|r| {
        r.links
            .iter()
            .any(|id| id.starts_with("customers:") && analysis.records.iter().any(|c| &c.id == id))
            && r.links
                .iter()
                .any(|id| id.starts_with("pool:") && analysis.records.iter().any(|h| &h.id == id))
    }));
    for h in hosts {
        let key = format!("pool:{}", text(get(h, "id").unwrap()));
        for (resource, field, multiplier) in [
            ("vCPU", "vm_used_millivcpu", 1000.),
            ("RAM (MB)", "vm_used_mb", 1.),
            ("Storage (GB)", "ssd_used_gb", 1.),
        ] {
            let sum = workloads
                .iter()
                .filter(|r| r.links.contains(&key))
                .filter_map(|r| r.numbers.get(resource))
                .sum::<f64>();
            assert_eq!(
                (sum * multiplier).round() as u64,
                get(h, field).unwrap().as_u64().unwrap(),
                "{field}"
            );
        }
    }
    eprintln!(
        "Verified {} saved workloads on {} hosts, {} unmatched request rows",
        workloads.len(),
        hosts.len(),
        analysis.counts["Workload rows"] - workloads.len()
    );
}
#[test]
fn product_and_footprint_are_primary_and_duplicate_database_vm_is_suppressed() {
    let resources = Value::Array(vec![
        Value::Array(vec!["mvcpu".into(), 536.into()]),
        Value::Array(vec!["mem_mb".into(), 530.into()]),
        Value::Array(vec!["ssd_iops".into(), 2000.into()]),
    ]);
    let unit = map(vec![
        ("id", 37.into()),
        ("product", "Database".into()),
        ("customer", 18.into()),
        ("substrate", "Vm".into()),
        ("placement", map(vec![("Placed", 1.into())])),
        ("footprint", resources),
    ]);
    let shadow = map(vec![
        ("vm_id", 37.into()),
        (
            "spec",
            map(vec![("vcpu", 8.into()), ("gpu_memory_mb", 4096.into())]),
        ),
        ("customer_id", 18.into()),
        ("host_id", 1.into()),
    ]);
    let analysis = inspect(vec![
        ("units", Value::Map(vec![(37.into(), unit)])),
        ("vm_allocations", Value::Map(vec![(37.into(), shadow)])),
    ]);
    assert_eq!(analysis.counts["Workload"], 1);
    let db = analysis
        .records
        .iter()
        .find(|r| r.id == "units:37")
        .unwrap();
    assert_eq!(db.title, "Database #37");
    assert_eq!(db.numbers["vCPU"], 0.536);
    assert_eq!(db.numbers["GPU memory (MB)"], 4096.);
    assert_eq!(db.numbers["RAM (MB)"], 530.);
    assert_eq!(db.numbers["IOPS"], 2000.);
    assert!(db.links.contains(&"pool:1".to_string()));
}
#[test]
fn gpu_reservations_from_nested_specs_preserve_recorded_footprints() {
    let vgpu = map(vec![("slices", 2.into()), ("gpu_mem_mb", 8192.into())]);
    let unit = map(vec![
        ("id", 113.into()),
        ("product", "Vm".into()),
        (
            "footprint",
            Value::Array(vec![Value::Array(vec!["gpu_mem_mb".into(), 16384.into()])]),
        ),
        ("spec", map(vec![("vgpu", vgpu)])),
    ]);
    let analysis = inspect(vec![("units", Value::Map(vec![(113.into(), unit)]))]);
    let record = analysis
        .records
        .iter()
        .find(|r| r.id == "units:113")
        .unwrap();
    assert_eq!(record.numbers["vGPU slices"], 2.);
    assert_eq!(record.numbers["GPU memory (MB)"], 16384.);
    assert!(!record.facts.iter().any(|(key, _)| key == "vGPU"));
}
fn inspect(entries: Vec<(&str, Value)>) -> Analysis {
    let mut root = rmpv::decode::read_value(&mut std::io::Cursor::new(&fixture()[5..])).unwrap();
    let Value::Map(rows) = &mut root else {
        unreachable!()
    };
    for (name, value) in entries {
        rows.retain(|(k, _)| k.as_str() != Some(name));
        rows.push((name.into(), value));
    }
    let mut bytes = b"CSIMD".to_vec();
    rmpv::encode::write_value(&mut bytes, &root).unwrap();
    Analysis::read(&save::decode(bytes).unwrap())
}
#[test]
fn placement_resolves_both_encodings_without_guessing_redundancy() {
    let inspect_hosts = |hosts| {
        inspect(vec![
            (
                "pool",
                map(vec![(
                    "hosts",
                    Value::Array(
                        (1..=2)
                            .map(|id| map(vec![("id", id.into()), ("rack_id", 2.into())]))
                            .collect(),
                    ),
                )]),
            ),
            (
                "racks",
                Value::Array(vec![map(vec![("id", 2.into()), ("az_id", 7.into())])]),
            ),
            (
                "service_control_planes",
                map(vec![("Function", Value::Array(hosts))]),
            ),
        ])
    };
    let analysis = inspect_hosts(vec![1.into(), map(vec![("host_id", 2.into())])]);
    let p = &analysis.placements["service:Function"];
    assert_eq!(p.spread(), (1, 1));
    assert!(p.shared());
    for entries in [
        vec![1.into(), 1.into()],
        vec![1.into(), 4.into()],
        vec![Value::Nil],
    ] {
        let incomplete = inspect_hosts(entries);
        let placement = &incomplete.placements["service:Function"];
        assert!(!placement.complete && !placement.shared());
    }
}
#[test]
fn incidents_ignore_resolved_and_ruled_out_causes_and_keep_customer_links() {
    let cause = |ruled: bool| {
        map(vec![
            ("ruled_out", ruled.into()),
            ("cleared", false.into()),
            ("confirmed", true.into()),
            (
                "cause",
                map(vec![(
                    "CustomerUnservable",
                    map(vec![("reason", "FleetCapacityExhausted".into())]),
                )]),
            ),
        ])
    };
    let incident = |resolved: Value, ruled: bool| {
        map(vec![
            ("resolved_at", resolved),
            (
                "symptom",
                map(vec![(
                    "Unprovisionable",
                    map(vec![("customer", 1.into()), ("service", "Vm".into())]),
                )]),
            ),
            ("causes", Value::Array(vec![cause(ruled)])),
        ])
    };
    let a = inspect(vec![(
        "active_incidents",
        Value::Array(vec![
            incident(9.into(), false),
            incident(Value::Nil, true),
            incident(Value::Nil, false),
        ]),
    )]);
    let open = a.incidents.as_ref().unwrap();
    assert_eq!(open.len(), 2);
    assert!(!open[0].confirmed);
    assert_eq!(open[1].reason, "Fleet capacity exhausted");
    assert_eq!(open[1].customer, Some(1));
    assert_eq!(
        a.checks
            .iter()
            .find(|c| c.title == "Open incidents")
            .unwrap()
            .records,
        ["customers:1"]
    );
    assert!(
        inspect(vec![("active_incidents", Value::Nil)])
            .incidents
            .is_none()
    );
}
#[test]
fn duplicate_ids_are_integrity_warnings_and_unrecognized_rows_are_partial() {
    let rack = map(vec![("id", 2.into())]);
    let a = inspect(vec![(
        "racks",
        Value::Array(vec![rack.clone(), rack, Value::Nil]),
    )]);
    assert!(a.partial);
    assert_eq!(a.reference_errors, 1);
    assert_eq!(
        a.checks
            .iter()
            .find(|c| c.title == "Entity references")
            .unwrap()
            .status,
        diagnostics::Status::Warning
    );
    assert_eq!(
        a.records.iter().find(|r| r.id == "pool:1").unwrap().numbers["Lowest condition"],
        95.
    );
}
fn map(fields: Vec<(&str, Value)>) -> Value {
    Value::Map(
        fields
            .into_iter()
            .map(|(key, value)| (key.into(), value))
            .collect(),
    )
}
#[test]
fn parser_counts_hosts_resolves_component_owners_and_keeps_numeric_keys() {
    let saved = save::decode(fixture()).unwrap();
    let analysis = Analysis::read(&saved);
    assert_eq!(analysis.counts["Server"], 1);
    let component = analysis
        .records
        .iter()
        .find(|record| record.id == "components:1")
        .unwrap();
    assert_eq!(component.links, vec!["pool:1"]);
    assert!(
        component
            .facts
            .iter()
            .any(|(key, value)| key == "Linked entity" && value.contains("Host 1"))
    );
    assert!(
        analysis
            .records
            .iter()
            .any(|record| record.title == "Synthetic customer")
    );
}
#[test]
fn beta_edits_preserve_unedited_roots_unknown_nested_values_and_registry() {
    let bytes = fixture();
    let saved = save::decode(bytes.clone()).unwrap();
    let edits = [
        Edit {
            id: "service:db:auto_failover_enabled".into(),
            value: false.into(),
        },
        Edit {
            id: "unlock:Function".into(),
            value: true.into(),
        },
        Edit {
            id: "replicas:Function".into(),
            value: 3.into(),
        },
        Edit {
            id: "pool:1:name".into(),
            value: "Renamed host".into(),
        },
        Edit {
            id: "components:1:health_pct".into(),
            value: 70.into(),
        },
        Edit {
            id: "components:1:wear_hours".into(),
            value: 2.5.into(),
        },
        Edit {
            id: "customers:1:customer-name".into(),
            value: "Renamed customer".into(),
        },
    ];
    let after = save::decode(editing::apply(&saved, &edits).unwrap()).unwrap();
    assert_eq!(
        after.section("scenario_id").unwrap(),
        saved.section("scenario_id").unwrap()
    );
    assert_eq!(save::cash(&after).unwrap(), save::cash(&saved).unwrap());
    assert_eq!(
        save::field(&after.mods, "active").unwrap(),
        save::field(&saved.mods, "active").unwrap()
    );
    let pool = after.section("pool").unwrap();
    let host = &field(&pool, "hosts").unwrap().as_array().unwrap()[0];
    assert_eq!(
        field(host, "display_name").unwrap().as_str(),
        Some("Renamed host")
    );
    assert_eq!(
        field(host, "unknown").unwrap(),
        &Value::Binary(vec![0, 255, 1])
    );
    let defs = Analysis::read(&after);
    for edit in &edits {
        assert_eq!(
            defs.fields
                .iter()
                .find(|field| field.id == edit.id)
                .unwrap()
                .original,
            edit.value
        );
    }
    assert_eq!(saved.raw, bytes);
}
#[test]
fn invalid_fields_values_and_duplicate_edits_are_rejected() {
    let saved = save::decode(fixture()).unwrap();
    for edit in [
        Edit {
            id: "components:1:health_pct".into(),
            value: 101.into(),
        },
        Edit {
            id: "replicas:Function".into(),
            value: 0.into(),
        },
        Edit {
            id: "service:lb:algorithm".into(),
            value: "LeastConnections".into(),
        },
        Edit {
            id: "hidden:world-time".into(),
            value: 42.into(),
        },
    ] {
        assert!(editing::apply(&saved, &[edit]).is_err());
    }
    let edit = Edit {
        id: "replicas:Function".into(),
        value: 2.into(),
    };
    assert!(editing::apply(&saved, &[edit.clone(), edit]).is_err());
}
#[test]
fn reviewed_beta_and_cash_changes_commit_together_with_verified_backup() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-fixtures")
        .join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let source = dir.join("source.save");
    let original = fixture();
    std::fs::write(&source, &original).unwrap();
    let mut plan = crate::plan::prepare_editor(
        &source,
        std::path::Path::new(""),
        &[],
        &[],
        &[],
        Some(12500025000000),
        &|_| {},
    )
    .unwrap();
    plan.apply_beta(&[
        Edit {
            id: "unlock:Function".into(),
            value: true.into(),
        },
        Edit {
            id: "components:1:health_pct".into(),
            value: 80.into(),
        },
    ])
    .unwrap();
    let output = crate::plan::automatic_edited_output(&source, "Combined BETA").unwrap();
    crate::plan::commit_with_title(&plan, &output.path, Some("Combined BETA")).unwrap();
    let saved = save::read(&output.path).unwrap();
    assert_eq!(save::cash(&saved).unwrap(), 12500025000000);
    assert_eq!(
        std::fs::read(format!("{}.source-backup", output.path.display())).unwrap(),
        original
    );
    assert!(
        Analysis::read(&saved)
            .fields
            .iter()
            .any(|field| field.id == "unlock:Function" && field.original.as_bool() == Some(true))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn customer_price_edits_preserve_native_single_precision() {
    let saved = save::decode(fixture()).unwrap();
    let analysis = Analysis::read(&saved);
    let definition = analysis
        .fields
        .iter()
        .find(|field| field.id == "customers:1:price_multiplier")
        .unwrap();
    let value = definition.parse("1.1").unwrap();
    assert_eq!(value, Value::F32(1.1));
    let output = save::decode(
        editing::apply(
            &saved,
            &[Edit {
                id: definition.id.clone(),
                value: value.clone(),
            }],
        )
        .unwrap(),
    )
    .unwrap();
    let after = Analysis::read(&output);
    assert_eq!(
        after
            .fields
            .iter()
            .find(|field| field.id == definition.id)
            .unwrap()
            .original,
        value
    );
    assert!(
        editing::apply(
            &saved,
            &[Edit {
                id: definition.id.clone(),
                value: Value::F64(1.1)
            }]
        )
        .is_err()
    );
}

#[test]
fn sfp_modules_resolve_nested_mount_owners_and_keep_spares_unassigned() {
    let mut root = rmpv::decode::read_value(&mut std::io::Cursor::new(&fixture()[5..])).unwrap();
    let make = |id: i64, owner: &str| {
        map(vec![
            ("id", id.into()),
            ("sku", map(vec![("name", "25G SFP28 Module".into())])),
            (
                "mount",
                map(vec![
                    ("owner", map(vec![(owner, 1.into())])),
                    ("family", "NicCage".into()),
                    ("slot", 0.into()),
                ]),
            ),
            ("health_pct", 100.into()),
            ("wear_hours", 0.0.into()),
            ("status", "Healthy".into()),
        ])
    };
    let mounted = make(42, "Host");
    let unknown = make(43, "UnknownOwner");
    let Value::Map(root_fields) = &mut root else {
        panic!("Synthetic map");
    };
    root_fields.push((
        "modules".into(),
        Value::Map(vec![(42.into(), mounted), (43.into(), unknown)]),
    ));
    let mut bytes = b"CSIMD".to_vec();
    rmpv::encode::write_value(&mut bytes, &root).unwrap();
    let saved = save::decode(bytes.clone()).unwrap();
    let analysis = Analysis::read(&saved);
    let record = analysis
        .records
        .iter()
        .find(|r| r.id == "modules:42")
        .unwrap();
    assert_eq!(record.links, vec!["pool:1"]);
    assert_eq!(record.title, "25G SFP28 Module");
    assert!(record.fields.iter().any(|id| id == "modules:42:health_pct"));
    assert!(
        analysis
            .records
            .iter()
            .find(|r| r.id == "modules:43")
            .unwrap()
            .links
            .is_empty()
    );
    let output = editing::apply(
        &saved,
        &[Edit {
            id: "modules:42:health_pct".into(),
            value: 55.into(),
        }],
    )
    .unwrap();
    assert_eq!(saved.raw, bytes);
    let edited = save::decode(output).unwrap();
    let modules = edited.section("modules").unwrap();
    let changed = &modules.as_map().unwrap()[0].1;
    assert_eq!(get(changed, "health_pct").unwrap().as_i64(), Some(55));
    assert_eq!(
        get(changed, "mount"),
        get(
            &root
                .as_map()
                .unwrap()
                .iter()
                .find(|(k, _)| k.as_str() == Some("modules"))
                .unwrap()
                .1
                .as_map()
                .unwrap()[0]
                .1,
            "mount"
        )
    );
}
