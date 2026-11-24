//! #77：公开 CLI、独立脚本和真实跨进程并发；原生程序是 IO 替身。
use super::*;
use epwflow::foundation::{readable_state as logs, stages::Step};

impl Case {
    pub(super) fn coarse_execute_task(&self, role: &str) -> Output {
        let root=self.root.join("run");
        let label=format!("Coarse task · {role}");
        let doc=logs::read(&root,Step::Coarse).unwrap();
        let script=logs::resolve(&root,doc.get(&label,"Script").unwrap());
        let job=logs::jobs(&root,Step::Coarse).unwrap()[&label];
        let output=self.scheduled_command(&script,script.parent().unwrap(),job).output().unwrap();
        self.put(&format!("{role}-worker.stdout"),&String::from_utf8_lossy(&output.stdout));
        self.put(&format!("{role}-worker.stderr"),&String::from_utf8_lossy(&output.stderr));
        self.put(&format!("job-{job}.state"),if output.status.success(){"COMPLETED"}else{"FAILED"});
        output
    }
}
pub(super) fn case() -> Case {
    let c=Case::numbered();c.stage_setup();
    for stage in ["scf","nscf","electronic","phonon","wannier"] {
        success(c.stage_submit(stage,false));success(c.stage_execute());
    }
    c
}
fn calls(c:&Case)->String {fs::read_to_string(c.root.join("epw-calls")).unwrap_or_default()}

#[test]
fn coarse_0077_model_then_independent_restarts_and_separate_exports() {
    let c=case();
    let before=calls(&c);
    success(c.stage_submit("coarse",false));
    assert_eq!(calls(&c),before,"Submission cannot execute science on the login process");
    success(c.coarse_execute_task("model"));
    let root=c.root.join("run");
    let dir=root.join("6.epw-coarse");
    assert!(fs::read_to_string(dir.join("epw_coarse.in")).unwrap().contains("interpolate = .false."));
    assert!(fs::read_to_string(dir.join("epw_coarse.in")).unwrap().contains("use_ws = .true."));
    let doc=logs::read(&root,Step::Coarse).unwrap();
    let jobs=logs::jobs(&root,Step::Coarse).unwrap();
    for branch in ["phonon-band","phonon-dos"] {
        let label=format!("Coarse task · {branch}");
        assert_eq!(doc.get(&label,"Status"),Some("submitted"));
        let script=logs::resolve(&root,doc.get(&label,"Script").unwrap());
        assert!(!fs::read_to_string(script).unwrap().contains("--dependency="),"Branches must have no mutual dependency");
    }
    let final_script=logs::resolve(&root,doc.get("Coarse task · finalize","Script").unwrap());
    assert!(fs::read_to_string(final_script).unwrap().contains(&format!(
        "--dependency=afterany:{}:{}",jobs["Coarse task · phonon-band"],jobs["Coarse task · phonon-dos"])));
    assert!(!c.stage_submit("coarse",false).status.success(),"Active branches must protect the model");
    for branch in ["phonon-band","phonon-dos"] {
        assert!(!dir.join(branch).join("selecq.fmt").exists(),"selecq.fmt must not be prepared by epwflow");
    }
    success(c.coarse_execute_task("phonon-dos"));
    success(c.coarse_execute_task("phonon-band"));
    for branch in ["phonon-band","phonon-dos"] {
        let path=dir.join(branch);
        assert_eq!(fs::read_to_string(path.join("kpoints.dat")).unwrap().lines().next(),Some("1 crystal"));
        let input=fs::read_to_string(path.join("epw.in")).unwrap();
        assert!(input.contains("use_ws = .true."));
        assert!(input.contains("epwread = .true.") && input.contains("epwwrite = .false."));
        assert!(input.contains("selecqread = .false."));
        assert!(input.contains("prtgkk = .false.") && input.contains("fsthick = 100.0"));
        assert!(path.join("selecq.fmt").is_file(),"EPW must create its native q selection");
        assert_eq!(fs::canonicalize(path.join("out/scf.epmatwp")).unwrap(),fs::canonicalize(dir.join("out/scf.epmatwp")).unwrap());
        assert!(!path.join("out/scf.save").exists());
    }
    success(c.coarse_execute_task("finalize"));
    let output=root.join("results/6.epw-coarse");
    for name in ["epw_phband.dat","epw_phdos.dat","phonon.png"] {assert!(output.join(name).is_file(),"{name}");}
    let data=fs::read_to_string(output.join("epw_phband.dat")).unwrap();
    assert!(data.lines().filter(|l|!l.starts_with('#')).all(|l|l.split_whitespace().count()==11));
    let before=calls(&c);
    success(c.stage_submit("coarse",false));
    fs::remove_file(output.join("epw_phband.dat")).unwrap();
    fs::remove_file(output.join("epw_phdos.dat")).unwrap();
    success(c.numbered_cli(1,&["--stage","coarse","--plot"],None,"coarse-replot"));
    assert!(output.join("epw_phband.dat").is_file() && output.join("epw_phdos.dat").is_file());
    assert_eq!(calls(&c),before,"Complete stage and redraw must reuse scientific outputs");
}

#[test]
fn coarse_0077_dos_mesh_change_preserves_model_and_band() {
    let c=case();success(c.stage_submit("coarse",false));success(c.stage_execute());
    let dir=c.root.join("run/6.epw-coarse");
    let model=fs::read(dir.join("epw_coarse.out")).unwrap();
    let band=fs::read(dir.join("phonon-band/phband.freq")).unwrap();
    let before=calls(&c);
    c.numbered_change(|cfg|cfg.set_native(&["6.epw-coarse","workflow","dos_qmesh"],json!([2,2,2])).unwrap());
    success(c.stage_submit("coarse",false));
    let doc=logs::read(&c.root.join("run"),Step::Coarse).unwrap();
    assert_eq!(doc.get("Coarse task · phonon-band","Status"),Some("completed"));
    assert_eq!(doc.get("Coarse task · phonon-dos","Status"),Some("submitted"));
    success(c.stage_execute());
    assert_eq!(model,fs::read(dir.join("epw_coarse.out")).unwrap());
    assert_eq!(band,fs::read(dir.join("phonon-band/phband.freq")).unwrap());
    assert_eq!(calls(&c).matches("coarse ").count(),before.matches("coarse ").count());
    assert_eq!(fs::read_to_string(dir.join("phonon-dos/qpoints.dat")).unwrap().lines().next(),Some("8 crystal"));
}

#[test]
fn coarse_0077_failed_dos_resumes_only_dos() {
    let c=case();
    let original=fs::read_to_string(c.root.join("epw.x")).unwrap();
    c.script("epw.x",&original.replace("root=pathlib.Path", "root=pathlib.Path"));
    let marker="sys.stdin=io.StringIO(text)";
    c.script("epw.x",&original.replace(marker,&format!("{marker}\nif (root/'fail-dos').exists() and pathlib.Path.cwd().name=='phonon-dos': sys.exit(17)")));
    c.put("fail-dos","failure");
    success(c.stage_submit("coarse",false));success(c.coarse_execute_task("model"));
    success(c.coarse_execute_task("phonon-band"));
    assert!(c.root.join("run/results/6.epw-coarse/epw_phband.dat").is_file(),"Successful band data must not depend on DOS or the finalizer");
    assert!(!c.coarse_execute_task("phonon-dos").status.success());
    assert!(!c.coarse_execute_task("finalize").status.success());
    let root=c.root.join("run");
    assert_eq!(logs::read(&root,Step::Coarse).unwrap().get("Stage","Scientific status"),Some("completed"));
    let model=fs::read(root.join("6.epw-coarse/epw_coarse.out")).unwrap();
    let band=fs::read(root.join("6.epw-coarse/phonon-band/phband.freq")).unwrap();
    fs::remove_file(c.root.join("fail-dos")).unwrap();
    let before=calls(&c);
    success(c.stage_submit("coarse",true));success(c.stage_execute());
    assert_eq!(model,fs::read(root.join("6.epw-coarse/epw_coarse.out")).unwrap());
    assert_eq!(band,fs::read(root.join("6.epw-coarse/phonon-band/phband.freq")).unwrap());
    assert_eq!(calls(&c).matches("coarse ").count(),before.matches("coarse ").count());
}

#[test]
fn coarse_0077_prepare_does_not_remove_model() {
    let c=case();success(c.stage_submit("coarse",false));success(c.stage_execute());
    let dir=c.root.join("run/6.epw-coarse");
    let model=fs::read(dir.join("out/scf.epmatwp")).unwrap();
    c.numbered_change(|cfg|cfg.set_native(&["6.epw-coarse","epw","INPUTEPW","eps_acoustic"],json!(2.0)).unwrap());
    success(c.numbered_cli(1,&["--stage","coarse"],None,"coarse-prepare"));
    assert_eq!(model,fs::read(dir.join("out/scf.epmatwp")).unwrap(),"Script preparation must preserve the existing model");
}

#[test]
fn coarse_0077_saved_electronic_point_must_remain_gamma() {
    let c=case();success(c.stage_submit("coarse",false));success(c.stage_execute());
    fs::write(c.root.join("run/6.epw-coarse/phonon-band/kpoints.dat"),"1 crystal\n0.5 0 0 1\n").unwrap();
    let output=c.numbered_cli(1,&["--stage","coarse","--plot"],None,"coarse-corrupt-k");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Gamma"));
}

#[test]
fn coarse_0077_unknown_model_receipt_is_not_retried() {
    let c=case();c.script("sbatch","#!/bin/sh\nprintf 'unknown receipt\\n'\n");
    assert!(!c.stage_submit("coarse",false).status.success());
    assert_eq!(logs::read(&c.root.join("run"),Step::Coarse).unwrap().get("Coarse task · model","Status"),Some("submission unknown"));
    let output=c.stage_submit("coarse",true);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("scheduler_unknown"));
}

#[test]
fn coarse_0077_workers_overlap_without_sharing_writable_directory() {
    let c=case();success(c.stage_submit("coarse",false));success(c.coarse_execute_task("model"));
    let original=fs::read_to_string(c.root.join("epw.x")).unwrap();
    let marker="sys.stdin=io.StringIO(text)";
    let barrier=r#"
import time
branch=pathlib.Path.cwd().name
if branch in ('phonon-band','phonon-dos'):
    (root/(branch+'-entered')).touch()
    peer='phonon-dos' if branch=='phonon-band' else 'phonon-band'
    limit=time.time()+8
    while not (root/(peer+'-entered')).exists() and time.time()<limit: time.sleep(.02)
    assert (root/(peer+'-entered')).exists(),'The other independent worker could not enter'
"#;
    c.script("epw.x",&original.replace(marker,&format!("{marker}\n{barrier}")));
    let root=c.root.join("run");
    let doc=logs::read(&root,Step::Coarse).unwrap();let jobs=logs::jobs(&root,Step::Coarse).unwrap();
    let mut children=Vec::new();
    for branch in ["phonon-band","phonon-dos"] {
        let label=format!("Coarse task · {branch}");
        let script=logs::resolve(&root,doc.get(&label,"Script").unwrap());
        let mut command=c.scheduled_command(&script,script.parent().unwrap(),jobs[&label]);
        command.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        children.push(command.spawn().unwrap());
    }
    for child in children {success(child.wait_with_output().unwrap());}
    success(c.coarse_execute_task("finalize"));
}

#[test]
fn coarse_0077_partial_submission_keeps_successful_model_and_branch() {
    let c=case();
    success(c.stage_submit("coarse",false));
    fs::rename(c.root.join("sbatch"),c.root.join("sbatch-original")).unwrap();
    c.script("sbatch",r#"#!/usr/bin/python3
from pathlib import Path
import subprocess,sys
root=Path(__file__).parent
if 'phonon-dos' in sys.argv[-1] and not (root/'allow-dos-submit').exists():
    print('controlled scheduler rejection',file=sys.stderr)
    sys.exit(1)
sys.exit(subprocess.call([str(root/'sbatch-original'),*sys.argv[1:]]))
"#);
    assert!(!c.coarse_execute_task("model").status.success(),"Coordinator must report partial submission failure");
    let root=c.root.join("run");
    let doc=logs::read(&root,Step::Coarse).unwrap();
    assert_eq!(doc.get("Stage","Scientific status"),Some("completed"));
    assert_eq!(doc.get("Coarse task · phonon-band","Status"),Some("submitted"));
    assert_eq!(doc.get("Coarse task · phonon-dos","Status"),Some("failed"));
    success(c.coarse_execute_task("phonon-band"));
    let before=calls(&c);
    c.put("allow-dos-submit","retry");
    success(c.stage_submit("coarse",true));
    success(c.stage_execute());
    assert_eq!(calls(&c).matches("coarse ").count(),before.matches("coarse ").count());
    assert_eq!(calls(&c).lines().filter(|l|l.contains("phonon-band")).count(),before.lines().filter(|l|l.contains("phonon-band")).count());
}

#[test]
fn coarse_0077_branch_prepare_preserves_old_frequencies() {
    let c=case();success(c.stage_submit("coarse",false));success(c.stage_execute());
    let path=c.root.join("run/6.epw-coarse/phonon-dos/phband.freq");
    let before=fs::read(&path).unwrap();
    c.numbered_change(|cfg|cfg.set_native(&["6.epw-coarse","workflow","dos_qmesh"],json!([2,2,2])).unwrap());
    success(c.numbered_cli(1,&["--stage","coarse"],None,"coarse-branch-prepare"));
    assert_eq!(before,fs::read(path).unwrap(),"Preparing a changed branch must not delete its previous scientific outputs");
}

#[test]
fn coarse_0077_export_failure_keeps_science_and_resumes_without_epw() {
    let c=case();success(c.stage_submit("coarse",false));success(c.coarse_execute_task("model"));
    let output=c.root.join("run/results/6.epw-coarse/epw_phband.dat");
    fs::create_dir_all(&output).unwrap();
    assert!(!c.coarse_execute_task("phonon-band").status.success());
    let root=c.root.join("run");
    assert_eq!(logs::read(&root,Step::Coarse).unwrap().get("Coarse task · phonon-band","Status"),Some("completed"));
    assert!(root.join("6.epw-coarse/phonon-band/phband.freq").is_file());
    success(c.coarse_execute_task("phonon-dos"));
    assert!(!c.coarse_execute_task("finalize").status.success());
    fs::remove_dir(output).unwrap();
    let before=calls(&c);
    success(c.stage_submit("coarse",true));
    assert_eq!(calls(&c),before,"A data export error must not cause EPW to run again");
    assert!(root.join("results/6.epw-coarse/epw_phband.dat").is_file());
}

#[test]
fn coarse_0077_flat_native_controls_roundtrip_and_reject_wrong_types() {
    let c=Case::numbered();
    c.numbered_change(|cfg|{
        cfg.set_native(&["6.epw-coarse","epw","INPUTEPW","interpolate"],json!(false)).unwrap();
        cfg.set_native(&["6.epw-coarse","epw","INPUTEPW","prtgkk"],json!(true)).unwrap();
    });
    let cfg=config::Config::load(&c.root.join("input.toml")).unwrap();
    assert!(!cfg.native_value::<bool>(&["6.epw-coarse","epw","INPUTEPW","interpolate"]).unwrap());
    assert!(cfg.native_value::<bool>(&["6.epw-coarse","epw","INPUTEPW","prtgkk"]).unwrap());
    let text=fs::read_to_string(c.root.join("input.toml")).unwrap();
    fs::write(c.root.join("input.toml"),text.replace("interpolate = false","interpolate = \"false\"")).unwrap();
    assert!(config::Config::load(&c.root.join("input.toml")).is_err());
}

#[test]
fn coarse_0077_sparse_flat_model_has_no_dense_grid_or_comparison_section() {
    let c=case();
    c.numbered_change(|cfg|{
        cfg.set_native(&["6.epw-coarse","epw","INPUTEPW","interpolate"],json!(false)).unwrap();
        cfg.set_native(&["6.epw-coarse","workflow","dos_qmesh"],json!([2,2,2])).unwrap();
    });
    let mut input:toml::Value=toml::from_str(&fs::read_to_string(c.root.join("input.toml")).unwrap()).unwrap();
    let stage=input["stages"]["6.epw-coarse"].as_table_mut().unwrap();
    for key in ["nkf","nqf","nkf1","nkf2","nkf3","nqf1","nqf2","nqf3","comparison"] {stage.remove(key);}
    input["stages"].as_table_mut().unwrap().remove("6.epw-comparison");
    if let Some(workflow)=input.get_mut("workflow").and_then(toml::Value::as_table_mut) {workflow.remove("6.epw-comparison");}
    fs::write(c.root.join("input.toml"),toml::to_string_pretty(&input).unwrap()).unwrap();
    success(c.stage_submit("coarse",false));
    success(c.stage_execute());
    let model=fs::read_to_string(c.root.join("run/6.epw-coarse/epw_coarse.in")).unwrap();
    assert!(model.contains("interpolate = .false."));
    assert!(!model.contains("nkf1") && !model.contains("nqf1"));
}
