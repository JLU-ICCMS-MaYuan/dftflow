//! 0076：经公开 CLI 验证自动出图、跳过选项和绘图失败的科学结果隔离。
use super::*;

#[test]
fn confirmed_method_receipts_schedule_finalizer_without_controller_requery() {
    let c = Case::gap_batch(config::Mode::Both, vec![20.], None);
    c.script("sacct", &format!("#!/bin/sh\nprintf 'sacct\\n' >> {}\nprintf 'Slurm accounting storage is disabled\\n' >&2\nexit 1\n",
        shell_quote(c.root.join("controller-queries").to_str().unwrap())));
    c.script("scontrol", &format!("#!/bin/sh\nprintf 'scontrol\\n' >> {}\nprintf 'temporarily unavailable\\n' >&2\nexit 1\n",
        shell_quote(c.root.join("controller-queries").to_str().unwrap())));
    success(c.direct_advance(2, &["--stage", "superconductivity", "-s"], "0076-receipt-only-submit"));
    let (script, _) = c.submitted_finalizer().expect("confirmed sbatch receipts are enough to schedule afterany");
    let body = fs::read_to_string(script).unwrap();
    assert!(body.contains(&format!("--dependency=afterany:{}:{}",c.method_task("iso")["job"],c.method_task("aniso")["job"])));
    assert!(!c.root.join("controller-queries").exists(), "new submissions must use receipts, not query execution state");
}

#[test]
fn queued_methods_without_accounting_database_still_schedule_finalizer() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Both, vec![20.], None);
    c.put("jobcomp.log", "");
    c.script("sacct", &format!(r#"#!/usr/bin/python3
from pathlib import Path
import sys
root=Path({root})
if '--completion' not in sys.argv:
    sys.stderr.write('Slurm accounting storage is disabled\n')
    sys.exit(1)
job=sys.argv[sys.argv.index('-j')+1]
path=root/('job-'+job+'.state')
state=path.read_text().strip() if path.exists() else 'PENDING'
if state in ('COMPLETED','FAILED'):
    if '--format=JobIDRaw,ExitCode' in sys.argv:
        print(job+'|'+('0:0' if state=='COMPLETED' else '17:0')+'|')
    else:
        print(job+'|'+state+'|1|1|')
"#, root=serde_json::to_string(c.root.to_str().unwrap()).unwrap()));
    c.script("scontrol", &format!(r#"#!/usr/bin/python3
from pathlib import Path
import sys
root=Path({root})
if sys.argv[1:3]==['show','config']:
    print('JobCompType = jobcomp/filetxt\nJobCompLoc = '+str(root/'jobcomp.log'))
else:
    assert sys.argv[1:4]==['show','job','-o']
    job=sys.argv[4]
    path=root/('job-'+job+'.state')
    state=path.read_text().strip() if path.exists() else ('RUNNING' if job=='202' else 'PENDING')
    print('JobId='+job+' JobState='+state+' NumNodes='+('1-1' if state=='PENDING' else '1'))
"#, root=serde_json::to_string(c.root.to_str().unwrap()).unwrap()));
    success(c.direct_advance(2, &["--stage", "superconductivity", "-s"], "0076-no-accounting-pending"));
    let (_, final_job) = c.submitted_finalizer().expect("a known queued method must not block finalizer submission");
    let submissions = fs::read(c.root.join("submissions")).unwrap();
    success(c.direct_advance(2, &["--stage", "superconductivity", "-s"], "0076-no-accounting-repeat"));
    assert_eq!(submissions, fs::read(c.root.join("submissions")).unwrap());
    assert_eq!(final_job, c.submitted_finalizer().unwrap().1);
    assert_eq!(c.execute_record(c.method_task("iso")), 0);
    assert_eq!(c.execute_record(c.method_task("aniso")), 0);
    let calls = c.calls();
    success(c.finish_submitted_superconductivity().unwrap());
    assert_eq!(calls, c.calls());
    assert_eq!(logs::read(&c.root.join("run"), Step::Superconductivity).unwrap()
        .get("Stage", "Scientific status"), Some("completed"));
}

fn assert_no_root_superconductivity_figures(work: &std::path::Path) {
    let root = work.join("results/8.epw-superconductivity");
    for name in ["a2f_coupling", "gap_temperature", "gap_aniso_distribution", "gap_aniso_k", "summary"] {
        for format in ["svg", "png", "pdf"] {
            let path = root.join(format!("{name}.{format}"));
            assert!(!path.exists(), "obsolete stage-root figure must not be generated: {}", path.display());
        }
    }
    assert!(!root.join("native.plot.json").exists(), "obsolete plotting package must not be published at the stage root");
}

impl Case {
    pub(super) fn submitted_finalizer(&self) -> Option<(PathBuf, u64)> {
        use epwflow::foundation::{readable_state as logs, stages::Step};
        let work = self.root.join("run");
        let doc = logs::read(&work, Step::Superconductivity).unwrap();
        let script = doc.get("Finalize", "Script")?;
        let jobs = logs::jobs(&work, Step::Superconductivity).unwrap();
        Some((logs::resolve(&work, script), *jobs.get("Finalize")?))
    }
    pub(super) fn finish_submitted_superconductivity(&self) -> Option<Output> {
        let (script, job) = self.submitted_finalizer()?;
        self.put(&format!("job-{job}.state"), "RUNNING");
        let output = self
            .scheduled_command(&script, &self.root.join("run/8.epw-superconductivity"), job)
            .output()
            .unwrap();
        self.put(
            &format!("job-{job}.state"),
            if output.status.success() {
                "COMPLETED"
            } else {
                "FAILED"
            },
        );
        self.put("finalize.stdout", &String::from_utf8_lossy(&output.stdout));
        self.put("finalize.stderr", &String::from_utf8_lossy(&output.stderr));
        Some(output)
    }
}

#[test]
fn submitted_methods_automatically_collect_and_plot_without_second_command() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Both, vec![20., 30.], None);
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "-s"],
        "0076-submit-auto",
    ));
    let work = c.root.join("run");
    let document = logs::read(&work, Step::Superconductivity).unwrap();
    let script = logs::resolve(
        &work,
        document
            .get("Finalize", "Script")
            .expect("one submission must schedule automatic collection and plotting"),
    );
    let jobs = logs::jobs(&work, Step::Superconductivity).unwrap();
    let job = jobs["Finalize"];
    let body = fs::read_to_string(&script).unwrap();
    let iso = c.method_task("iso");
    let aniso = c.method_task("aniso");
    let dependency = format!(
        "#SBATCH --dependency=afterany:{}:{}",
        iso["job"], aniso["job"]
    );
    assert!(body.contains(&dependency), "{body}");
    assert_eq!(c.execute_record(iso), 0);
    assert_eq!(c.execute_record(aniso), 0);
    let calls = c.calls();
    assert_eq!(c.submitted_finalizer().unwrap().1, job);
    success(c.finish_submitted_superconductivity().unwrap());
    assert_eq!(
        calls,
        c.calls(),
        "the finalizer must not execute scientific programs"
    );
    assert_eq!(
        logs::read(&work, Step::Superconductivity)
            .unwrap()
            .get("Stage", "Scientific status"),
        Some("completed")
    );
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    for mode in [config::Mode::Iso, config::Mode::Aniso] {
        let filename = if mode == config::Mode::Iso {
            "iso_gap_vs_T.svg"
        } else {
            "coupling_strength.svg"
        };
        let figure = work
            .join("results/8.epw-superconductivity")
            .join(epwflow::superconductivity::batch::interpolation_params_directory(&cfg))
            .join(epwflow::superconductivity::batch::directory_name(
                &cfg, mode,
            ))
            .join(filename);
        assert!(figure.is_file(), "{}", figure.display());
    }
    assert_no_root_superconductivity_figures(&work);
}

#[test]
fn submitted_single_method_skip_survives_process_and_public_plot_is_science_free() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Iso, vec![20.], None);
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "--skip-plot", "-s"],
        "0076-skip-submit",
    ));
    let submissions = fs::read(c.root.join("submissions")).unwrap();
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "-s"],
        "0076-active-repeat",
    ));
    assert_eq!(submissions, fs::read(c.root.join("submissions")).unwrap());
    let (script, _) = c.submitted_finalizer().unwrap();
    let body = fs::read_to_string(script).unwrap();
    assert!(body.contains("--skip-plot"));
    let iso = c.method_task("iso");
    assert_eq!(body.matches("--dependency=afterany:").count(), 1);
    assert_eq!(c.execute_record(iso.clone()), 0);
    success(c.finish_submitted_superconductivity().unwrap());
    let work = c.root.join("run");
    assert_eq!(
        logs::read(&work, Step::Superconductivity)
            .unwrap()
            .get("Stage", "Scientific status"),
        Some("completed")
    );
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let result = work
        .join("results/8.epw-superconductivity")
        .join(epwflow::superconductivity::batch::interpolation_params_directory(&cfg))
        .join(epwflow::superconductivity::batch::directory_name(
            &cfg,
            config::Mode::Iso,
        ));
    assert!(!result.join("iso_gap_vs_T.svg").exists());
    assert_no_root_superconductivity_figures(&work);
    let scientific = PathBuf::from(iso["directory"].as_str().unwrap()).join("epw.out");
    let hash = store::hash_file(&scientific).unwrap();
    let state = fs::read(logs::path(&work, Step::Superconductivity).unwrap()).unwrap();
    let jobs = fs::read(logs::jobs_path(&work, Step::Superconductivity).unwrap()).unwrap();
    c.script("sbatch", "#!/bin/sh\nexit 92\n");
    fs::remove_file(c.root.join("epw.x")).unwrap();
    fs::remove_file(c.root.join("POSCAR")).unwrap();
    for option in ["--plot", "--plot-only"] {
        success(c.numbered_cli(
            2,
            &["--stage", "superconductivity", option],
            None,
            "0076-explicit-plot",
        ));
        assert!(result.join("iso_gap_vs_T.svg").is_file());
        assert_no_root_superconductivity_figures(&work);
        assert_eq!(hash, store::hash_file(&scientific).unwrap());
        assert_eq!(
            state,
            fs::read(logs::path(&work, Step::Superconductivity).unwrap()).unwrap()
        );
        assert_eq!(
            jobs,
            fs::read(logs::jobs_path(&work, Step::Superconductivity).unwrap()).unwrap()
        );
    }
}

#[test]
fn finalizer_unknown_receipt_never_submits_again() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Both, vec![20.], None);
    c.script("sbatch", &format!("#!/bin/bash\nprintf '%s\\n' \"$*\" >> {p}\nn=$(wc -l < {p})\nif [[ $n == 4 ]]; then printf 'unknown receipt\\n'; exit 0; fi\nprintf '%s\\n' \"$((200+n))\"\n", p=shell_quote(c.root.join("submissions").to_str().unwrap())));
    assert!(!c
        .direct_advance(
            2,
            &["--stage", "superconductivity", "-s"],
            "0076-unknown-finalizer"
        )
        .status
        .success());
    let before = fs::read(c.root.join("submissions")).unwrap();
    assert_eq!(
        logs::read(&c.root.join("run"), Step::Superconductivity)
            .unwrap()
            .get("Finalize", "Status"),
        Some("submission unknown")
    );
    assert!(!c
        .direct_advance(
            2,
            &["--stage", "superconductivity", "--resume", "-s"],
            "0076-unknown-retry"
        )
        .status
        .success());
    assert_eq!(before, fs::read(c.root.join("submissions")).unwrap());
}

#[test]
fn legacy_finished_methods_can_be_collected_without_new_science() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Iso, vec![20.], None);
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "-s"],
        "0076-legacy-submit",
    ));
    assert_eq!(c.execute_record(c.method_task("iso")), 0);
    // 旧安装只有方法作业，没有自动收尾记录。
    for section in ["Finalize", "Stage allocation"] {
        logs::set_job(&c.root.join("run"), Step::Superconductivity, section, None).unwrap();
    }
    logs::update(&c.root.join("run"), Step::Superconductivity, |d| {
        d.remove("Finalize");
        d.remove("Stage allocation");
        Ok(())
    })
    .unwrap();
    let calls = c.calls();
    let submitted = fs::read(c.root.join("submissions")).unwrap();
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "-s"],
        "0076-legacy-collect",
    ));
    assert_eq!(calls, c.calls());
    assert_eq!(submitted, fs::read(c.root.join("submissions")).unwrap());
    assert_eq!(
        logs::read(&c.root.join("run"), Step::Superconductivity)
            .unwrap()
            .get("Stage", "Scientific status"),
        Some("completed")
    );
}

#[test]
fn stale_finalizer_cannot_write_new_batch() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Iso, vec![20.], None);
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "-s"],
        "0076-stale-submit",
    ));
    assert_eq!(c.execute_record(c.method_task("iso")), 0);
    logs::update(&c.root.join("run"), Step::Superconductivity, |d| {
        d.set("Stage", "Batch", "new-request");
        Ok(())
    })
    .unwrap();
    let path = logs::path(&c.root.join("run"), Step::Superconductivity).unwrap();
    let before = fs::read(&path).unwrap();
    let output = c.finish_submitted_superconductivity().unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("stale superconductivity finalizer batch")
    );
    assert_eq!(before, fs::read(path).unwrap());
}

#[test]
fn automatic_plot_failure_retains_science_and_requires_explicit_redraw() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Iso, vec![20.], None);
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "-s"],
        "0076-write-failure-submit",
    ));
    assert_eq!(c.execute_record(c.method_task("iso")), 0);
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let result = c
        .root
        .join("run/results/8.epw-superconductivity")
        .join(epwflow::superconductivity::batch::interpolation_params_directory(&cfg))
        .join(epwflow::superconductivity::batch::directory_name(
            &cfg,
            config::Mode::Iso,
        ));
    fs::create_dir_all(result.parent().unwrap()).unwrap();
    fs::write(&result, "blocked result directory").unwrap();
    let output = c.finish_submitted_superconductivity().unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("Warning: superconductivity plot:"));
    success(output);
    let work = c.root.join("run");
    let doc = logs::read(&work, Step::Superconductivity).unwrap();
    assert_eq!(doc.get("Stage", "Scientific status"), Some("completed"));
    assert_eq!(doc.get("Automatic plotting", "Status"), Some("failed"));
    let automatic = doc.sections["Automatic plotting"].clone();
    let calls = c.calls();
    let submissions = fs::read(c.root.join("submissions")).unwrap();
    fs::remove_file(&result).unwrap();
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "-s"],
        "0076-no-auto-retry",
    ));
    assert!(!result.join("iso_gap_vs_T.svg").exists());
    assert_eq!(
        automatic,
        logs::read(&work, Step::Superconductivity).unwrap().sections["Automatic plotting"]
    );
    assert_eq!(submissions, fs::read(c.root.join("submissions")).unwrap());
    success(c.numbered_cli(
        2,
        &["--stage", "superconductivity", "--plot"],
        None,
        "0076-explicit-retry",
    ));
    assert!(result.join("iso_gap_vs_T.svg").is_file());
    assert_eq!(calls, c.calls());
}

#[test]
fn failed_method_is_collected_and_successful_method_survives_resume() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Both, vec![20., 30.], None);
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "-s"],
        "0076-failed-method-submit",
    ));
    c.put("gap-fault", "no-ending");
    assert_eq!(c.execute_record(c.method_task("iso")), 0);
    fs::remove_file(c.root.join("gap-fault")).unwrap();
    assert_eq!(c.execute_record(c.method_task("aniso")), 0);
    let aniso = c.method_task("aniso");
    let output = PathBuf::from(aniso["directory"].as_str().unwrap()).join("epw.out");
    let hash = store::hash_file(&output).unwrap();
    assert!(!c
        .finish_submitted_superconductivity()
        .unwrap()
        .status
        .success());
    assert_ne!(
        logs::read(&c.root.join("run"), Step::Superconductivity)
            .unwrap()
            .get("Stage", "Scientific status"),
        Some("completed")
    );
    success(c.direct_advance(
        2,
        &["--stage", "superconductivity", "--resume", "-s"],
        "0076-failed-method-resume",
    ));
    assert_eq!(aniso["job"], c.method_task("aniso")["job"]);
    assert_eq!(hash, store::hash_file(&output).unwrap());
    assert_eq!(c.execute_record(c.method_task("iso")), 0);
    success(c.finish_submitted_superconductivity().unwrap());
    assert_eq!(
        logs::read(&c.root.join("run"), Step::Superconductivity)
            .unwrap()
            .get("Stage", "Scientific status"),
        Some("completed")
    );
}

#[test]
fn completed_stage_skips_then_replots_without_repeating_science() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Iso, vec![20., 30.], None);
    c.accounting(Some(777));
    success(c.numbered_cli(
        2,
        &["--stage", "superconductivity", "--skip-plot", "-r"],
        Some(777),
        "0076-skip",
    ));
    let results = c.root.join("run/results/8.epw-superconductivity");
    assert!(find_figure(&results).is_none());
    let calls = c.calls();
    c.accounting(Some(778));
    let output = c.numbered_cli(
        2,
        &["--stage", "superconductivity", "--resume", "-r"],
        Some(778),
        "0076-auto",
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("superconductivity_plots:"));
    success(output);
    assert_eq!(calls, c.calls());
    assert_eq!(
        logs::read(&c.root.join("run"), Step::Superconductivity)
            .unwrap()
            .get("Stage", "Scientific status"),
        Some("completed")
    );
    fn find_figure(dir: &std::path::Path) -> Option<PathBuf> {
        if !dir.is_dir() {
            return None;
        }
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().unwrap() == "iso_gap_vs_T.svg" {
                return Some(path);
            }
            if path.is_dir() {
                if let Some(found) = find_figure(&path) {
                    return Some(found);
                }
            }
        }
        None
    }
    let figure =
        find_figure(&results).expect("automatic CLI hook must render the temperature plot");
    // 在隔离输出路径制造真实写入失败；不替换绘图器，不修改科学输入。
    fs::remove_file(&figure).unwrap();
    fs::create_dir(&figure).unwrap();
    c.accounting(Some(779));
    let output = c.numbered_cli(
        2,
        &["--stage", "superconductivity", "--plot"],
        None,
        "0076-render-failure",
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("Warning: superconductivity plot:"));
    success(output);
    assert_eq!(calls, c.calls());
    assert_eq!(
        logs::read(&c.root.join("run"), Step::Superconductivity)
            .unwrap()
            .get("Stage", "Scientific status"),
        Some("completed")
    );

    // 方法输出目录自身无法创建时，也必须将具体失败原因告知用户。
    let method_results = figure.parent().unwrap();
    fs::remove_dir_all(method_results).unwrap();
    fs::write(method_results, "blocked output directory").unwrap();
    c.accounting(Some(781));
    let output = c.numbered_cli(
        2,
        &["--stage", "superconductivity", "--plot"],
        None,
        "0076-directory-failure",
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Warning: superconductivity plot:"),
        "directory creation failures must be reported: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.status.success());
    assert_eq!(calls, c.calls());
}

#[test]
fn invalid_gap_data_do_not_trigger_automatic_plotting() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Iso, vec![20., 30.], None);
    c.put("gap-fault", "missing");
    c.accounting(Some(780));
    let output = c.numbered_cli(
        2,
        &["--stage", "superconductivity", "-r"],
        Some(780),
        "0076-invalid",
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("superconductivity_plots:"));
    success(output);
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let figure = c
        .root
        .join("run/results/8.epw-superconductivity")
        .join(epwflow::superconductivity::batch::interpolation_params_directory(&cfg))
        .join(epwflow::superconductivity::batch::directory_name(
            &cfg,
            config::Mode::Iso,
        ))
        .join("iso_gap_vs_T.svg");
    assert!(!figure.exists());
    assert_ne!(
        logs::read(&c.root.join("run"), Step::Superconductivity)
            .unwrap()
            .get("Stage", "Scientific status"),
        Some("completed")
    );
}


#[test]
fn method_only_results_check_and_saved_redraw_ignore_obsolete_root_plot_data() {
    use epwflow::foundation::{readable_state as logs, stages::Step};
    let c = Case::gap_batch(config::Mode::Iso, vec![20.], None);
    success(c.direct_advance(2, &["--stage", "superconductivity", "--skip-plot", "-s"], "0076-method-only-submit"));
    assert_eq!(c.execute_record(c.method_task("iso")), 0);
    success(c.finish_submitted_superconductivity().unwrap());
    let work = c.root.join("run");
    let results = work.join("results/8.epw-superconductivity");
    assert_no_root_superconductivity_figures(&work);
    assert_eq!(epwflow::delivery::collect_results(&work, Some(&results)).unwrap(), results);
    assert_no_root_superconductivity_figures(&work);
    fs::create_dir_all(&results).unwrap();
    // 旧绘图数据不能把编号结果路径重新导回根目录绘图器。
    let legacy = results.join("native.plot.json");
    fs::write(&legacy, "obsolete root plot data; not a scientific completion dependency\n").unwrap();
    let state_path = logs::path(&work, Step::Superconductivity).unwrap();
    let calls = c.calls();
    c.script("sbatch", "#!/bin/sh\nexit 92\n");
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    // 归集沿用既有配置解析；只读重绘才要求不依赖结构或科学程序。
    success(c.numbered_cli(2, &["--collect", "--work", work.to_str().unwrap(), "--output", results.to_str().unwrap()], None, "0076-method-only-collect"));
    let state = fs::read(&state_path).unwrap();
    fs::remove_file(c.root.join("epw.x")).unwrap();
    fs::remove_file(c.root.join("POSCAR")).unwrap();
    success(c.numbered_cli(2, &["--results-check", "--results", results.to_str().unwrap(), "--json"], None, "0076-method-only-check"));
    success(c.numbered_cli(2, &["--plot", "--results", results.to_str().unwrap()], None, "0076-method-only-saved-plot"));
    success(c.numbered_cli(2, &["--plot", "--results", work.join("results").to_str().unwrap()], None, "0076-method-only-all-results"));
    assert_eq!(fs::read_to_string(&legacy).unwrap(), "obsolete root plot data; not a scientific completion dependency\n");
    fs::remove_file(&legacy).unwrap();
    assert_no_root_superconductivity_figures(&work);
    // 仅保留第8步结果：不能依靠其他阶段的图参触发全目录重绘。
    for entry in fs::read_dir(work.join("results")).unwrap() {
        let path = entry.unwrap().path();
        if path != results {
            if path.is_dir() { fs::remove_dir_all(path).unwrap(); }
            else { fs::remove_file(path).unwrap(); }
        }
    }
    success(c.numbered_cli(2, &["--plot", "--results", work.join("results").to_str().unwrap()], None, "0076-method-only-all-results-without-legacy"));
    assert_no_root_superconductivity_figures(&work);
    let method = results.join(epwflow::superconductivity::batch::interpolation_params_directory(&cfg))
        .join(epwflow::superconductivity::batch::directory_name(&cfg, config::Mode::Iso));
    assert!(method.join("iso_gap_vs_T.svg").is_file());
    assert_eq!(state, fs::read(&state_path).unwrap());
    assert_eq!(calls, c.calls());
}
