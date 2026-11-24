//! #78 公开 CLI 与跨进程回执回归；原生科学和 Slurm 均为隔离替身。
use super::*;
use epwflow::{
    foundation::{readable_state as logs, stages::Step},
    path_coupling::STAGE,
};

pub(super) fn case() -> Case {
    let c = Case::numbered();
    c.stage_setup();
    success(c.stage_submit("scf", false));
    success(c.stage_execute());
    reuse_0052_seed_coarse(&c);
    c.put(
        "run/6.epw-coarse/crystal.fmt",
        "2\n6\n2 0\n1 0 0 0 1 0 0 0 1\n1 0 0 0 1 0 0 0 1\n1\n1\n",
    );
    logs::update(&c.root.join("run"), Step::Coarse, |d| {
        d.set("Stage", "Scientific status", "completed");
        d.set("Stage", "Batch", "seed-model");
        Ok(())
    })
    .unwrap();
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let geometry =
        epwflow::qe_data::xml::Geometry::read(&epwflow::path_coupling::inputs::scf_xml(&cfg))
            .unwrap();
    let mut model = format!(
        "{}\n{}\n2 0\n",
        geometry.atoms.len(),
        geometry.atoms.len() * 3
    );
    for row in &geometry.lattice {
        for value in row {
            model.push_str(&format!("{:.16e} ", value / geometry.alat));
        }
    }
    model.push('\n');
    for row in &geometry.reciprocal {
        for value in row {
            model.push_str(&format!("{value:.16e} "));
        }
    }
    model.push_str(&format!("\n1\n{:.16e}\n", geometry.alat));
    c.put("run/6.epw-coarse/crystal.fmt", &model);
    let mut v = serde_json::to_value(&cfg).unwrap();
    v["stages"][STAGE] = json!({"epw_g":{"fsthick":100.0},"qe_g":{"tr2_ph":1e-12},"nesting":{"fsthick":1.0,"degaussw":0.05,"nkf":[2,2,2]}});
    v["workflow"][STAGE] = json!({"epw_points_per_edge":3,"qe_points_per_edge":2,"nesting_points_per_edge":4,"fermi_source":"coarse","band_pairs":[{"qe":[1,1],"epw":[1,1]}],"mode_pairs":[[4,4]]});
    v["plot"] = json!({"formats":["svg","png","pdf"]});
    let cfg: config::Config = serde_json::from_value(v).unwrap();
    c.put("input.toml", &toml::to_string_pretty(&cfg).unwrap());
    c.put(
        "path_coupling_native_io.py",
        include_str!("../fixtures/path_coupling_native_io.py"),
    );
    for name in ["ph.x", "epw.x"] {
        c.script(
            name,
            &format!(
                "#!/bin/sh\n# DFTFLOW_EPW_INTERPOLATE=1\nexec /usr/bin/python3 {} \"$@\"\n",
                shell_quote(c.root.join("path_coupling_native_io.py").to_str().unwrap())
            ),
        );
    }
    c
}
pub(super) fn execute(c: &Case, role: &str) -> Output {
    let root = c.root.join("run");
    let label = format!("Path coupling task · {role}");
    let doc = logs::read(&root, Step::PathCoupling).unwrap();
    let script = logs::resolve(&root, doc.get(&label, "Script").unwrap());
    let job = logs::jobs(&root, Step::PathCoupling).unwrap()[&label];
    let o = c
        .scheduled_command(&script, script.parent().unwrap(), job)
        .output()
        .unwrap();
    c.put(
        &format!("stage9-{role}.stdout"),
        &String::from_utf8_lossy(&o.stdout),
    );
    c.put(
        &format!("stage9-{role}.stderr"),
        &String::from_utf8_lossy(&o.stderr),
    );
    c.put(
        &format!("job-{job}.state"),
        if o.status.success() {
            "COMPLETED"
        } else {
            "FAILED"
        },
    );
    o
}
fn calls(c: &Case) -> String {
    fs::read_to_string(c.root.join("path-coupling-calls")).unwrap_or_default()
}
fn run(c: &Case, roles: &[&str]) {
    for role in roles {
        success(execute(c, role));
    }
}

#[test]
fn review_0078_qe_input_supplies_native_response_output() {
    let c = case();
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let input = epwflow::path_coupling::inputs::qe_input(&cfg).unwrap();
    assert!(input.contains("fildvscf = 'dvscf'"), "{input}");
    assert!(input.contains("trans = .true."), "{input}");
}

#[test]
fn review_0078_qe_rejects_a_model_with_another_absolute_cell() {
    let c = case();
    let path = c.root.join("run/6.epw-coarse/crystal.fmt");
    let mut values = fs::read_to_string(&path)
        .unwrap()
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    values[23] = "1000000".into();
    fs::write(path, values.join("\n")).unwrap();
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    assert!(format!(
        "{:#}",
        epwflow::path_coupling::inputs::qe_input(&cfg).unwrap_err()
    )
    .contains("lattices"));
}

#[test]
fn review_0078_changed_curve_selection_refreshes_without_science() {
    let c = case();
    success(c.stage_submit("path-coupling", false));
    run(&c, &["epw-g", "qe-g", "epw-nesting", "finalize"]);
    let before = calls(&c);
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let mut value = serde_json::to_value(cfg).unwrap();
    value["workflow"][STAGE]["band_pairs"] = json!([{ "qe": [2,2], "epw": [2,2] }]);
    let cfg: config::Config = serde_json::from_value(value).unwrap();
    c.put("input.toml", &toml::to_string_pretty(&cfg).unwrap());
    success(c.stage_submit("path-coupling", false));
    assert_eq!(calls(&c), before);
    let figure: Value = store::read(
        &c.root
            .join("run/results/9.epw-path-coupling/matrix-elements.plot.json"),
    )
    .unwrap();
    assert!(figure["curves"][0]["name"]
        .as_str()
        .unwrap()
        .contains("(2,2)"));
}

#[test]
fn review_0078_a_terminal_first_reader_does_not_hide_other_active_readers() {
    let c = case();
    success(c.stage_submit("path-coupling", false));
    let jobs = logs::jobs(&c.root.join("run"), Step::PathCoupling).unwrap();
    c.put(
        &format!("job-{}.state", jobs["Path coupling task · epw-g"]),
        "COMPLETED",
    );
    let result = c.stage_submit("coarse", true);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("shared model is protected"));
}

#[test]
fn review_0078_nesting_keeps_each_requested_grid_axis() {
    let c = case();
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let mut value = serde_json::to_value(cfg).unwrap();
    value["stages"][STAGE]["nesting"]
        .as_object_mut()
        .unwrap()
        .retain(|k, _| !k.starts_with("nkf"));
    value["stages"][STAGE]["nesting"]["nkf"] = json!([2, 3, 4]);
    let cfg: config::Config = serde_json::from_value(value).unwrap();
    let input = epwflow::path_coupling::inputs::epw_input(&cfg, "epw-nesting").unwrap();
    for (i, n) in [2, 3, 4].iter().enumerate() {
        assert!(input.contains(&format!("nkf{} = {}", i + 1, n)), "{input}");
    }
    assert!(!input.contains("filkf"), "{input}");
}

#[test]
fn review_0078_epw_coordinates_remain_crystal_for_hexagonal_basis() {
    let c = case();
    let path = c.root.join("run/6.epw-coarse/crystal.fmt");
    let raw = fs::read_to_string(&path).unwrap();
    let mut values = raw
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let bg = [
        "1",
        "0.5773502691896258",
        "0",
        "0",
        "1.1547005383792517",
        "0",
        "0",
        "0",
        "1",
    ];
    let at = [
        "1",
        "0",
        "0",
        "-0.5",
        "0.8660254037844386",
        "0",
        "0",
        "0",
        "1",
    ];
    for (i, value) in at.iter().enumerate() {
        values[4 + i] = (*value).into();
    }
    for (i, value) in bg.iter().enumerate() {
        values[13 + i] = (*value).into();
    }
    fs::write(path, values.join("\n")).unwrap();
    // 此用例只改变 EPW 模型晶格，QE 来源故意保持原样；0079 在提交端拒绝不匹配的 qe-g。
    let submitted = c.stage_submit("path-coupling", false);
    assert!(!submitted.status.success());
    assert!(String::from_utf8_lossy(&submitted.stderr)
        .contains("absolute lattices or atom counts differ"));
    success(execute(&c, "epw-g"));
    success(execute(&c, "epw-nesting"));
}

#[test]
fn path_0078_public_single_submit_completes_three_tasks_and_redraws_offline() {
    let c = case();
    let model = c.root.join("run/6.epw-coarse/out/scf.epmatwp");
    let before = fs::read(&model).unwrap();
    success(c.stage_submit("path-coupling", false));
    assert!(calls(&c).is_empty(), "Submission must not execute science");
    let root = c.root.join("run");
    let doc = logs::read(&root, Step::PathCoupling).unwrap();
    let script = logs::resolve(
        &root,
        doc.get("Path coupling task · finalize", "Script").unwrap(),
    );
    assert!(fs::read_to_string(script)
        .unwrap()
        .contains("--dependency=afterany:"));
    assert!(!root.join("7.epw-fine").exists() && !root.join("8.epw-superconductivity").exists());
    run(&c, &["epw-g", "qe-g", "epw-nesting", "finalize"]);
    for role in ["epw-g", "epw-nesting"] {
        let text = fs::read_to_string(root.join("9.epw-path-coupling").join(role).join("epw.in")).unwrap();
        assert!(text.contains("use_ws = .true."));
    }
    assert_eq!(calls(&c).lines().count(), 3);
    let output = root.join("results/9.epw-path-coupling");
    for stem in ["matrix-elements", "nesting"] {
        for format in ["png", "svg", "pdf"] {
            assert!(output.join(format!("{stem}.{format}")).is_file());
        }
    }
    let matrix: Value = store::read(&output.join("matrix-elements.plot.json")).unwrap();
    assert_eq!(matrix["curves"][0]["points"].as_array().unwrap().len(), 3);
    assert_eq!(matrix["curves"][1]["points"].as_array().unwrap().len(), 4);
    assert_eq!(matrix["curves"][0]["dashed"], false);
    assert_eq!(matrix["curves"][1]["dashed"], true);
    let science = calls(&c);
    let submissions = fs::read(c.root.join("submissions")).unwrap();
    success(c.stage_submit("path-coupling", false));
    assert_eq!(calls(&c), science);
    assert_eq!(fs::read(c.root.join("submissions")).unwrap(), submissions);
    for name in [
        "epw.x", "ph.x", "pw.x", "scontrol", "sbatch", "sacct", "POSCAR", "KPATH.in",
    ] {
        fs::remove_file(c.root.join(name)).unwrap();
    }
    fs::remove_dir_all(root.join("6.epw-coarse")).unwrap();
    success(c.numbered_cli(
        1,
        &["--stage", "path-coupling", "--plot"],
        None,
        "stage9-offline-plot",
    ));
    assert_eq!(calls(&c), science);
    assert_eq!(before.len(), 16 * 5 * 5 * 6);
}

#[test]
fn path_0078_literal_native_values_keep_all_points_and_redraw_legacy_bundles_offline() {
    let c = case();
    c.put(
        "literal-matrix",
        "do not interpret electronic energies or phonon frequencies",
    );
    success(c.stage_submit("path-coupling", false));
    run(&c, &["epw-g", "qe-g", "epw-nesting", "finalize"]);
    let output = c.root.join("run/results/9.epw-path-coupling");
    let figure: Value = store::read(&output.join("matrix-elements.plot.json")).unwrap();
    for (curve, expected) in figure["curves"]
        .as_array()
        .unwrap()
        .iter()
        .zip([vec![0.0, 4.2, 4.3], vec![0.0, 4.2, 4.3, 4.4]])
    {
        let values = curve["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p[1].as_f64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(values, expected);
    }
    assert_eq!(
        figure["curves"].as_array().unwrap().len(),
        2,
        "Frequencies must not split curves"
    );
    for role in ["qe-g", "epw-g"] {
        let path = output.join(format!("{role}.json"));
        let mut bundle: Value = store::read(&path).unwrap();
        assert_eq!(bundle["schema_version"], 2);
        assert!(bundle.get("acoustic_cutoff_mev").is_none());
        for point in bundle["matrix"]["points"].as_array_mut().unwrap() {
            for row in point["rows"].as_array_mut().unwrap() {
                assert!(row.get("enk_ev").is_none() && row.get("omega_mev").is_none());
                // 旧包中的能量、平均空间及频率状态不得重新成为出图门槛。
                row["enk_ev"] = if role == "qe-g" {
                    row["ibnd"].clone()
                } else {
                    json!(0.0)
                };
                row["enkq_ev"] = json!(0.2001);
                row["omega_mev"] = json!(-1.0);
                row["frequency_status"] = json!("imaginary");
            }
        }
        bundle["schema_version"] = json!(1);
        bundle["acoustic_cutoff_mev"] = json!(-1.0);
        store::write(&path, &bundle).unwrap();
    }
    let before = calls(&c);
    let submissions = fs::read(c.root.join("submissions")).unwrap();
    for name in [
        "epw.x", "ph.x", "pw.x", "scontrol", "sbatch", "sacct", "POSCAR", "KPATH.in",
    ] {
        fs::remove_file(c.root.join(name)).unwrap();
    }
    fs::remove_dir_all(c.root.join("run/6.epw-coarse")).unwrap();
    success(c.numbered_cli(
        1,
        &["--stage", "path-coupling", "--plot"],
        None,
        "literal-offline-plot",
    ));
    let redrawn: Value = store::read(&output.join("matrix-elements.plot.json")).unwrap();
    assert_eq!(redrawn, figure);
    assert_eq!(calls(&c), before);
    assert_eq!(fs::read(c.root.join("submissions")).unwrap(), submissions);
}

#[test]
fn path_0078_revalidates_completed_science_without_resubmitting_old_energy_failures() {
    let c = case();
    success(c.stage_submit("path-coupling", false));
    run(&c, &["epw-g", "qe-g", "epw-nesting", "finalize"]);
    let before = calls(&c);
    let submissions = fs::read(c.root.join("submissions")).unwrap();
    logs::update(&c.root.join("run"), Step::PathCoupling, |d| {
        for role in ["epw-g", "qe-g"] {
            let section = format!("Path coupling task · {role}");
            d.set(&section, "Status", "validation failed");
            d.set(&section, "Validation status", "failed");
            d.set(
                &section,
                "Failure",
                "printed electronic energies cannot resolve the selected degenerate group",
            );
        }
        Ok(())
    })
    .unwrap();
    success(c.stage_submit("path-coupling", false));
    let doc = logs::read(&c.root.join("run"), Step::PathCoupling).unwrap();
    for role in ["epw-g", "qe-g"] {
        let section = format!("Path coupling task · {role}");
        assert_eq!(doc.get(&section, "Status"), Some("completed"));
        assert_eq!(doc.get(&section, "Validation status"), Some("completed"));
        assert!(doc.get(&section, "Failure").is_none());
    }
    assert_eq!(calls(&c), before);
    assert_eq!(fs::read(c.root.join("submissions")).unwrap(), submissions);
}

#[test]
fn path_0078_failed_qe_keeps_epw_and_publishes_nesting_then_resumes_only_qe() {
    let c = case();
    c.put("fail-qe-g", "controlled failure");
    success(c.stage_submit("path-coupling", false));
    run(&c, &["epw-g", "epw-nesting"]);
    assert!(!execute(&c, "qe-g").status.success());
    assert!(c
        .root
        .join("run/results/9.epw-path-coupling/nesting.svg")
        .is_file());
    assert!(!execute(&c, "finalize").status.success());
    let before = calls(&c);
    fs::remove_file(c.root.join("fail-qe-g")).unwrap();
    c.put(
        "run/9.epw-path-coupling/qe-g/user-note.txt",
        "retain unknown content",
    );
    success(c.stage_submit("path-coupling", true));
    run(&c, &["qe-g", "finalize"]);
    assert_eq!(
        fs::read_to_string(c.root.join("run/9.epw-path-coupling/qe-g/user-note.txt")).unwrap(),
        "retain unknown content"
    );
    let after = calls(&c);
    for role in ["epw-g", "epw-nesting"] {
        assert_eq!(
            after.lines().filter(|r| *r == role).count(),
            before.lines().filter(|r| *r == role).count()
        );
    }
    assert_eq!(after.lines().filter(|r| *r == "qe-g").count(), 2);
}

#[test]
fn path_0078_unknown_receipts_and_bidirectional_model_protection() {
    let c = case();
    success(c.stage_submit("path-coupling", false));
    assert!(!c.stage_submit("path-coupling", true).status.success());
    assert!(
        !c.stage_submit("coarse", true).status.success(),
        "Active path readers must protect stage 6 model"
    );
    let doc = logs::read(&c.root.join("run"), Step::PathCoupling).unwrap();
    assert_eq!(
        doc.get("Path coupling task · epw-g", "Status"),
        Some("submitted")
    );
    let c = case();
    logs::update(&c.root.join("run"), Step::Coarse, |d| {
        d.set("Coarse task · model", "Status", "submission unknown");
        Ok(())
    })
    .unwrap();
    let out = c.stage_submit("path-coupling", false);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("scheduler_unknown"));
    assert!(calls(&c).is_empty());
    let c = case();
    c.script("sbatch", "#!/bin/sh\nprintf 'unconfirmed\\n'\n");
    assert!(!c.stage_submit("path-coupling", false).status.success());
    assert_eq!(
        logs::read(&c.root.join("run"), Step::PathCoupling)
            .unwrap()
            .get("Path coupling task · epw-g", "Status"),
        Some("submission unknown")
    );
    assert!(!c.stage_submit("path-coupling", true).status.success());
}

#[test]
fn path_0078_wrong_initial_k_refuses_qe_but_keeps_other_branches() {
    let c = case();
    c.numbered_change(|cfg| {
        cfg.set_native(&[STAGE, "workflow", "k"], json!([0.123, 0.0, 0.0]))
            .unwrap()
    });
    // 0079：已知 SCF 采样不满足输入时，在提交端拒绝 qe-g，其他分支仍可执行。
    let out = c.stage_submit("path-coupling", false);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("absent from the actual SCF sampling"));
    assert!(!logs::read(&c.root.join("run"), Step::PathCoupling)
        .unwrap()
        .sections
        .contains_key("Path coupling task · qe-g"));
    run(&c, &["epw-g", "epw-nesting"]);
    assert_eq!(calls(&c).lines().count(), 2);
    assert!(c
        .root
        .join("run/results/9.epw-path-coupling/nesting.svg")
        .is_file());
}

#[test]
fn path_0078_plot_failure_keeps_success_formats_and_does_not_retry_automatically() {
    let c = case();
    let output = c.root.join("run/results/9.epw-path-coupling");
    fs::create_dir_all(output.join("nesting.pdf")).unwrap();
    success(c.stage_submit("path-coupling", false));
    run(&c, &["epw-g", "qe-g"]);
    assert!(!execute(&c, "epw-nesting").status.success());
    assert!(
        output.join("nesting.svg").is_file()
            && output.join("nesting.png").is_file()
            && output.join("epw-nesting.json").is_file()
    );
    assert!(!execute(&c, "finalize").status.success());
    let before = calls(&c);
    fs::remove_dir(output.join("nesting.pdf")).unwrap();
    assert!(
        !c.stage_submit("path-coupling", true).status.success(),
        "Failed plotting must require explicit --plot"
    );
    assert!(!output.join("nesting.pdf").exists());
    assert_eq!(calls(&c), before);
    success(c.numbered_cli(
        1,
        &["--stage", "path-coupling", "--plot"],
        None,
        "stage9-plot-recovery",
    ));
    assert_eq!(calls(&c), before);
    assert!(output.join("nesting.pdf").is_file());
}
