//! 第九步 QE 显式配置开关：隔离科学程序和 Slurm 的公开入口回归。
use super::*;
use epwflow::{
    foundation::{readable_state as logs, stages},
    path_coupling::STAGE,
};

fn disable_qe(c: &Case) {
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let mut value = serde_json::to_value(cfg).unwrap();
    value["stages"][STAGE]
        .as_object_mut()
        .unwrap()
        .remove("qe_g");
    value["workflow"][STAGE]
        .as_object_mut()
        .unwrap()
        .remove("qe_points_per_edge");
    let cfg: config::Config = serde_json::from_value(value).unwrap();
    c.put("input.toml", &toml::to_string_pretty(&cfg).unwrap());
}

fn figure(c: &Case) -> Value {
    store::read(
        &c.root
            .join("run/results/9.epw-path-coupling/matrix-elements.plot.json"),
    )
    .unwrap()
}

#[test]
fn optional_qe_omission_runs_only_epw_and_completes_with_two_figures() {
    let c = path_coupling_0078::case();
    disable_qe(&c);
    // 即使直接 QE 来源已离线，EPW-only 也不能准备或核验 QE 工作目录。
    fs::remove_dir_all(c.root.join("run/1.qe-scf")).unwrap();
    success(c.stage_submit("path-coupling", false));
    let jobs = logs::jobs(&c.root.join("run"), stages::Step::PathCoupling).unwrap();
    // Stage allocation 与 finalize 共用同一作业号，不是额外提交。
    assert_eq!(
        jobs.values()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        3,
        "{jobs:?}"
    );
    assert!(!jobs.contains_key("Path coupling task · qe-g"));
    for role in ["epw-g", "epw-nesting", "finalize"] {
        success(path_coupling_0078::execute(&c, role));
    }
    assert!(!c.root.join("run/9.epw-path-coupling/qe-g").exists());
    let calls = fs::read_to_string(c.root.join("path-coupling-calls")).unwrap();
    assert_eq!(calls.lines().collect::<Vec<_>>(), ["epw-g", "epw-nesting"]);
    let doc = logs::read(&c.root.join("run"), stages::Step::PathCoupling).unwrap();
    assert_eq!(doc.get("Stage", "Status"), Some("completed"));
    assert_eq!(doc.get("Stage", "Scientific status"), Some("completed"));
    assert!(figure(&c)["curves"]
        .as_array()
        .unwrap()
        .iter()
        .all(|curve| curve["name"].as_str().unwrap().starts_with("EPW")));
    for name in ["matrix-elements", "nesting"] {
        for ext in ["svg", "png", "pdf"] {
            assert!(c
                .root
                .join(format!("run/results/9.epw-path-coupling/{name}.{ext}"))
                .is_file());
        }
    }
    // 恢复与显式重绘均不追加科学调用。
    success(c.stage_submit("path-coupling", true));
    for name in ["ph.x", "epw.x", "POSCAR"] {
        fs::remove_file(c.root.join(name)).unwrap();
    }
    fs::remove_dir_all(c.root.join("run/6.epw-coarse")).unwrap();
    let result = c.numbered_cli(
        1,
        &["--stage", "path-coupling", "--plot"],
        None,
        "optional-qe-plot",
    );
    success(result);
    assert_eq!(
        fs::read_to_string(c.root.join("path-coupling-calls")).unwrap(),
        calls
    );
}

#[test]
fn optional_qe_disabled_config_keeps_active_qe_protection() {
    let c = path_coupling_0078::case();
    success(c.stage_submit("path-coupling", false));
    // 只留下 QE 活动；删除配置不能掩盖这一旧作业。
    let jobs = logs::jobs(&c.root.join("run"), stages::Step::PathCoupling).unwrap();
    for (role, job) in jobs {
        if role != "Path coupling task · qe-g" {
            c.put(&format!("job-{job}.state"), "COMPLETED");
        }
    }
    disable_qe(&c);
    for (stage, resume) in [("path-coupling", false), ("coarse", true)] {
        let result = c.stage_submit(stage, resume);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("shared model is protected"));
    }
}

#[test]
fn optional_qe_switch_ignores_saved_qe_and_reuses_epw_when_reenabled() {
    let c = path_coupling_0078::case();
    let enabled = fs::read_to_string(c.root.join("input.toml")).unwrap();
    success(c.stage_submit("path-coupling", false));
    for role in ["epw-g", "qe-g", "epw-nesting", "finalize"] {
        success(path_coupling_0078::execute(&c, role));
    }
    let calls = fs::read_to_string(c.root.join("path-coupling-calls")).unwrap();
    let qe = c.root.join("run/results/9.epw-path-coupling/qe-g.json");
    let original = fs::read(&qe).unwrap();
    disable_qe(&c);
    // 禁用分支的旧包即使损坏，也不能阻止两项有效结果出图。
    fs::write(&qe, "unreadable old QE result").unwrap();
    success(c.stage_submit("path-coupling", false));
    assert!(figure(&c)["curves"]
        .as_array()
        .unwrap()
        .iter()
        .all(|curve| curve["name"].as_str().unwrap().starts_with("EPW")));
    assert_eq!(fs::read_to_string(&qe).unwrap(), "unreadable old QE result");
    fs::write(&qe, original).unwrap();
    c.put("input.toml", &enabled);
    success(c.stage_submit("path-coupling", false));
    assert!(figure(&c)["curves"]
        .as_array()
        .unwrap()
        .iter()
        .any(|curve| curve["name"].as_str().unwrap().starts_with("QE")));
    assert_eq!(
        fs::read_to_string(c.root.join("path-coupling-calls")).unwrap(),
        calls
    );
}
