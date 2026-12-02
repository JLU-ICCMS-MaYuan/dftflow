//! 可选 groups 的公开 CLI 回归；复用原分 q 的科学 I/O 与 Slurm 协议替身。
use super::*;
use epwflow::{
    foundation::stages::Step,
    qe_data::{phonon_groups::partition, phonon_state::TaskStatus},
};
fn configure(c: &Case, groups: Value) {
    let mut cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let ph = cfg.phonon_stage();
    cfg.set_native(&[&ph, "workflow", "groups"], groups)
        .unwrap();
    c.put("input.toml", &toml::to_string_pretty(&cfg).unwrap());
}
fn submit(c: &Case, resume: bool) -> Output {
    c.parallel_submit(resume)
}
fn execute(c: &Case, task: &str) -> Output {
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let s = c.parallel_state();
    let (p, job) = match task {
        "init" => (s.init.script, s.init.job_id.unwrap()),
        "collect" => (s.collect.script, s.collect.job_id.unwrap()),
        _ => {
            let i = task
                .strip_prefix("group-")
                .unwrap()
                .parse::<usize>()
                .unwrap()
                - 1;
            let g = &s.groups[i];
            (g.script.clone(), g.job_id.unwrap())
        }
    };
    let p = Step::Phonon.directory(&cfg).join(p);
    let out = c
        .scheduled_command(&p, p.parent().unwrap(), job)
        .output()
        .unwrap();
    c.put(
        &format!("grouped-{task}.stdout"),
        &String::from_utf8_lossy(&out.stdout),
    );
    c.put(
        &format!("grouped-{task}.stderr"),
        &String::from_utf8_lossy(&out.stderr),
    );
    c.put(
        &format!("grouped-{task}.status"),
        &format!("{:?}", out.status),
    );
    c.put(
        &format!("job-{job}.state"),
        if out.status.success() {
            "COMPLETED"
        } else {
            "FAILED"
        },
    );
    out
}
fn count(c: &Case, kind: &str) -> usize {
    c.calls().0.lines().filter(|x| *x == kind).count()
}
fn submissions(c: &Case) -> usize {
    fs::read_to_string(c.root.join("submissions"))
        .unwrap_or_default()
        .lines()
        .count()
}
#[test]
fn phonon_groups_partition_balanced_and_nonempty() {
    assert_eq!(
        partition(&(1..=28).collect::<Vec<_>>(), 4)
            .unwrap()
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>(),
        [7, 7, 7, 7]
    );
    assert_eq!(
        partition(&(1..=26).collect::<Vec<_>>(), 4)
            .unwrap()
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>(),
        [7, 7, 6, 6]
    );
    assert_eq!(partition(&[7, 9], 8).unwrap(), [vec![7], vec![9]]);
    assert!(partition(&[], 4).unwrap().is_empty());
    assert!(partition(&[1], 0).is_err());
}
#[test]
fn phonon_groups_configuration_validation_and_scientific_identity() {
    let c = Case::numbered();
    c.parallel_setup(config::PhMode::Index);
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let key = epwflow::foundation::stages::scientific_key(&cfg, Step::Phonon).unwrap();
    for bad in [json!(0), json!(-1), json!(1.5), json!("4"), json!(true)] {
        let mut trial = cfg.clone();
        let ph = trial.phonon_stage();
        assert!(trial
            .set_native(&[&ph, "workflow", "groups"], bad)
            .and_then(|_| trial.validate())
            .is_err());
    }
    configure(&c, json!(4));
    let grouped = config::Config::load(&c.root.join("input.toml")).unwrap();
    assert_eq!(grouped.phonon_groups().unwrap(), Some(4));
    assert_eq!(
        key,
        epwflow::foundation::stages::scientific_key(&grouped, Step::Phonon).unwrap()
    );
}
#[test]
fn phonon_groups_public_two_groups_use_two_allocations_and_inline_collect() {
    for mode in [config::PhMode::Index, config::PhMode::Coords] {
        let c = Case::numbered();
        c.parallel_setup(mode);
        configure(&c, json!(4));
        success(submit(&c, false));
        assert_eq!(submissions(&c), 1);
        success(execute(&c, "init"));
        let s = c.parallel_state();
        assert_eq!(s.groups.len(), 2);
        assert_eq!(submissions(&c), 2);
        assert_eq!(s.init.job_id, s.groups[0].job_id);
        assert_eq!(s.qpoints[0].status, TaskStatus::Completed);
        assert_eq!(s.collect.status, TaskStatus::Pending);
        let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
        assert!(Step::Phonon.directory(&cfg).join("q/q0002/ph.in").is_file());
        success(execute(&c, "group-2"));
        let done = c.parallel_state();
        assert_eq!(done.collect.status, TaskStatus::Completed);
        assert_eq!(done.collect.job_id, done.groups[1].job_id);
        assert_eq!(submissions(&c), 2);
        assert_eq!(count(&c, "ph"), 3);
        assert_eq!(count(&c, "q2r"), 1);
        assert!(epwflow::qe_data::direct::phonon(&cfg).is_ok());
        success(submit(&c, false));
        assert_eq!(submissions(&c), 2);
    }
}
#[test]
fn phonon_groups_partial_failure_keeps_completed_point_on_retry() {
    let c = Case::numbered();
    c.parallel_setup(config::PhMode::Index);
    configure(&c, json!(1));
    c.script(
        "ph.x",
        &format!(
            r#"#!/bin/bash
if [[ "$PWD" == *q0002 ]] && [[ ! -f {allow} ]]; then exit 17; fi
exec /usr/bin/python3 {fixture} ph "$@"
"#,
            allow = shell_quote(c.root.join("allow-q2").to_str().unwrap()),
            fixture = shell_quote(c.root.join("qe_native_io.py").to_str().unwrap())
        ),
    );
    success(submit(&c, false));
    assert!(!execute(&c, "init").status.success());
    let before = c.parallel_state();
    assert_eq!(before.init.status, TaskStatus::Completed);
    assert_eq!(before.qpoints[0].status, TaskStatus::Completed);
    assert_eq!(before.qpoints[1].status, TaskStatus::Failed);
    let calls = count(&c, "ph");
    c.put("allow-q2", "");
    success(submit(&c, true));
    success(execute(&c, "group-1"));
    assert_eq!(count(&c, "ph"), calls + 1);
    assert_eq!(
        c.parallel_state().qpoints[0].job_id,
        before.qpoints[0].job_id
    );
    assert_eq!(c.parallel_state().collect.status, TaskStatus::Completed);
}
#[test]
fn phonon_groups_collect_failure_retries_without_ph() {
    let c = Case::numbered();
    c.parallel_setup(config::PhMode::Index);
    configure(&c, json!(1));
    c.script("q2r.x", "#!/bin/bash\nexit 17\n");
    success(submit(&c, false));
    assert!(!execute(&c, "init").status.success());
    let s = c.parallel_state();
    assert_eq!(s.groups[0].status, TaskStatus::Completed);
    assert_eq!(s.collect.status, TaskStatus::Failed);
    let calls = count(&c, "ph");
    c.script(
        "q2r.x",
        &format!(
            "#!/bin/sh\nexec /usr/bin/python3 {} q2r \"$@\"\n",
            shell_quote(c.root.join("qe_native_io.py").to_str().unwrap())
        ),
    );
    success(submit(&c, true));
    success(execute(&c, "collect"));
    assert_eq!(count(&c, "ph"), calls);
    assert_eq!(c.parallel_state().collect.status, TaskStatus::Completed);
}
#[test]
fn phonon_groups_unknown_receipt_and_changed_group_count_are_rejected() {
    let c = Case::numbered();
    c.parallel_setup(config::PhMode::Index);
    configure(&c, json!(2));
    c.script("sbatch", "#!/bin/bash\nprintf 'ambiguous\\n'\n");
    assert!(!submit(&c, false).status.success());
    assert!(!submit(&c, true).status.success());
    assert_eq!(c.parallel_state().init.job_id, None);
    configure(&c, json!(3));
    assert!(!submit(&c, true).status.success());
}

#[test]
fn phonon_groups_recover_terminated_owner_lock_without_repeating_q() {
    let c = Case::numbered();
    c.parallel_setup(config::PhMode::Index);
    configure(&c, json!(2));
    success(submit(&c, false));
    success(execute(&c, "init"));
    let before = c.parallel_state();
    let job = before.groups[1].job_id.unwrap();
    c.put(&format!("job-{job}.state"), "CANCELLED");
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let lock = Step::Phonon
        .directory(&cfg)
        .join("phonon-qpoints.json.lock");
    fs::create_dir(&lock).unwrap();
    fs::write(lock.join("owner.json"),serde_json::to_vec(&json!({"host":"fixture","pid":1,"token":"cancelled-group","created_unix":0,"job_id":job})).unwrap()).unwrap();
    let ph = count(&c, "ph");
    success(submit(&c, true));
    assert!(!lock.exists());
    success(execute(&c, "group-2"));
    assert_eq!(count(&c, "ph"), ph + 1);
    assert_eq!(
        c.parallel_state().qpoints[0].job_id,
        before.qpoints[0].job_id
    );
}
#[test]
fn phonon_groups_definite_quota_rejection_retains_accepted_group() {
    let c = Case::numbered();
    c.parallel_setup(config::PhMode::Index);
    configure(&c, json!(2));
    success(submit(&c, false));
    c.script("sbatch","#!/bin/bash\nprintf 'sbatch: error: Batch job submission failed: Job violates accounting/QOS policy (job submit limit)\\n' >&2\nexit 1\n");
    assert!(!execute(&c, "init").status.success());
    let s = c.parallel_state();
    assert_eq!(s.init.status, TaskStatus::Completed);
    assert_eq!(s.qpoints[0].status, TaskStatus::Completed);
    assert_eq!(s.groups[1].status, TaskStatus::Failed);
    assert_eq!(s.groups[1].job_id, None);
    c.script("sbatch",&format!("#!/bin/bash\nprintf '%s\\n' \"$*\" >> {calls}\nn=$(wc -l < {calls})\nprintf '%s\\n' \"$((200+n))\"\n",calls=shell_quote(c.root.join("submissions").to_str().unwrap())));
    success(submit(&c, true));
    success(execute(&c, "group-2"));
    assert_eq!(count(&c, "ph"), 3);
}
#[test]
fn phonon_groups_serial_adoption_is_reentrant_and_keeps_native_sources() {
    let c = Case::numbered();
    c.parallel_setup(config::PhMode::Index);
    success(c.numbered_cli(0, &["--stage", "phonon", "-r"], Some(200), "serial-source"));
    c.put("job-200.state", "COMPLETED");
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let root = Step::Phonon.directory(&cfg);
    assert!(fs::symlink_metadata(root.join("q/q0001")).unwrap().is_dir());
    assert!(!root.join("q/01").exists());
    let original = fs::read(root.join("q/q0001/ph.out")).unwrap();
    let ph = count(&c, "ph");
    configure(&c, json!(4));
    success(submit(&c, true));
    assert_eq!(c.parallel_state().reused_qpoints, vec![1, 2]);
    success(execute(&c, "collect"));
    assert_eq!(count(&c, "ph"), ph);
    assert_eq!(fs::read(root.join("q/q0001/ph.out")).unwrap(), original);
}

#[test]
fn phonon_groups_reject_nosplit_and_unrelated_workflow_sections() {
    let c = Case::numbered();
    let mut cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    let ph = cfg.phonon_stage();
    assert!(cfg
        .set_native(&[&ph, "workflow", "groups"], json!(2))
        .and_then(|_| cfg.validate_native())
        .is_err());
    let mut cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    assert!(cfg
        .set_native(&["3.qe-electronic", "workflow", "groups"], json!(2))
        .and_then(|_| cfg.validate_native())
        .is_err());
}

#[test]
fn phonon_groups_materialize_all_inputs_before_group_submission_and_execution() {
    let c=Case::numbered();c.parallel_setup(config::PhMode::Index);configure(&c,json!(2));
    let cfg=config::Config::load(&c.root.join("input.toml")).unwrap();let root=Step::Phonon.directory(&cfg);
    let first=shell_quote(root.join("q/q0001/ph.in").to_str().unwrap());let second=shell_quote(root.join("q/q0002/ph.in").to_str().unwrap());
    c.script("sbatch",&format!(r#"#!/bin/bash
if [[ "$*" == *groups/* ]]; then test -s {first} && test -s {second} || exit 43; fi
printf '%s\n' "$*" >> {calls}
n=$(wc -l < {calls})
printf '%s\n' "$((200+n))"
"#,calls=shell_quote(c.root.join("submissions").to_str().unwrap())));
    c.script("ph.x",&format!(r#"#!/bin/bash
if [[ "$PWD" == *q0001 ]]; then test -s {first} && test -s {second} || exit 44; fi
exec /usr/bin/python3 {fixture} ph "$@"
"#,fixture=shell_quote(c.root.join("qe_native_io.py").to_str().unwrap())));
    success(submit(&c,false));success(execute(&c,"init"));
    assert_eq!(submissions(&c),2);assert_eq!(c.parallel_state().qpoints[0].status,TaskStatus::Completed);
}

#[test]
fn phonon_groups_cancel_after_last_q_recovers_collect_and_remains_idempotent() {
    let c=Case::numbered();c.parallel_setup(config::PhMode::Index);configure(&c,json!(1));
    success(submit(&c,false));success(execute(&c,"init"));
    let cfg=config::Config::load(&c.root.join("input.toml")).unwrap();
    let path=epwflow::qe_data::phonon_parallel::state_path(&cfg);
    epwflow::qe_data::phonon_state::PhononState::update(&path,|s| {
        s.groups[0].status=TaskStatus::Running;s.collect.status=TaskStatus::Pending;s.collect.job_id=None;Ok(())
    }).unwrap();
    c.put("job-201.state","CANCELLED");let ph=count(&c,"ph");let before=submissions(&c);
    success(submit(&c,true));assert_eq!(c.parallel_state().groups[0].status,TaskStatus::Completed);
    assert_eq!(submissions(&c),before+1);success(execute(&c,"collect"));
    assert_eq!(count(&c,"ph"),ph);success(submit(&c,false));assert_eq!(submissions(&c),before+1);
}

#[test]
fn phonon_groups_independent_workers_overlap_and_collect_once() {
    let c=Case::numbered();c.parallel_setup(config::PhMode::Index);configure(&c,json!(2));
    c.script("ph.x",&format!(r#"#!/usr/bin/python3
import pathlib,subprocess,sys,time
root=pathlib.Path({root})
if pathlib.Path.cwd().name.startswith('q'):
    (root/pathlib.Path.cwd().name).write_text('running')
    until=time.monotonic()+15
    while not all((root/n).exists() for n in ['q0001','q0002']):
        if time.monotonic()>until: sys.exit(17)
        time.sleep(0.02)
sys.exit(subprocess.call(['/usr/bin/python3',str(root/'qe_native_io.py'),'ph',*sys.argv[1:]]))
"#,root=serde_json::to_string(c.root.to_str().unwrap()).unwrap()));
    success(submit(&c,false));
    std::thread::scope(|scope| {
        let first=scope.spawn(||execute(&c,"init"));
        let start=std::time::Instant::now();
        loop {
            if c.parallel_state().groups.get(1).and_then(|g|g.job_id).is_some() {break;}
            assert!(start.elapsed()<std::time::Duration::from_secs(15),"second group was not independently submitted");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let second=scope.spawn(||execute(&c,"group-2"));
        success(first.join().unwrap());success(second.join().unwrap());
    });
    assert_eq!(c.parallel_state().collect.status,TaskStatus::Completed);
    assert_eq!(count(&c,"q2r"),1);assert_eq!(count(&c,"ph"),3);assert_eq!(submissions(&c),2);
}


#[test]
fn split_q_serial_uses_real_canonical_directories_in_both_modes() {
    for mode in [config::PhMode::Index, config::PhMode::Coords] {
        let c = Case::numbered();
        c.parallel_setup(mode);
        success(c.numbered_cli(0, &["--stage", "phonon", "-r"], Some(200), "canonical-serial"));
        let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
        let root = Step::Phonon.directory(&cfg).join("q");
        for name in ["q0001", "q0002"] {
            assert!(fs::symlink_metadata(root.join(name)).unwrap().is_dir());
            assert!(root.join(name).join("ph.out").is_file());
        }
        assert!(!root.join("01").exists());
        assert!(!root.join("02").exists());
    }
}

#[test]
fn split_q_legacy_layout_is_rejected_before_submission_or_science() {
    for linked in [false, true] {
        for execution in ["serial", "independent", "grouped"] {
            let c = Case::numbered();
            c.parallel_setup(config::PhMode::Index);
            if execution == "grouped" { configure(&c, json!(4)); }
            let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
            let root = Step::Phonon.directory(&cfg).join("q");
            // A dangling alias must also fail, even without an old numeric directory.
            if linked {
                fs::create_dir_all(&root).unwrap();
                std::os::unix::fs::symlink("missing", root.join("q0001")).unwrap();
            } else {
                fs::create_dir_all(root.join("01")).unwrap();
                fs::write(root.join("01/science-sentinel"), "keep").unwrap();
            }
            let before = count(&c, "ph");
            let jobs = submissions(&c);
            let result = if execution == "serial" {
                c.numbered_cli(0, &["--stage", "phonon", "-r", "--resume"], Some(200), "legacy-refusal")
            } else { submit(&c, true) };
            assert!(!result.status.success());
            assert!(String::from_utf8_lossy(&result.stderr).contains("normalize split-q"), "{}", String::from_utf8_lossy(&result.stderr));
            assert_eq!(count(&c, "ph"), before);
            assert_eq!(submissions(&c), jobs);
            if linked {
                assert!(fs::symlink_metadata(root.join("q0001")).unwrap().file_type().is_symlink());
            } else {
                assert_eq!(fs::read_to_string(root.join("01/science-sentinel")).unwrap(), "keep");
                assert!(!root.join("q0001").exists());
            }
        }
    }
}
