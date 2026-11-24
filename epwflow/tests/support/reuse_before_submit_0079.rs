//! 0079：公开 CLI、sbatch 时序及真实 worker 文件消费回归。
use super::*;
use std::os::unix::fs::MetadataExt;

fn seed_scf() -> Case {
    let c = Case::numbered();
    c.stage_setup();
    let out = c.stage_submit("scf", false);
    assert!(!String::from_utf8_lossy(&out.stdout).contains("reuse:"));
    success(out);
    success(c.stage_execute());
    c
}

fn inspect_at_submit(c: &Case, relative: &str) {
    let original = fs::read_to_string(c.root.join("sbatch")).unwrap();
    c.script("sbatch-original", &original);
    c.script("sbatch", &format!(
        "#!/bin/bash\n[[ -f {} ]] || {{ printf 'input missing before sbatch\\n' >&2; exit 83; }}\nexec {} \"$@\"\n",
        shell_quote(c.root.join("run").join(relative).to_str().unwrap()),
        shell_quote(c.root.join("sbatch-original").to_str().unwrap())));
}

#[test]
fn reuse_0079_nscf_is_prepared_before_sbatch_and_worker_preserves_copy() {
    let c = seed_scf();
    c.put("run/1.qe-scf/out/scf.save/paw.txt", "source metadata");
    let relative = "2.qe-nscf/out/scf.save/data-file-schema.xml";
    inspect_at_submit(&c, relative);
    let out = c.stage_submit("nscf", false);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    success(out);
    assert!(stdout.contains("       1.qe-scf/out/scf.save/data-file-schema.xml"), "{stdout}");
    let path = c.root.join("run").join(relative);
    // 打开的 inode 在删除后重建时仍存活，防止文件系统立即重用 inode。
    let file = fs::File::open(&path).unwrap();
    let inode = file.metadata().unwrap().ino();
    c.put("run/2.qe-nscf/out/scf.save/paw.txt", "prepared copy retained");
    let worker = c.stage_execute();
    assert!(!String::from_utf8_lossy(&worker.stdout).contains("reuse: 1.qe-scf"));
    success(worker);
    assert_eq!(inode, fs::metadata(path).unwrap().ino());
    assert_eq!(fs::read_to_string(c.root.join("run/2.qe-nscf/out/scf.save/paw.txt")).unwrap(), "prepared copy retained");
}

#[test]
fn reuse_0079_phonon_is_prepared_before_sbatch_without_duplicate_static_reuse() {
    let c = seed_scf();
    inspect_at_submit(&c, "4.qe-phonon-nosplit/out/scf.save/data-file-schema.xml");
    let out = c.stage_submit("phonon", false);
    assert!(String::from_utf8_lossy(&out.stdout).contains("reuse: 1.qe-scf"));
    success(out);
    let worker = c.stage_execute();
    assert!(!String::from_utf8_lossy(&worker.stdout).contains("reuse: 1.qe-scf"));
    success(worker);
}

#[test]
fn reuse_0079_path_branches_prepare_actual_copies_and_consume_without_retransfer() {
    let c = path_coupling_0078::case();
    let original = fs::read_to_string(c.root.join("sbatch")).unwrap();
    c.script("sbatch-original", &original);
    c.script("sbatch", &format!(r#"#!/bin/bash
case "$PWD" in
*/qe-g) test -f out/scf.save/data-file-schema.xml && test -f out/scf.save/charge-density.dat || exit 83 ;;
*/epw-g|*/epw-nesting) test -L out/scf.epmatwp && test -L scf.ukk || exit 84 ;;
esac
exec {} "$@"
"#, shell_quote(c.root.join("sbatch-original").to_str().unwrap())));
    let out = c.stage_submit("path-coupling", false);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    success(out);
    assert!(stdout.contains("       1.qe-scf/out/scf.save/charge-density.dat"), "{stdout}");
    let copy = c.root.join("run/9.epw-path-coupling/qe-g/out/scf.save/data-file-schema.xml");
    let open = fs::File::open(&copy).unwrap();
    for role in ["epw-g", "qe-g", "epw-nesting", "finalize"] {
        let worker = path_coupling_0078::execute(&c, role);
        assert!(!String::from_utf8_lossy(&worker.stdout).contains("reuse:"), "{}", String::from_utf8_lossy(&worker.stdout));
        success(worker);
    }
    assert_eq!(open.metadata().unwrap().ino(), fs::metadata(copy).unwrap().ino());
}

#[test]
fn reuse_0079_new_coarse_model_prepares_static_inputs_then_dynamic_children() {
    let c = coarse_parallel_0077::case();
    inspect_at_submit(&c, "6.epw-coarse/out/scf.save/data-file-schema.xml");
    let out = c.stage_submit("coarse", false);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    success(out);
    for source in ["reuse: 2.qe-nscf", "reuse: 4.qe-phonon-nosplit", "       5.epw-wannier/scf.mmn"] {
        assert!(stdout.contains(source), "{stdout}");
    }
    assert!(!stdout.contains("reuse: 6.epw-coarse"), "new model is not an existing source");
    let original = fs::read_to_string(c.root.join("sbatch-original")).unwrap();
    c.script("sbatch-original", &original);
    c.script("sbatch", &format!(r#"#!/bin/bash
case "$PWD" in
*/phonon-band|*/phonon-dos) test -L out/scf.epmatwp && test -f qpoints.dat || exit 84 ;;
esac
exec {} "$@"
"#, shell_quote(c.root.join("sbatch-original").to_str().unwrap())));
    let worker = c.coarse_execute_task("model");
    let stdout = String::from_utf8_lossy(&worker.stdout).into_owned();
    success(worker);
    assert!(!stdout.contains("reuse: 2.qe-nscf"), "{stdout}");
    assert!(stdout.contains("reuse: 6.epw-coarse"), "new model handoff is dynamic: {stdout}");
    assert!(!c.root.join("run/6.epw-coarse/phonon-dos").exists(), "DOS is delivered by stage 7");
    for branch in ["phonon-band"] {
        let dir = c.root.join("run/6.epw-coarse").join(branch);
        let file = fs::File::open(dir.join("qpoints.dat")).unwrap();
        // 换成内容相同的独立文件：重复 link 会拒绝该目标，原生读入仍然有效。
        let ukk = dir.join("scf.ukk");
        let bytes = fs::read(&ukk).unwrap();
        fs::remove_file(&ukk).unwrap(); fs::write(&ukk, bytes).unwrap();
        let worker = c.coarse_execute_task(branch);
        assert!(!String::from_utf8_lossy(&worker.stdout).contains("reuse:"));
        success(worker);
        assert_eq!(file.metadata().unwrap().ino(), fs::metadata(dir.join("qpoints.dat")).unwrap().ino());
    }
    success(c.coarse_execute_task("finalize"));
}

#[test]
fn reuse_0079_preparation_failure_does_not_submit_that_path_branch() {
    let c = path_coupling_0078::case();
    let dir = c.root.join("run/9.epw-path-coupling/qe-g");
    fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(c.root.join("run/1.qe-scf/out"), dir.join("out")).unwrap();
    let source = fs::read(c.root.join("run/1.qe-scf/out/scf.save/charge-density.dat")).unwrap();
    let out = c.stage_submit("path-coupling", false);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("out must be its own directory"));
    let submissions = fs::read_to_string(c.root.join("submissions")).unwrap();
    assert!(!submissions.contains("path-coupling-qe-g.sh"));
    for role in ["epw-g", "epw-nesting", "finalize"] {
        assert!(submissions.contains(&format!("path-coupling-{role}.sh")), "{submissions}");
    }
    success(path_coupling_0078::execute(&c, "epw-g"));
    success(path_coupling_0078::execute(&c, "epw-nesting"));
    assert_eq!(source, fs::read(c.root.join("run/1.qe-scf/out/scf.save/charge-density.dat")).unwrap());
}

#[test]
fn reuse_0079_unknown_receipt_protects_prepared_inputs_and_shared_source() {
    let c = seed_scf();
    c.script("sbatch", "#!/bin/bash\nprintf 'unknown receipt\\n'\n");
    assert!(!c.stage_submit("nscf", false).status.success());
    let path = c.root.join("run/2.qe-nscf/out/scf.save/data-file-schema.xml");
    let open = fs::File::open(&path).unwrap();
    let before = fs::read(&path).unwrap();
    assert!(!c.stage_submit("nscf", true).status.success());
    assert!(!c.stage_submit("scf", true).status.success());
    assert_eq!(open.metadata().unwrap().ino(), fs::metadata(&path).unwrap().ino());
    assert_eq!(before, fs::read(path).unwrap());
}

#[test]
fn reuse_0079_prepare_only_and_public_run_keep_terminal_reuse_and_no_implicit_science() {
    let c = seed_scf();
    let before = c.calls();
    let out = c.numbered_cli(0, &["--stage", "nscf"], None, "0079-prepare-only");
    assert!(String::from_utf8_lossy(&out.stdout).contains("reuse: 1.qe-scf"));
    success(out);
    assert_eq!(before, c.calls());
    let out = c.numbered_cli(0, &["--stage", "nscf", "-r"], Some(299), "0079-public-r");
    assert!(String::from_utf8_lossy(&out.stdout).contains("reuse: 1.qe-scf"));
    success(out);
    let calls = c.calls();
    let out = c.stage_submit("nscf", false);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    success(out);
    assert!(stdout.contains("stage_complete: 2.qe-nscf"), "{stdout}");
    assert!(!stdout.contains("reuse:"), "{stdout}");
    assert_eq!(calls, c.calls());
}

#[test]
fn reuse_0079_electronic_and_wannier_report_static_and_reference_sources_before_submit() {
    let c = seed_scf();
    success(c.stage_submit("nscf", false)); success(c.stage_execute());
    inspect_at_submit(&c, "3.qe-electronic/qe_eband/out/scf.save/data-file-schema.xml");
    let out = c.stage_submit("electronic", false);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    success(out);
    assert!(stdout.contains("reuse: 1.qe-scf") && stdout.contains("reuse: 2.qe-nscf"), "{stdout}");
    let worker = c.stage_execute();
    assert!(!String::from_utf8_lossy(&worker.stdout).contains("reuse:"));
    success(worker);
    // 去掉前一次 sbatch 检查器，改为检查第 5 步的实际目标。
    let original = fs::read_to_string(c.root.join("sbatch-original")).unwrap();
    c.script("sbatch", &original);
    inspect_at_submit(&c, "5.epw-wannier/out/scf.save/data-file-schema.xml");
    let out = c.stage_submit("wannier", false);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    success(out);
    assert!(stdout.contains("reuse: 3.qe-electronic"), "comparison reference: {stdout}");
    assert_eq!(stdout.matches("       2.qe-nscf/out/scf.save/data-file-schema.xml\n").count(), 1);
    let worker = c.stage_execute();
    assert!(!String::from_utf8_lossy(&worker.stdout).contains("reuse:"));
    success(worker);
}

#[test]
fn reuse_0079_dynamic_ph_q_inputs_exist_before_their_sbatch_and_worker_keeps_them() {
    for mode in [config::PhMode::Index, config::PhMode::Coords] {
        let c = Case::numbered(); c.parallel_setup(mode);
        let original = fs::read_to_string(c.root.join("sbatch")).unwrap();
        c.script("sbatch-original", &original);
        c.script("sbatch", &format!(r#"#!/bin/bash
case "$PWD" in
*/init|*/q/q*) test -f out/scf.save/data-file-schema.xml || exit 83 ;;
esac
exec {} "$@"
"#, shell_quote(c.root.join("sbatch-original").to_str().unwrap())));
        let out = c.parallel_submit(false);
        assert!(String::from_utf8_lossy(&out.stdout).contains("reuse: 1.qe-scf"));
        success(out);
        assert!(c.parallel_state().qpoints.is_empty());
        let init = c.parallel_execute("init");
        assert!(!String::from_utf8_lossy(&init.stdout).contains("reuse: 1.qe-scf"));
        success(init);
        let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
        for q in c.parallel_state().qpoints {
            let dir = epwflow::foundation::layout::path(&cfg.work_dir,"ph").join(q.directory);
            c.put(dir.join("out/scf.save/paw.txt").to_str().unwrap(), "prepared q copy");
            let worker = c.parallel_execute(&q.global_index.to_string());
            assert!(!String::from_utf8_lossy(&worker.stdout).contains("reuse:"));
            success(worker);
            assert_eq!(fs::read_to_string(dir.join("out/scf.save/paw.txt")).unwrap(), "prepared q copy");
        }
        success(c.parallel_execute("collect"));
    }
}

#[test]
fn reuse_0079_external_spectrum_reports_actual_path_and_is_linked_before_sbatch() {
    let c = Case::numbered(); c.stage_setup();
    let spectrum = c.root.join("external source.a2f");
    c.put("external source.a2f", "w[meV] a2f and integrated 2*a2f/w for 1 smearing values\n1 0.5 1\n2 1 2\n3 1.5 3\n4 2 4\nIntegrated el-ph coupling\n # 4\nSummed el-ph coupling 4\n");
    c.numbered_change(|cfg| {
        cfg.superconductivity.mode = config::Mode::Iso;
        cfg.superconductivity.task = config::SuperconductivityTask::Gap;
        cfg.superconductivity.gap_temperatures_k = vec![20.,30.];
        cfg.superconductivity.iso = None; cfg.superconductivity.aniso = None;
        cfg.set_native(&["8.epw-superconductivity","iso","epw","INPUTEPW","fila2f"],json!(spectrum)).unwrap();
    });
    let original = fs::read_to_string(c.root.join("sbatch")).unwrap();
    c.script("sbatch-original", &original);
    c.script("sbatch", &format!("#!/bin/bash\ncase \"$PWD\" in */iso-mu*) test -L source.a2f || exit 83 ;; esac\nexec {} \"$@\"\n", shell_quote(c.root.join("sbatch-original").to_str().unwrap())));
    let out = c.numbered_cli(2, &["--stage","superconductivity","-s"],None,"0079-external-spectrum");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned(); success(out);
    assert!(stdout.contains(&format!("       {}\n",spectrum.display())), "{stdout}");
    assert_eq!(stdout.matches(spectrum.to_str().unwrap()).count(),1, "{stdout}");
    assert_eq!(c.execute_record(c.method_task("iso")),0);
    assert!(c.calls().0.is_empty(), "external spectrum must not calculate QE");
}

#[test]
fn reuse_0079_fine_and_matrix_solver_keep_the_existing_early_handoffs() {
    let c = Case::numbered(); c.stage_setup(); reuse_0052_seed_coarse(&c);
    c.numbered_change(|cfg| {
        cfg.superconductivity.mode = config::Mode::Aniso;
        cfg.superconductivity.task = config::SuperconductivityTask::Gap;
        cfg.superconductivity.gap_temperatures_k = vec![20.,30.];
        cfg.superconductivity.iso = None; cfg.superconductivity.aniso = None;
    });
    let original = fs::read_to_string(c.root.join("sbatch")).unwrap();
    c.script("sbatch-original", &original);
    c.script("sbatch", &format!(r#"#!/bin/bash
case "$PWD" in
*/7.epw-fine/*) test -L out/scf.epmatwp || exit 83 ;;
*/8.epw-superconductivity/*) test -L out/scf.ephmat/egnv || exit 84 ;;
esac
exec {} "$@"
"#, shell_quote(c.root.join("sbatch-original").to_str().unwrap())));
    let out = c.numbered_cli(2,&["--stage","fine","--skip-plot","-s"],None,"0079-fine");
    assert!(String::from_utf8_lossy(&out.stdout).contains("reuse: 6.epw-coarse")); success(out);
    success(c.stage_execute());
    let out = c.numbered_cli(2,&["--stage","superconductivity","-s"],None,"0079-aniso");
    assert!(String::from_utf8_lossy(&out.stdout).contains("reuse: 7.epw-fine")); success(out);
    assert_eq!(c.execute_record(c.method_task("aniso")),0);
    assert!(c.calls().0.is_empty());
}

#[test]
fn reuse_0079_path_resume_preserves_successful_branches_and_plot_does_not_calculate() {
    let c = path_coupling_0078::case(); c.put("fail-qe-g", "failure");
    success(c.stage_submit("path-coupling", false));
    success(path_coupling_0078::execute(&c,"epw-g"));
    success(path_coupling_0078::execute(&c,"epw-nesting"));
    assert!(!path_coupling_0078::execute(&c,"qe-g").status.success());
    assert!(!path_coupling_0078::execute(&c,"finalize").status.success());
    let path = c.root.join("run/9.epw-path-coupling/epw-g/epw.out");
    let open = fs::File::open(&path).unwrap(); let bytes = fs::read(&path).unwrap();
    fs::remove_file(c.root.join("fail-qe-g")).unwrap();
    let out = c.stage_submit("path-coupling", true);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned(); success(out);
    assert!(stdout.contains("stage_complete: 9.epw-path-coupling /epw-g"));
    assert!(!stdout.contains("6.epw-coarse/out/scf.epmatwp"), "{stdout}");
    for role in ["qe-g","finalize"] { success(path_coupling_0078::execute(&c,role)); }
    assert_eq!(open.metadata().unwrap().ino(),fs::metadata(&path).unwrap().ino());
    assert_eq!(bytes,fs::read(&path).unwrap());
    let calls = fs::read(c.root.join("path-coupling-calls")).unwrap();
    success(c.numbered_cli(1,&["--stage","path-coupling","--plot"],None,"0079-plot"));
    assert_eq!(calls,fs::read(c.root.join("path-coupling-calls")).unwrap());
}

#[test]
fn reuse_0079_fermi_reference_reports_once_before_submit_and_validation_is_silent() {
    let c = path_coupling_0078::case();
    let target = c.root.join("run/2.qe-nscf/out/scf.save");
    fs::create_dir_all(&target).unwrap();
    fs::copy(c.root.join("run/1.qe-scf/out/scf.save/data-file-schema.xml"), target.join("data-file-schema.xml")).unwrap();
    c.numbered_change(|cfg| cfg.set_native(&["9.epw-path-coupling","workflow","fermi_source"],json!("f2")).unwrap());
    let out = c.stage_submit("path-coupling", false);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned(); success(out);
    assert_eq!(stdout.matches("       2.qe-nscf/out/scf.save/data-file-schema.xml\n").count(),1, "{stdout}");
    for role in ["epw-g","qe-g","epw-nesting","finalize"] {
        let worker = path_coupling_0078::execute(&c,role);
        assert!(!String::from_utf8_lossy(&worker.stdout).contains("reuse:"));
        success(worker);
    }
    let out = c.stage_submit("path-coupling", false);
    assert!(!String::from_utf8_lossy(&out.stdout).contains("reuse:")); success(out);
}

#[test]
fn reuse_0079_queued_model_batch_change_rejects_worker_without_cleaning_inputs() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = path_coupling_0078::case();
    success(c.stage_submit("path-coupling",false));
    let copy = c.root.join("run/9.epw-path-coupling/qe-g/out/scf.save/data-file-schema.xml");
    let open = fs::File::open(&copy).unwrap();
    logs::update(&c.root.join("run"),Step::Coarse,|d| {d.set("Stage","Batch","changed-after-submit");Ok(())}).unwrap();
    let out = path_coupling_0078::execute(&c,"qe-g");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("model changed"));
    assert_eq!(open.metadata().unwrap().ino(),fs::metadata(copy).unwrap().ino());
    assert!(!c.root.join("path-coupling-calls").exists());
}

#[test]
fn reuse_0079_legacy_queued_path_tasks_prepare_inputs_without_marker() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = path_coupling_0078::case();
    success(c.stage_submit("path-coupling", false));
    // 保留原分配身份与配置，模拟升级前已提交、尚未准备 out 的任务。
    for role in ["epw-g", "qe-g", "epw-nesting"] {
        logs::update(&c.root.join("run"), Step::PathCoupling, |doc| {
            doc.sections.get_mut(&format!("Path coupling task · {role}"))
                .unwrap().remove("Inputs prepared");
            Ok(())
        }).unwrap();
        fs::remove_dir_all(c.root.join("run/9.epw-path-coupling").join(role).join("out")).unwrap();
    }
    for role in ["epw-g", "qe-g", "epw-nesting", "finalize"] {
        success(path_coupling_0078::execute(&c, role));
    }
}

#[test]
fn reuse_0079_legacy_queued_ph_init_prepares_inputs_without_marker() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = seed_scf();
    c.parallel_setup(config::PhMode::Index);
    success(c.parallel_submit(false));
    logs::update(&c.root.join("run"), Step::Phonon, |doc| {
        if let Some(task) = doc.sections.get_mut("Phonon task · init") {
            task.remove("Inputs prepared");
        }
        Ok(())
    }).unwrap();
    fs::remove_dir_all(c.root.join("run/4.qe-phonon-index/init/out")).unwrap();
    success(c.parallel_execute("init"));
    for q in c.parallel_state().qpoints {
        logs::update(&c.root.join("run"), Step::Phonon, |doc| {
            doc.sections.get_mut(&format!("Phonon task · {}", q.global_index))
                .unwrap().remove("Inputs prepared");
            Ok(())
        }).unwrap();
        fs::remove_dir_all(c.root.join("run/4.qe-phonon-index/q")
            .join(&q.directory).join("out")).unwrap();
        success(c.parallel_execute(&q.global_index.to_string()));
    }
    success(c.parallel_execute("collect"));
}
