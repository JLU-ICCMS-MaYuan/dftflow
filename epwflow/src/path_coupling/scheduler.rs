//! 按配置选择独立科学分支与 afterany 收尾，复用第六步回执、锁和原生执行边界。
use super::{collect, inputs, plot, request};
use crate::foundation::{
    coarse_parallel, config::Config, native_jobs, readable_state as log, slurm, stages::Step,
    store, workspace,
};
use anyhow::{ensure, Context, Result};
use std::{fs, path::Path};
const STEP: Step = Step::PathCoupling;
const ROLES: [&str; 4] = ["epw-g", "qe-g", "epw-nesting", "finalize"];
pub fn label(role: &str) -> String {
    format!("Path coupling task · {role}")
}

pub(crate) fn check_active(cfg: &Config, own: Option<&str>) -> Result<()> {
    // 配置删除不能解除旧活动任务对模型的保护。
    coarse_parallel::check_branch_activity(cfg, STEP, &ROLES, "Path coupling task", own)
}
fn model_batch(cfg: &Config) -> Result<String> {
    let doc = log::read(&cfg.work_dir, Step::Coarse)?;
    ensure!(doc.get("Stage", "Scientific status") == Some("completed"), "required: stage 9 needs an existing completed stage 6 model; no upstream calculation was started");
    Ok(doc.get("Stage", "Batch").unwrap_or("existing").to_owned())
}
fn ready(cfg: &Config, role: &str) -> Result<bool> {
    let doc = log::read(&cfg.work_dir, STEP)?;
    if !matches!(
        doc.get(&label(role), "Status"),
        Some("completed" | "validation failed" | "exited; validation pending")
    ) {
        return Ok(false);
    }
    if doc.get(&label(role), "Model batch") != Some(model_batch(cfg)?.as_str()) {
        return Ok(false);
    }
    // 不把核验失败视为必须重跑科学：先尝试重新核验相同原生日志。
    match collect::read(cfg, role) {
        Ok(_) => {
            if doc.get(&label(role), "Status") != Some("completed") {
                log::update(&cfg.work_dir, STEP, |d| {
                    d.set(&label(role), "Status", "completed");
                    d.set(&label(role), "Validation status", "completed");
                    if let Some(fields) = d.sections.get_mut(&label(role)) {
                        fields.remove("Failure");
                    }
                    Ok(())
                })?;
            }
            Ok(true)
        }
        Err(error)
            if format!("{error:#}").contains("input_conflict:")
                || error.chain().any(|e| {
                    e.downcast_ref::<std::io::Error>()
                        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                }) =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}
fn task(
    cfg: &Config,
    version: &Path,
    role: &str,
    resume: bool,
    submit: bool,
    deps: &[u64],
) -> Result<Option<u64>> {
    let result = coarse_parallel::submit_branch_task(
        cfg,
        version,
        STEP,
        role,
        resume,
        submit,
        deps,
        "Path coupling task",
        "path-coupling-task",
    );
    // 第六步 helper 写的是本阶段 batch；此阶段绑定的是来源粗模型 batch。
    log::update(&cfg.work_dir, STEP, |d| {
        d.set(&label(role), "Model batch", model_batch(cfg)?);
        Ok(())
    })?;
    result
}
pub(crate) fn prepare(config: &Path, resume: bool, submit: bool) -> Result<()> {
    let cfg = log::load_config(config)?;
    let _reuse = crate::foundation::reuse_files::Scope::enter();
    request::load(&cfg)?;
    crate::foundation::parallelism::preflight(&cfg, STEP, false)?;
    let _operation = log::DirectoryGuard::acquire(&cfg.work_dir)?;
    crate::foundation::run_state::ready(&cfg.work_dir)?;
    workspace::check_active(&cfg, None)?;
    native_jobs::check_groups(&cfg)?;
    native_jobs::reconcile(&cfg, resume)?;
    let batch = model_batch(&cfg)?;
    let version = log::backup_config(config)?;
    log::register_config(&cfg, config, &version)?;
    let _config = log::ExecutionConfig::enter(&cfg.work_dir, &version);
    log::update(&cfg.work_dir, STEP, |d| {
        d.set("Stage", "Batch", &batch);
        d.set(
            "Stage",
            "Calculation configuration",
            log::relative(&cfg.work_dir, &version),
        );
        Ok(())
    })?;
    let mut jobs = vec![];
    let mut errors = vec![];
    for role in request::branches(&cfg) {
        let valid = match ready(&cfg, role) {
            Ok(v) => v,
            Err(_) if resume => false,
            Err(e) => {
                errors.push(format!("{role}: {e:#}"));
                continue;
            }
        };
        if valid {
            log::report_reuse(&cfg, STEP, Some(role));
            continue;
        }
        log::update(&cfg.work_dir, STEP, |d| {
            d.set("Stage", "Scientific status", "incomplete");
            d.set(
                "Stage",
                "Status",
                if submit {
                    "submitting independent tasks"
                } else {
                    "prepared"
                },
            );
            Ok(())
        })?;
        let doc = log::read(&cfg.work_dir, STEP)?;
        if !resume
            && matches!(
                doc.get(&label(role), "Status"),
                Some("failed" | "validation failed")
            )
        {
            errors.push(format!(
                "execution_failed: stage 9 {role} failed; fix the cause and use --resume -s"
            ));
            continue;
        }
        if let Err(e) = prepare_inputs(&cfg, role) {
            errors.push(format!("{role}: {e:#}"));
            continue;
        }
        match task(&cfg, &version, role, resume, submit, &[]) {
            Ok(Some(job)) => jobs.push(job),
            Ok(None) => (),
            Err(e) => {
                errors.push(format!("{role}: {e:#}"));
                break;
            }
        }
    }
    // 已提交的成功项即使其他提交失败也有收尾；未知回执保留且禁止再次提交。
    if !jobs.is_empty() {
        task(&cfg, &version, "finalize", resume, submit, &jobs)?;
    } else if submit && errors.is_empty() {
        finish(&cfg)?;
    }
    ensure!(
        errors.is_empty(),
        "execution_failed: stage 9 preparation incomplete: {}",
        errors.join("; ")
    );
    Ok(())
}

pub(crate) fn allocated(config: &Path, role: &str, resume: bool, id: &str) -> Result<()> {
    ensure!(
        ROLES.contains(&role),
        "configuration: unknown stage 9 task {role}"
    );
    let cfg = log::load_config(config)?;
    ensure!(
        role == "finalize" || request::branches(&cfg).any(|selected| selected == role),
        "configuration: stage 9 task {role} is disabled"
    );
    crate::foundation::run_state::ready(&cfg.work_dir)?;
    let _config = log::ExecutionConfig::enter(&cfg.work_dir, config);
    let dir = if role == "finalize" {
        STEP.directory(&cfg)
    } else {
        inputs::directory(&cfg, role)
    };
    let _branch = log::DirectoryGuard::acquire(&dir)?;
    let job: u64 = std::env::var("SLURM_JOB_ID")
        .context("allocation: stage 9 task requires Slurm")?
        .parse()?;
    let allocation = slurm::running_allocation(job)?;
    ensure!(
        !allocation.terminal && allocation.state == "RUNNING",
        "allocation: stage 9 task allocation is not running"
    );
    crate::foundation::parallelism::preflight(&cfg, STEP, true)?;
    let prepared = {
        let _operation = log::DirectoryGuard::acquire(&cfg.work_dir)?;
        coarse_parallel::check_active_except(&cfg, None)?;
        let doc = log::read(&cfg.work_dir, STEP)?;
        let section = label(role);
        ensure!(
            doc.get(&section, "Submission ID") == Some(id)
                && matches!(
                    doc.get(&section, "Status"),
                    Some("submitting" | "submitted")
                ),
            "input_conflict: stage 9 task script is stale or already executed"
        );
        let bound = log::resolve(
            &cfg.work_dir,
            doc.get(&section, "Configuration")
                .context("allocation: stage 9 configuration missing")?,
        );
        ensure!(
            fs::canonicalize(bound)? == fs::canonicalize(config)?
                && log::jobs(&cfg.work_dir, STEP)?
                    .get(&section)
                    .is_none_or(|j| *j == job),
            "input_conflict: stage 9 task configuration or job mismatch"
        );
        ensure!(
            doc.get(&section, "Model batch") == Some(model_batch(&cfg)?.as_str()),
            "input_conflict: stage 6 model changed while stage 9 was pending"
        );
        log::set_job(&cfg.work_dir, STEP, &section, Some(job))?;
        log::update(&cfg.work_dir, STEP, |d| {
            d.set(&section, "Status", "running");
            Ok(())
        })?;
        doc.get(&section, "Inputs prepared") == Some("true")
    };
    let _inputs =
        prepared.then(|| crate::foundation::reuse_prepare::Consume::enter(vec![dir.clone()]));
    let result = if role == "finalize" {
        finish(&cfg)
    } else {
        execute(&cfg, role, resume)
    };
    log::update(&cfg.work_dir, STEP, |d| {
        // 科学分支 execute 已分别记录科学/核验状态，不能用绘图状态替换。
        if role == "finalize" {
            d.set(
                &label(role),
                "Status",
                if result.is_ok() {
                    "completed"
                } else {
                    "failed"
                },
            );
        }
        if d.get("Stage allocation", "Submission ID") == Some(id) {
            d.set(
                "Stage allocation",
                "Status",
                if result.is_ok() {
                    "completed"
                } else {
                    "failed"
                },
            );
        }
        if let Err(e) = &result {
            d.set(&label(role), "Failure", format!("{e:#}"));
        }
        Ok(())
    })?;
    result
}

/// 清理必须早于静态交接，并且只作用于本次未完成的分支。
fn prepare_inputs(cfg: &Config, role: &str) -> Result<()> {
    let dir = inputs::directory(cfg, role);
    native_jobs::scoped(cfg, "retire-path-coupling-branch", false, true, || {
        native_jobs::retire(&dir)
    })?;
    // out 是本分支的临时目录；不删除根目录中的未知内容或原生日志。
    let out = dir.join("out");
    match fs::symlink_metadata(&out) {
        Ok(meta) => {
            ensure!(
                meta.is_dir() && !meta.file_type().is_symlink(),
                "input_conflict: stage 9 out must be its own directory"
            );
            fs::remove_dir_all(&out)?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    match fs::remove_file(dir.join("selecq.fmt")) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    inputs::prepare(cfg, role)
}

fn execute(cfg: &Config, role: &str, resume: bool) -> Result<()> {
    let dir = inputs::directory(cfg, role);
    log::update(&cfg.work_dir, STEP, |d| {
        for kind in if role == "epw-nesting" {
            vec!["nesting"]
        } else {
            vec!["matrix"]
        } {
            let section = format!("Plot · {kind}");
            if d.get(&section, "Status") == Some("completed") {
                d.remove(&section);
            }
        }
        Ok(())
    })?;
    if !crate::foundation::reuse_prepare::consuming(&dir) {
        prepare_inputs(cfg, role)?;
    }
    let generation = format!("{}-{role}", store::token());
    let scientific = native_jobs::scoped_allocated(cfg, &generation, resume, || {
        if role == "qe-g" {
            crate::qe_data::execution::run(
                &cfg.programs.ph,
                &dir.join("ph.in"),
                &dir,
                &cfg.programs.launcher,
                crate::foundation::stage::Backend::Local,
                "ph",
                false,
            )
        } else {
            let epw = crate::interpolation::epw_config::EpwConfig::from_config(cfg)?;
            crate::interpolation::coarse::run_epw(
                &epw,
                &dir,
                "epw.in",
                &cfg.programs.launcher,
                crate::foundation::stage::Backend::Local,
            )
        }
    });
    if scientific.is_ok() {
        native_jobs::accept(cfg, &generation)?;
    } else {
        native_jobs::reject(cfg, &generation)?;
    }
    log::update(&cfg.work_dir, STEP, |d| {
        d.set(
            &label(role),
            "Scientific status",
            if scientific.is_ok() {
                "completed"
            } else {
                "failed"
            },
        );
        d.set(
            &label(role),
            "Status",
            if scientific.is_ok() {
                "validation pending"
            } else {
                "failed"
            },
        );
        Ok(())
    })?;
    scientific?;
    let validated = collect::export(cfg, role);
    log::update(&cfg.work_dir, STEP, |d| {
        d.set(
            &label(role),
            "Validation status",
            if validated.is_ok() {
                "completed"
            } else {
                "failed"
            },
        );
        d.set(
            &label(role),
            "Status",
            if validated.is_ok() {
                "completed"
            } else {
                "validation failed"
            },
        );
        d.set(&label(role), "Model batch", model_batch(cfg)?);
        Ok(())
    })?;
    validated?;
    if role == "epw-nesting" {
        plot::automatic(cfg, "nesting")?;
    }
    Ok(())
}

fn finish(cfg: &Config) -> Result<()> {
    let mut failures = vec![];
    let mut valid = std::collections::BTreeSet::new();
    for role in request::branches(cfg) {
        match ready(cfg, role).and_then(|ready| {
            ensure!(
                ready,
                "execution_failed: stage 9 {role} incomplete; successful branches retained"
            );
            collect::export(cfg, role).map(|_| ())
        }) {
            Ok(()) => {
                valid.insert(role);
            }
            Err(e) => failures.push(format!("{role}: {e:#}")),
        }
    }
    let science_complete = failures.is_empty();
    // 嵌套图不受 QE 失败影响；自动失败图不会因收尾再试。
    if valid.contains("epw-nesting") {
        if let Err(e) = plot::automatic(cfg, "nesting") {
            failures.push(format!("{e:#}"));
        }
    }
    if valid.contains("epw-g") && (!request::qe_enabled(cfg) || valid.contains("qe-g")) {
        if let Err(e) = plot::automatic(cfg, "matrix") {
            failures.push(format!("{e:#}"));
        }
    }
    log::update(&cfg.work_dir, STEP, |d| {
        d.set(
            "Stage",
            "Scientific status",
            if science_complete {
                "completed"
            } else {
                "incomplete"
            },
        );
        d.set(
            "Stage",
            "Status",
            if failures.is_empty() {
                "completed"
            } else {
                "incomplete; successful results retained"
            },
        );
        if !failures.is_empty() {
            d.set("Problem", "Reason", failures.join("; "));
        } else {
            d.remove("Problem");
        }
        Ok(())
    })?;
    ensure!(
        failures.is_empty(),
        "execution_failed: stage 9 incomplete: {}",
        failures.join("; ")
    );
    Ok(())
}

pub(crate) fn run_tasks(cfg: &Config) -> Result<()> {
    let mut failures = vec![];
    for role in request::branches(cfg) {
        if ready(cfg, role).unwrap_or(false) {
            log::report_reuse(cfg, STEP, Some(role));
            continue;
        }
        if let Err(e) = execute(cfg, role, true) {
            failures.push(format!("{role}: {e:#}"));
        }
    }
    let result = finish(cfg);
    ensure!(
        failures.is_empty(),
        "execution_failed: stage 9 {}",
        failures.join("; ")
    );
    result
}
pub(crate) fn run_local(config: &Path, resume: bool) -> Result<()> {
    let _reuse = crate::foundation::reuse_files::Scope::enter();
    let cfg = log::load_config(config)?;
    let job = std::env::var("SLURM_JOB_ID")
        .context("allocation: -r requires Slurm")?
        .parse()?;
    let allocation = slurm::running_allocation(job)?;
    ensure!(
        !allocation.terminal && allocation.state == "RUNNING",
        "allocation: stage 9 allocation is not running"
    );
    let _operation = log::DirectoryGuard::acquire(&cfg.work_dir)?;
    workspace::check_active(&cfg, None)?;
    request::load(&cfg)?;
    crate::foundation::parallelism::preflight(&cfg, STEP, true)?;
    native_jobs::check_groups(&cfg)?;
    native_jobs::reconcile(&cfg, resume)?;
    model_batch(&cfg)?;
    let version = log::backup_config(config)?;
    log::register_config(&cfg, config, &version)?;
    let _config = log::ExecutionConfig::enter(&cfg.work_dir, &version);
    for role in request::branches(&cfg) {
        ensure!(
            resume || log::read(&cfg.work_dir, STEP)?.get(&label(role), "Status") != Some("failed"),
            "execution_failed: stage 9 {role} failed; use --resume -r"
        );
    }
    run_tasks(&cfg)
}
