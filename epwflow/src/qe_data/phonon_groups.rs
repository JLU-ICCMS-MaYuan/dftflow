//! 可选的固定 q 分组：初始化复用第一组分配，最后一组原子领取归集。
use super::{
    phonon, phonon_parallel as parallel,
    phonon_state::{GroupState, PhononState, TaskStatus},
    qe_config::QeSettings,
};
use crate::foundation::{
    config::Config,
    native_jobs, parallelism, readable_state as log, slurm,
    stages::{self, Step},
    store,
};
use anyhow::{ensure, Context, Result};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub fn partition(points: &[usize], requested: usize) -> Result<Vec<Vec<usize>>> {
    ensure!(
        requested > 0,
        "configuration: groups must be a positive integer"
    );
    if points.is_empty() {
        return Ok(Vec::new());
    }
    let count = requested.min(points.len());
    let mut offset = 0;
    Ok((0..count)
        .map(|i| {
            let size = points.len() / count + usize::from(i < points.len() % count);
            let group = points[offset..offset + size].to_vec();
            offset += size;
            group
        })
        .collect())
}
fn path(cfg: &Config) -> PathBuf {
    parallel::state_path(cfg)
}
fn active(status: TaskStatus) -> bool {
    matches!(status, TaskStatus::Submitted | TaskStatus::Running)
}
fn group_index(task: &str) -> Result<usize> {
    let i: usize = task
        .strip_prefix("group-")
        .context("configuration: invalid phonon group task")?
        .parse()?;
    ensure!(i > 0, "configuration: group number must be positive");
    Ok(i - 1)
}
fn state_task<'a>(
    s: &'a mut PhononState,
    task: &str,
) -> Result<(&'a mut TaskStatus, &'a mut Option<u64>)> {
    match task {
        "init" => Ok((&mut s.init.status, &mut s.init.job_id)),
        "collect" => Ok((&mut s.collect.status, &mut s.collect.job_id)),
        _ => {
            let g = s
                .groups
                .get_mut(group_index(task)?)
                .context("data_invalid: missing phonon group")?;
            Ok((&mut g.status, &mut g.job_id))
        }
    }
}
fn record(cfg: &Config, task: &str) -> Result<()> {
    let mut s = PhononState::load(&path(cfg))?;
    let (status, job) = state_task(&mut s, task)?;
    let label = format!("Phonon task · {task}");
    log::set_job(&cfg.work_dir, Step::Phonon, &label, *job)?;
    log::update(&cfg.work_dir, Step::Phonon, |d| {
        d.set(
            &label,
            "Status",
            if *status == TaskStatus::Submitted && job.is_none() {
                "submission unknown"
            } else {
                status.as_str()
            },
        );
        Ok(())
    })
}
fn bind(s: &mut PhononState, task: &str, job: u64, running: bool) -> Result<()> {
    let (status, bound) = state_task(s, task)?;
    ensure!(
        *status == TaskStatus::Submitted && bound.is_none_or(|j| j == job),
        "input_conflict: grouped task receipt mismatch or replay"
    );
    *bound = Some(job);
    if running {
        *status = TaskStatus::Running;
    }
    if task.starts_with("group-") {
        let g = &mut s.groups[group_index(task)?];
        if !g.attempts.contains(&job) {
            g.attempts.push(job);
        }
    }
    Ok(())
}
fn script(cfg: &Config, version: &Path, batch: &str, task: &str) -> Result<PathBuf> {
    let rel = match task {
        "init" => PathBuf::from("init/ph_init.sh"),
        "collect" => PathBuf::from("collect/collect.sh"),
        _ => PathBuf::from(format!("groups/g{:04}/group.sh", group_index(task)? + 1)),
    };
    let p = Step::Phonon.directory(cfg).join(rel);
    parallel::script(cfg, version, batch, task, &p)?;
    Ok(p)
}
fn definite_rejection(error: &str) -> bool {
    [
        "AssocMaxSubmitJobLimit",
        "QOSMaxSubmitJobPerUserLimit",
        "Job violates accounting/QOS policy",
        "Invalid partition name",
        "invalid partition specified",
        "Invalid account or account/partition combination",
    ]
    .iter()
    .any(|s| error.contains(s))
}
fn submit(cfg: &Config, version: &Path, batch: &str, task: &str) -> Result<u64> {
    let script = script(cfg, version, batch, task)?;
    PhononState::update(&path(cfg), |s| {
        let (status, job) = state_task(s, task)?;
        ensure!(
            matches!(*status, TaskStatus::Pending | TaskStatus::Failed),
            "scheduler_unknown: grouped task already active or complete"
        );
        *status = TaskStatus::Submitted;
        *job = None;
        Ok(())
    })?;
    record(cfg, task)?;
    let out = Command::new("sbatch")
        .arg("--parsable")
        .arg(&script)
        .current_dir(script.parent().unwrap())
        .output()
        .context(
            "scheduler_unknown: grouped sbatch could not be invoked; inspect Slurm before retrying",
        )?;
    if !out.status.success() {
        let error = String::from_utf8_lossy(&out.stderr);
        let rejected = out.stdout.is_empty() && definite_rejection(&error);
        if rejected {
            PhononState::update(&path(cfg), |s| {
                let (status, job) = state_task(s, task)?;
                ensure!(
                    *status == TaskStatus::Submitted && job.is_none(),
                    "scheduler_unknown: unexpected receipt after rejection"
                );
                *status = TaskStatus::Failed;
                Ok(())
            })?;
            record(cfg, task)?;
            anyhow::bail!("scheduler_rejected: grouped sbatch was not accepted; use --resume after resolving the quota; frozen launch changes require a new workspace: {error}");
        }
        anyhow::bail!("scheduler_unknown: grouped sbatch failed; receipt unknown: {error}");
    }
    let receipt = slurm::parse_job_id(String::from_utf8_lossy(&out.stdout).trim())?;
    ensure!(
        receipt.cluster.is_none(),
        "scheduler_unknown: cross-cluster grouped jobs unsupported"
    );
    PhononState::update(&path(cfg), |s| {
        // A very short job may have completed before the submit process receives stdout.
        let (_, bound) = state_task(s, task)?;
        ensure!(
            bound.is_none_or(|j| j == receipt.job_id),
            "scheduler_unknown: grouped job changed before receipt"
        );
        *bound = Some(receipt.job_id);
        if task.starts_with("group-") {
            let g = &mut s.groups[group_index(task)?];
            if !g.attempts.contains(&receipt.job_id) {
                g.attempts.push(receipt.job_id);
            }
        }
        Ok(())
    })?;
    record(cfg, task)?;
    println!("phonon task: {task}; job_id: {}", receipt.job_id);
    Ok(receipt.job_id)
}
fn verify(cfg: &Config) -> Result<(String, PathBuf)> {
    let result = parallel::verify_config(cfg)?;
    let s = PhononState::load(&path(cfg))?;
    ensure!(
        s.group_count == cfg.phonon_groups()?,
        "input_conflict: groups changed within a frozen phonon batch"
    );
    Ok(result)
}
fn make_groups(s: &mut PhononState) -> Result<()> {
    if !s.groups.is_empty() {
        return Ok(());
    }
    let pending = s
        .qpoints
        .iter()
        .filter(|q| q.status != TaskStatus::Completed)
        .map(|q| q.global_index)
        .collect::<Vec<_>>();
    s.groups = partition(
        &pending,
        s.group_count.context("data_invalid: missing groups")?,
    )?
    .into_iter()
    .enumerate()
    .map(|(i, qpoints)| GroupState {
        id: i + 1,
        qpoints,
        status: TaskStatus::Pending,
        job_id: None,
        attempts: Vec::new(),
        script: format!("groups/g{:04}/group.sh", i + 1).into(),
    })
    .collect();
    Ok(())
}
fn prepare_points(cfg: &Config) -> Result<()> {
    let qe = QeSettings::from_config(cfg)?;
    let points = phonon::initialized_points(&qe, &cfg.work_dir)?;
    let s = PhononState::load(&path(cfg))?;
    // All pending q inputs are materialized before the first group is submitted.
    for p in points {
        let q = &s.qpoints[p.global_index - 1];
        if q.status == TaskStatus::Completed || active(q.status) {
            continue;
        }
        let dir = Step::Phonon.directory(cfg).join("q").join(&p.directory);
        ensure!(
            !dir.is_symlink(),
            "data_invalid: unfinished q directory is a symlink; refusing to clear source data"
        );
        parallel::prepare_ph(cfg, &dir, Some(p.global_index), false)?;
        let input = qe.phonon_q_input(
            dir.join("out").to_str().unwrap(),
            &cfg.phonon.mode,
            Some(&p),
            p.global_index,
        )?;
        store::atomic_bytes(&dir.join("ph.in"), input.as_bytes())?;
    }
    Ok(())
}

/// Explicit --resume can adopt validated points from the stopped sequential -r path.
fn adopt_serial(cfg: &Config, state: &mut PhononState, resume: bool) -> Result<()> {
    let root = Step::Phonon.directory(cfg);
    if !root
        .join("init")
        .join(format!("{}.dyn0", cfg.qe.prefix))
        .exists()
    {
        return Ok(());
    }
    ensure!(resume,"input_conflict: existing sequential phonon outputs require explicit --resume for grouped adoption");
    let doc = log::read(&cfg.work_dir, Step::Phonon)?;
    let oldpath = log::resolve(
        &cfg.work_dir,
        doc.get("Stage", "Calculation configuration")
            .context("data_invalid: sequential source configuration missing")?,
    );
    let old = log::load_config(&oldpath)?;
    ensure!(
        stages::scientific_key(&old, Step::Phonon)? == stages::scientific_key(cfg, Step::Phonon)?,
        "input_conflict: sequential phonon scientific configuration differs"
    );
    let tasks = native_jobs::tasks(cfg)?;
    let init_dir = root.join("init");
    let init = tasks
        .iter()
        .find(|t| t.directory == init_dir && t.stem == "ph_init" && t.state == "validated")
        .context("data_invalid: validated native init receipt missing")?;
    let init_job = init
        .job
        .context("data_invalid: native init job receipt missing")?;
    ensure!(
        parallel::observe(init_job)?.terminal,
        "scheduler_unknown: sequential source job still active"
    );
    let qe = QeSettings::from_config(cfg)?;
    qf_io::qe_completion::checked_log(&init_dir.join("ph_init.out"), false)?;
    let points = phonon::initialized_points(&qe, &cfg.work_dir)?;
    for p in points {
        let mut q = super::phonon_state::QPointState {
            global_index: p.global_index,
            directory: p.directory.clone(),
            crystal: p.crystal,
            local_index: p.local_index,
            status: TaskStatus::Pending,
            job_id: None,
            script: format!("q/{}/ph.sh", p.directory).into(),
        };
        let legacy = root.join("q").join(format!("{:02}", p.global_index));
        let canonical = root.join("q").join(&p.directory);
        let source = if canonical.is_dir() {
            canonical.clone()
        } else {
            legacy.clone()
        };
        let source_real = source.canonicalize().ok();
        let matching = tasks
            .iter()
            .filter(|t| {
                t.stem == "ph"
                    && t.state == "validated"
                    && source_real.is_some()
                    && t.directory.canonicalize().ok() == source_real
            })
            .collect::<Vec<_>>();
        ensure!(
            matching.len() <= 1,
            "data_invalid: ambiguous sequential q receipts"
        );
        if let Some(t) = matching.first() {
            let source = source_real.as_ref().unwrap();
            ensure!(
                source.parent() == Some(root.join("q").as_path()),
                "data_invalid: sequential q source escaped workspace"
            );
            let job = t.job.context("data_invalid: source q job missing")?;
            ensure!(
                parallel::observe(job)?.terminal,
                "scheduler_unknown: source q allocation active"
            );
            let mut original = p.clone();
            original.directory = source.file_name().unwrap().to_string_lossy().into_owned();
            phonon::completed_response(&qe, &cfg.work_dir, &original)?;
            if !canonical.exists() {
                std::os::unix::fs::symlink(legacy.file_name().unwrap(), &canonical)?;
            }
            q.status = TaskStatus::Completed;
            q.job_id = Some(job);
            state.reused_qpoints.push(p.global_index);
        }
        state.qpoints.push(q);
    }
    state.init.status = TaskStatus::Completed;
    state.init.job_id = Some(init_job);
    make_groups(state)?;
    println!(
        "grouped adoption: {} validated q points reused",
        state.reused_qpoints.len()
    );
    Ok(())
}

pub fn prepare(cfg: &Config, config: &Path, resume: bool, submit_jobs: bool) -> Result<()> {
    let _operation = log::DirectoryGuard::acquire(&cfg.work_dir)?;
    let root = Step::Phonon.directory(cfg);
    let _submission = log::DirectoryGuard::acquire(&root)?;
    crate::foundation::run_state::ready(&cfg.work_dir)?;
    crate::foundation::workspace::check_active(cfg, None)?;
    parallelism::preflight(cfg, Step::Phonon, false)?;
    let groups = cfg
        .phonon_groups()?
        .context("configuration: groups missing")?;
    let statefile = path(cfg);
    let (batch, version) = if statefile.exists() {
        verify(cfg)?
    } else {
        ensure!(
            log::read(&cfg.work_dir, Step::Phonon)?
                .get("Parallel phonon", "Batch")
                .is_none(),
            "data_invalid: phonon state missing; refusing reconstruction"
        );
        let mut s = PhononState::new_grouped(&log::mode(cfg), groups)?;
        adopt_serial(cfg, &mut s, resume)?;
        let batch = store::token();
        let version = log::backup_config(config)?;
        s.create(&statefile)?;
        log::update(&cfg.work_dir, Step::Phonon, |d| {
            d.set("Parallel phonon", "Batch", &batch);
            d.set(
                "Parallel phonon",
                "Configuration",
                log::relative(&cfg.work_dir, &version),
            );
            d.set("Stage", "Batch", &batch);
            d.set(
                "Stage",
                "Calculation configuration",
                log::relative(&cfg.work_dir, &version),
            );
            d.set("Stage", "Status", "prepared");
            Ok(())
        })?;
        (batch, version)
    };
    if resume {
        parallel::recover_state_lock(cfg)?;
    }
    let s = reconcile(cfg)?;
    ensure!(
        !s.groups.iter().any(|g| active(g.status))
            && !active(s.init.status)
            && !active(s.collect.status),
        "scheduler_unknown: grouped phonon jobs active or receipt unknown"
    );
    if !submit_jobs {
        script(cfg, &version, &batch, "init")?;
        println!("grouped phonon scripts prepared; not submitted");
        return Ok(());
    }
    crate::foundation::reuse_files::check_inputs(cfg, Step::Phonon)?;
    ensure!(
        resume
            || (s.init.status != TaskStatus::Failed
                && s.collect.status != TaskStatus::Failed
                && !s.groups.iter().any(|g| g.status == TaskStatus::Failed)),
        "execution_failed: grouped phonon failed; use --resume -s"
    );
    if s.init.status != TaskStatus::Completed {
        parallel::prepare_ph(cfg, &root.join("init"), None, true)?;
        submit(cfg, &version, &batch, "init")?;
        return Ok(());
    }
    if s.qpoints.iter().all(|q| q.status == TaskStatus::Completed) {
        if s.collect.status != TaskStatus::Completed {
            submit(cfg, &version, &batch, "collect")?;
        }
        return Ok(());
    }
    prepare_points(cfg)?;
    for g in &s.groups {
        if matches!(g.status, TaskStatus::Pending | TaskStatus::Failed) {
            submit(cfg, &version, &batch, &format!("group-{}", g.id))?;
        }
    }
    Ok(())
}

fn mark_terminated(s: &mut PhononState, task: &str, job: u64) -> Result<()> {
    let (now, bound) = state_task(s, task)?;
    if !active(*now) || *bound != Some(job) {
        return Ok(());
    }
    *now = TaskStatus::Failed;
    if task.starts_with("group-") {
        let points = s.groups[group_index(task)?].qpoints.clone();
        if points.iter().all(|&i|s.qpoints[i-1].status==TaskStatus::Completed) {
            s.groups[group_index(task)?].status=TaskStatus::Completed;
            return Ok(());
        }
        for i in points {
            let q = &mut s.qpoints[i - 1];
            if q.status != TaskStatus::Completed && q.job_id.is_none_or(|j| j == job) {
                q.status = TaskStatus::Failed;
            }
        }
    }
    Ok(())
}

pub fn reconcile(cfg: &Config) -> Result<PhononState> {
    let snapshot = PhononState::load(&path(cfg))?;
    let mut items = vec![
        (
            "init".to_owned(),
            snapshot.init.status,
            snapshot.init.job_id,
        ),
        (
            "collect".to_owned(),
            snapshot.collect.status,
            snapshot.collect.job_id,
        ),
    ];
    items.extend(
        snapshot
            .groups
            .iter()
            .map(|g| (format!("group-{}", g.id), g.status, g.job_id)),
    );
    for (task, status, job) in items {
        if !active(status) {
            continue;
        }
        let job = job.context(
            "scheduler_unknown: grouped submission receipt missing; inspect Slurm before recovery",
        )?;
        let observed = parallel::observe(job)?;
        if observed.terminal {
            PhononState::update(&path(cfg), |s| mark_terminated(s, &task, job))?;
            record(cfg, &task)?;
        }
    }
    PhononState::load(&path(cfg))
}

fn native<T>(cfg: &Config, generation: &str, run: impl FnOnce() -> Result<T>) -> Result<T> {
    let result = native_jobs::scoped_allocated(cfg, generation, true, run);
    match result {
        Ok(value) => {
            native_jobs::accept(cfg, generation)?;
            Ok(value)
        }
        Err(e) => {
            native_jobs::reject(cfg, generation)?;
            Err(e)
        }
    }
}
fn collect(cfg: &Config, batch: &str, job: u64) -> Result<()> {
    let generation = format!("{batch}-groups-collect-{job}");
    let result = native(cfg, &generation, || {
        let qe = QeSettings::from_config(cfg)?;
        super::scheduler::collect_parallel(cfg, &qe)?;
        crate::foundation::workspace_science::run(cfg, Step::Phonon)?;
        stages::finish(cfg, Step::Phonon)?;
        crate::foundation::workspace_science::refresh_post(cfg, Step::Phonon)
    });
    PhononState::update(&path(cfg), |s| {
        ensure!(
            s.collect.job_id == Some(job),
            "input_conflict: collector owner changed"
        );
        s.collect.status = if result.is_ok() {
            TaskStatus::Completed
        } else {
            TaskStatus::Failed
        };
        Ok(())
    })?;
    record(cfg, "collect")?;
    result
}
fn finish_group(cfg: &Config, id: usize, job: u64) -> Result<bool> {
    PhononState::update(&path(cfg), |s| {
        let g = &mut s.groups[id - 1];
        ensure!(g.job_id == Some(job), "input_conflict: group owner changed");
        ensure!(
            g.qpoints
                .iter()
                .all(|&i| s.qpoints[i - 1].status == TaskStatus::Completed),
            "data_invalid: unfinished group"
        );
        g.status = TaskStatus::Completed;
        Ok(s.claim_collect(job))
    })
}
fn run_group(cfg: &Config, batch: &str, id: usize, job: u64) -> Result<()> {
    let points = phonon::initialized_points(&QeSettings::from_config(cfg)?, &cfg.work_dir)?;
    let members = PhononState::load(&path(cfg))?.groups[id - 1]
        .qpoints
        .clone();
    for index in members {
        if PhononState::load(&path(cfg))?.qpoints[index - 1].status == TaskStatus::Completed {
            continue;
        }
        PhononState::update(&path(cfg), |s| {
            ensure!(
                s.groups[id - 1].job_id == Some(job)
                    && s.groups[id - 1].status == TaskStatus::Running,
                "input_conflict: inactive group"
            );
            let q = &mut s.qpoints[index - 1];
            ensure!(!active(q.status), "input_conflict: q already active");
            q.status = TaskStatus::Running;
            q.job_id = Some(job);
            Ok(())
        })?;
        let q = &points[index - 1];
        let dir = Step::Phonon.directory(cfg).join("q").join(&q.directory);
        let _prepared = crate::foundation::reuse_prepare::Consume::enter(vec![dir]);
        let generation = format!("{batch}-group-{id}-{job}-q{index}");
        let result = native(cfg, &generation, || {
            phonon::run_q(
                &QeSettings::from_config(cfg)?,
                &cfg.work_dir,
                &cfg.programs.launcher,
                crate::foundation::stage::Backend::Local,
                q,
                index,
            )
        });
        PhononState::update(&path(cfg), |s| {
            let q = &mut s.qpoints[index - 1];
            ensure!(q.job_id == Some(job), "input_conflict: q owner changed");
            q.status = if result.is_ok() {
                TaskStatus::Completed
            } else {
                TaskStatus::Failed
            };
            if result.is_err() {
                s.groups[id - 1].status = TaskStatus::Failed;
            }
            Ok(())
        })?;
        parallel::record_task(cfg, &index.to_string())?;
        if let Err(e) = result {
            record(cfg, &format!("group-{id}"))?;
            return Err(e);
        }
    }
    let collector = finish_group(cfg, id, job)?;
    record(cfg, &format!("group-{id}"))?;
    if collector {
        record(cfg, "collect")?;
        collect(cfg, batch, job)?;
    }
    Ok(())
}

pub fn allocated(config: &Path, task: &str, id: &str) -> Result<()> {
    let cfg = log::load_config(config)?;
    let (batch, version) = verify(&cfg)?;
    ensure!(
        id == batch && config.canonicalize()? == version.canonicalize()?,
        "input_conflict: stale grouped script"
    );
    let _config = log::ExecutionConfig::enter(&cfg.work_dir, &version);
    let job: u64 = std::env::var("SLURM_JOB_ID")
        .context("allocation: grouped task requires Slurm")?
        .parse()?;
    let a = slurm::running_allocation(job)?;
    ensure!(
        !a.terminal && a.state == "RUNNING",
        "allocation: grouped task not running"
    );
    parallelism::preflight(&cfg, Step::Phonon, true)?;
    PhononState::update(&path(&cfg), |s| bind(s, task, job, true))?;
    record(&cfg, task)?;
    log::update(&cfg.work_dir, Step::Phonon, |d| {
        d.set("Stage", "Status", "advancing");
        Ok(())
    })?;
    if task == "collect" {
        return collect(&cfg, &batch, job);
    }
    if task != "init" {
        return run_group(&cfg, &batch, group_index(task)? + 1, job);
    }
    let generation = format!("{batch}-group-init-{job}");
    let dir = Step::Phonon.directory(&cfg).join("init");
    let _prepared = crate::foundation::reuse_prepare::Consume::enter(vec![dir]);
    let initialized = native(&cfg, &generation, || {
        phonon::run_init(
            &QeSettings::from_config(&cfg)?,
            &cfg.work_dir,
            &cfg.programs.launcher,
            crate::foundation::stage::Backend::Local,
        )
    });
    if let Err(e) = initialized {
        PhononState::update(&path(&cfg), |s| {
            s.init.status = TaskStatus::Failed;
            Ok(())
        })?;
        record(&cfg, "init")?;
        return Err(e);
    }
    let _submission = log::DirectoryGuard::acquire(&Step::Phonon.directory(&cfg))?;
    script(&cfg, &version, &batch, "init")?;
    parallel::register_points(&cfg, &QeSettings::from_config(&cfg)?)?;
    PhononState::update(&path(&cfg), |s| {
        s.init.status = TaskStatus::Completed;
        make_groups(s)
    })?;
    record(&cfg, "init")?;
    prepare_points(&cfg)?;
    let count = PhononState::load(&path(&cfg))?.groups.len();
    ensure!(
        count > 0,
        "data_invalid: fresh initialization yielded no grouped work"
    );
    PhononState::update(&path(&cfg), |s| {
        let g = &mut s.groups[0];
        g.status = TaskStatus::Running;
        g.job_id = Some(job);
        g.attempts.push(job);
        Ok(())
    })?;
    record(&cfg, "group-1")?;
    // All q inputs already exist. Initial allocation is group 1, so only G-1 sbatch calls.
    for id in 1..=count {
        script(&cfg, &version, &batch, &format!("group-{id}"))?;
    }
    let submission: Result<()> = (|| {
        for id in 2..=count {
            submit(&cfg, &version, &batch, &format!("group-{id}"))?;
        }
        Ok(())
    })();
    drop(_submission);
    // Even if a later submission is rejected, finish our accepted group's scientific work.
    run_group(&cfg, &batch, 1, job)?;
    submission
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use crate::qe_data::phonon_state::QPointState;
    #[test]
    fn phonon_groups_stale_observation_cannot_fail_new_attempt() {
        let mut s = PhononState::new_grouped("index", 1).unwrap();
        s.init.status = TaskStatus::Completed;
        s.init.job_id = Some(1);
        for n in 1..=2 {
            s.qpoints.push(QPointState {
                global_index: n,
                directory: format!("q{n:04}"),
                crystal: [0.; 3],
                local_index: n,
                status: if n == 1 {
                    TaskStatus::Completed
                } else {
                    TaskStatus::Running
                },
                job_id: Some(if n == 1 { 11 } else { 22 }),
                script: format!("q/q{n:04}/ph.sh").into(),
            });
        }
        s.groups.push(GroupState {
            id: 1,
            qpoints: vec![1, 2],
            status: TaskStatus::Running,
            job_id: Some(22),
            attempts: vec![11, 22],
            script: "groups/g0001/group.sh".into(),
        });
        s.validate().unwrap();
        mark_terminated(&mut s, "group-1", 11).unwrap();
        assert_eq!(s.groups[0].status, TaskStatus::Running);
        assert_eq!(s.qpoints[1].status, TaskStatus::Running);
        mark_terminated(&mut s, "group-1", 22).unwrap();
        assert_eq!(s.groups[0].status, TaskStatus::Failed);
        assert_eq!(s.qpoints[0].status, TaskStatus::Completed);
        assert_eq!(s.qpoints[1].status, TaskStatus::Failed);
        s.validate().unwrap();
    }
    #[test]
    fn phonon_groups_connection_loss_is_not_a_definite_rejection() {
        assert!(definite_rejection(
            "Batch job submission failed: Job violates accounting/QOS policy (job submit limit)"
        ));
        assert!(!definite_rejection(
            "Batch job submission failed: Unable to contact slurm controller (connect failure)"
        ));
        assert!(!definite_rejection(
            "Socket timed out on send/recv operation"
        ));
    }
}
