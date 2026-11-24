//! 第六步模型、路径重读和 afterany 收尾；旧 DOS 作业仅保留活动保护。
use super::{
    config::Config,
    native_jobs, readable_state as log, slurm,
    stages::{self, Step},
    store, workspace,
};
use crate::interpolation::{self, phonon_comparison as phonon};
use anyhow::{ensure, Context, Result};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

const ROLES: [&str; 4] = ["model", "phonon-band", "phonon-dos", "finalize"];
fn label(role: &str) -> String {
    format!("Coarse task · {role}")
}

pub(crate) fn check_active_except(cfg: &Config, own: Option<&str>) -> Result<()> {
    check_branch_activity(cfg, Step::Coarse, &ROLES, "Coarse task", own)
}

/// 同一回执语义用于共享模型的所有独立读者与写者。
pub(crate) fn check_branch_activity(
    cfg: &Config,
    step: Step,
    roles: &[&str],
    prefix: &str,
    own: Option<&str>,
) -> Result<()> {
    let doc = log::read(&cfg.work_dir, step)?;
    let jobs = log::jobs(&cfg.work_dir, step)?;
    for role in roles {
        let section = format!("{prefix} · {role}");
        if own.is_some() && doc.get(&section, "Submission ID") == own {
            continue;
        }
        if !matches!(
            doc.get(&section, "Status"),
            Some("submitting" | "submission unknown" | "submitted" | "running")
        ) {
            continue;
        }
        let job = jobs.get(&section).context(
            "scheduler_unknown: stage task receipt missing; inspect Slurm before retrying",
        )?;
        let state = slurm::accounting(*job)?;
        ensure!(
            state.terminal,
            "scheduler_unknown: stage task {role} job {job} remains {}; shared model is protected",
            state.state
        );
        log::update(&cfg.work_dir, step, |d| {
            d.set(
                &section,
                "Status",
                if state.state == "COMPLETED" {
                    "exited; validation pending"
                } else {
                    "failed"
                },
            );
            Ok(())
        })?;
    }
    Ok(())
}

pub(crate) fn prepare(config: &Path, resume: bool, submit: bool) -> Result<()> {
    let _reuse = super::reuse_files::Scope::enter();
    let cfg = log::load_config(config)?;
    let _operation = log::DirectoryGuard::acquire(&cfg.work_dir)?;
    super::run_state::ready(&cfg.work_dir)?;
    workspace::check_active(&cfg, None)?;
    native_jobs::check_groups(&cfg)?;
    native_jobs::reconcile(&cfg, resume)?;
    let version = log::backup_config(config)?;
    log::register_config(&cfg, config, &version)?;
    let _config = log::ExecutionConfig::enter(&cfg.work_dir, &version);
    let model_ready = match stages::reusable(&cfg, Step::Coarse) {
        Ok(value) => value,
        Err(_) if resume => false,
        Err(error) => return Err(error),
    };
    if model_ready {
        log::report_reuse(&cfg, Step::Coarse, Some("model"));
        return submit_children(&cfg, &version, resume, submit);
    }
    ensure!(
        resume
            || log::read(&cfg.work_dir, Step::Coarse)?.get(&label("model"), "Status")
                != Some("failed"),
        "execution_failed: coarse model failed; fix the cause and use --resume -s"
    );
    super::reuse_files::check_inputs(&cfg, Step::Coarse)?;
    super::parallelism::preflight(&cfg, Step::Coarse, false)?;
    if submit {
        workspace::archive_step(&cfg, Step::Coarse)?;
        native_jobs::retire_stage(&cfg, Step::Coarse)?;
    }
    super::reuse_prepare::stage(&cfg, Step::Coarse)?;
    log::update(&cfg.work_dir, Step::Coarse, |d| {
        d.set("Stage", "Batch", store::token());
        d.set(
            "Stage",
            "Calculation configuration",
            log::relative(&cfg.work_dir, &version),
        );
        d.set("Stage", "Scientific status", "validation pending");
        d.set("Stage", "Status", "model prepared");
        d.remove("Problem");
        Ok(())
    })?;
    submit_task(&cfg, &version, "model", resume, submit, &[])?;
    Ok(())
}

fn branch_ready(cfg: &Config, branch: &str) -> Result<bool> {
    let doc = log::read(&cfg.work_dir, Step::Coarse)?;
    if !matches!(
        doc.get(&label(branch), "Status"),
        Some("completed" | "exited; validation pending")
    ) {
        return Ok(false);
    }
    if doc.get(&label(branch), "Model batch") != doc.get("Stage", "Batch") {
        return Ok(false);
    }
    let dir = Step::Coarse.directory(cfg).join(branch);
    if !dir.join("epw.out").is_file() || !dir.join("phband.freq").is_file() {
        return Ok(false);
    }
    // 坐标与原生输入共同决定分支请求；展宽与图像设置不影响已算频率。
    match phonon::collect_branch(cfg, branch) {
        Ok(_) => {
            if doc.get(&label(branch), "Status") != Some("completed") {
                log::update(&cfg.work_dir, Step::Coarse, |d| {
                    d.set(&label(branch), "Status", "completed");
                    Ok(())
                })?;
            }
            Ok(true)
        }
        Err(e)
            if format!("{e:#}").contains("input_conflict:")
                || format!("{e:#}").contains("point count")
                || format!("{e:#}").contains("native output has")
                || format!("{e:#}").contains("sampling")
                || format!("{e:#}").contains("point order") =>
        {
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

fn clear_branch(cfg: &Config, branch: &str) -> Result<()> {
    let dir = Step::Coarse.directory(cfg).join(branch);
    if !dir.is_dir() {
        return Ok(());
    }
    // retire 只清本分支的原生任务，成功的另一分支保持原样。
    native_jobs::scoped(cfg, "retire-coarse-branch", false, true, || {
        native_jobs::retire(&dir)
    })?;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if native_jobs::is_log(&path) || path.extension().is_some_and(|s| s == "jobs" || s == "sh")
        {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn submit_children(cfg: &Config, version: &Path, resume: bool, submit: bool) -> Result<()> {
    if cfg.kpath.is_none() {
        log::update(&cfg.work_dir, Step::Coarse, |d| {
            d.set("Stage", "Status", "completed");
            Ok(())
        })?;
        crate::delivery::decay::refresh(cfg)?;
        return Ok(());
    }
    let mut jobs = Vec::new();
    for branch in phonon::BRANCHES {
        let ready = match branch_ready(cfg, branch) {
            Ok(v) => v,
            Err(_) if resume => false,
            Err(e) => return Err(e),
        };
        if ready {
            log::report_reuse(cfg, Step::Coarse, Some(branch));
            continue;
        }
        ensure!(
            resume
                || log::read(&cfg.work_dir, Step::Coarse)?.get(&label(branch), "Status")
                    != Some("failed"),
            "execution_failed: {branch} failed; use --resume -s; successful branch retained"
        );
        if submit {
            clear_branch(cfg, branch)?;
        }
        phonon::prepare_branch(cfg, branch)?;
        super::reuse_prepare::phonon_reference(cfg);
        if let Some(job) = submit_task(cfg, version, branch, resume, submit, &[])? {
            jobs.push(job);
        }
    }
    if jobs.is_empty() {
        if submit
            && phonon::BRANCHES
                .iter()
                .all(|b| branch_ready(cfg, b).unwrap_or(false))
        {
            return finish(cfg, resume);
        }
        return Ok(());
    }
    log::update(&cfg.work_dir, Step::Coarse, |d| {
        d.set("Stage", "Status", "interpolation submitted");
        Ok(())
    })?;
    submit_task(cfg, version, "finalize", resume, submit, &jobs)?;
    Ok(())
}

fn submit_task(
    cfg: &Config,
    version: &Path,
    role: &str,
    resume: bool,
    submit: bool,
    dependencies: &[u64],
) -> Result<Option<u64>> {
    submit_branch_task(
        cfg,
        version,
        Step::Coarse,
        role,
        resume,
        submit,
        dependencies,
        "Coarse task",
        "coarse-task",
    )
}

/// 生成脚本、提交与未知回执的唯一分支实现；科学执行由各阶段分派。
#[allow(clippy::too_many_arguments)]
pub(crate) fn submit_branch_task(
    cfg: &Config,
    version: &Path,
    step: Step,
    role: &str,
    resume: bool,
    submit: bool,
    dependencies: &[u64],
    prefix: &str,
    option: &str,
) -> Result<Option<u64>> {
    let dir = if role != "finalize" && role != "model" {
        step.directory(cfg).join(role)
    } else {
        step.directory(cfg)
    };
    fs::create_dir_all(&dir)?;
    let script = dir.join(format!("{}-{role}.sh", step.name()));
    let section = format!("{prefix} · {role}");
    let id = store::token();
    let q = slurm::shell_quote;
    let mut body = slurm::script_header(
        cfg,
        &dir,
        &format!("epw-{role}"),
        &format!("slurm-{role}.log"),
        &format!("slurm-{role}.log"),
    );
    if !dependencies.is_empty() {
        let dependency = format!(
            "#SBATCH --dependency=afterany:{}\n",
            dependencies
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(":")
        );
        let pos = body.find('\n').map(|i| i + 1).unwrap_or(body.len());
        body.insert_str(pos, &dependency);
    }
    if let Some(env) = &cfg.programs.environment_script {
        body.push_str(&super::workflow::source_environment(env)?);
    }
    body.push_str(&format!(
        "exec {} --config {} --{option} {} --allocation-id {}{}\n",
        q(&std::env::current_exe()?.to_string_lossy()),
        q(&version.to_string_lossy()),
        role,
        q(&id),
        if resume { " --resume" } else { "" }
    ));
    store::atomic_bytes(&script, body.as_bytes())?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755))?;
    log::set_job(&cfg.work_dir, step, &section, None)?;
    let alias = role == "finalize" || (step == Step::Coarse && role == "model");
    if alias {
        log::set_job(&cfg.work_dir, step, "Stage allocation", None)?;
    }
    log::update(&cfg.work_dir, step, |d| {
        for name in if alias {
            vec![section.as_str(), "Stage allocation"]
        } else {
            vec![section.as_str()]
        } {
            d.remove(name);
            d.set(
                name,
                "Status",
                if submit { "submitting" } else { "prepared" },
            );
            d.set(name, "Submission ID", &id);
            d.set(name, "Configuration", log::relative(&cfg.work_dir, version));
            d.set(name, "Script", log::relative(&cfg.work_dir, &script));
            d.set(name, "Inputs prepared", "true");
        }
        d.set(
            &section,
            "Model batch",
            d.get("Stage", "Batch").unwrap_or("existing").to_owned(),
        );
        Ok(())
    })?;
    println!("script: {}; stage_task: {role}", script.display());
    if !submit {
        return Ok(None);
    }
    let result = Command::new("sbatch")
        .arg("--parsable")
        .arg(&script)
        .current_dir(&dir)
        .output()
        .context("scheduler_unknown: cannot invoke sbatch")
        .and_then(|out| {
            ensure!(
                out.status.success(),
                "submission_failed: stage task {role} sbatch failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            slurm::parse_job_id(String::from_utf8_lossy(&out.stdout).trim())
        });
    match result {
        Ok(job) => {
            log::set_job(&cfg.work_dir, step, &section, Some(job.job_id))?;
            if alias
                && log::read(&cfg.work_dir, step)?.get("Stage allocation", "Submission ID")
                    == Some(id.as_str())
            {
                log::set_job(&cfg.work_dir, step, "Stage allocation", Some(job.job_id))?;
            }
            log::update(&cfg.work_dir, step, |d| {
                for name in if alias {
                    vec![section.as_str(), "Stage allocation"]
                } else {
                    vec![section.as_str()]
                } {
                    if d.get(name, "Submission ID") == Some(id.as_str())
                        && d.get(name, "Status") == Some("submitting")
                    {
                        d.set(name, "Status", "submitted");
                    }
                }
                Ok(())
            })?;
            println!("job_id: {}; stage_task: {role}", job.job_id);
            Ok(Some(job.job_id))
        }
        Err(e) => {
            log::update(&cfg.work_dir, step, |d| {
                let status = if format!("{e:#}").contains("submission_failed:") {
                    "failed"
                } else {
                    "submission unknown"
                };
                if d.get(&section, "Status") == Some("submitting") {
                    d.set(&section, "Status", status);
                }
                if alias && d.get("Stage allocation", "Submission ID") == Some(id.as_str()) {
                    d.set("Stage allocation", "Status", status);
                }
                d.set(&section, "Failure", format!("{e:#}"));
                Ok(())
            })?;
            Err(e)
        }
    }
}

pub(crate) fn allocated(config: &Path, role: &str, resume: bool, id: &str) -> Result<()> {
    ensure!(role != "phonon-dos", "configuration: coarse phonon-dos task retired; use stage 7 fine-grid DOS; regenerate the stage script");
    ensure!(
        ROLES.contains(&role),
        "configuration: unknown coarse task {role}"
    );
    let cfg = log::load_config(config)?;
    super::run_state::ready(&cfg.work_dir)?;
    let _config = log::ExecutionConfig::enter(&cfg.work_dir, config);
    let dir = if phonon::BRANCHES.contains(&role) {
        Step::Coarse.directory(&cfg).join(role)
    } else {
        Step::Coarse.directory(&cfg)
    };
    let branch_lock = log::DirectoryGuard::acquire(&dir)?;
    let section = label(role);
    let job: u64 = std::env::var("SLURM_JOB_ID")
        .context("allocation: coarse task requires Slurm")?
        .parse()?;
    let allocation = slurm::running_allocation(job)?;
    ensure!(
        !allocation.terminal && allocation.state == "RUNNING",
        "allocation: coarse task allocation is not running"
    );
    super::parallelism::preflight(&cfg, Step::Coarse, true)?;
    let state = log::DirectoryGuard::acquire(&cfg.work_dir.join("epw-state"))?;
    let doc = log::read(&cfg.work_dir, Step::Coarse)?;
    ensure!(
        doc.get(&section, "Submission ID") == Some(id)
            && matches!(
                doc.get(&section, "Status"),
                Some("submitting" | "submitted")
            ),
        "input_conflict: coarse task script is stale or already executed"
    );
    let bound = log::resolve(
        &cfg.work_dir,
        doc.get(&section, "Configuration")
            .context("allocation: coarse task configuration missing")?,
    );
    ensure!(
        fs::canonicalize(bound)? == fs::canonicalize(config)?,
        "input_conflict: coarse task configuration mismatch"
    );
    ensure!(
        log::jobs(&cfg.work_dir, Step::Coarse)?
            .get(&section)
            .is_none_or(|j| *j == job),
        "input_conflict: coarse task job identity mismatch"
    );
    ensure!(
        doc.get(&section, "Model batch") == doc.get("Stage", "Batch"),
        "input_conflict: coarse model changed while interpolation was pending"
    );
    let mut batch = doc
        .get("Stage", "Batch")
        .context("allocation: coarse model batch missing")?
        .to_owned();
    log::set_job(&cfg.work_dir, Step::Coarse, &section, Some(job))?;
    log::update(&cfg.work_dir, Step::Coarse, |d| {
        d.set(&section, "Status", "running");
        Ok(())
    })?;
    drop(state);
    let prepared = doc.get(&section, "Inputs prepared") == Some("true");
    let _inputs = prepared.then(|| super::reuse_prepare::Consume::enter(vec![dir.clone()]));
    let _reuse = super::reuse_files::Scope::enter();
    if role == "model" && !prepared {
        let _operation = log::DirectoryGuard::acquire(&cfg.work_dir)?;
        workspace::archive_step_owned(&cfg, Step::Coarse, Some(id))?;
        native_jobs::retire_stage(&cfg, Step::Coarse)?;
        batch = store::token();
        log::set_job(&cfg.work_dir, Step::Coarse, &section, Some(job))?;
        log::update(&cfg.work_dir, Step::Coarse, |d| {
            d.sections.insert(
                section.clone(),
                doc.sections
                    .get(&section)
                    .cloned()
                    .context("allocation: coarse task disappeared")?,
            );
            d.set(&section, "Status", "running");
            d.set(&section, "Model batch", &batch);
            d.set("Stage", "Batch", &batch);
            d.set(
                "Stage",
                "Calculation configuration",
                log::relative(&cfg.work_dir, config),
            );
            d.set("Stage", "Scientific status", "validation pending");
            d.set("Stage", "Status", "advancing");
            Ok(())
        })?;
    }
    if phonon::BRANCHES.contains(&role) && !prepared {
        clear_branch(&cfg, role)?;
    }
    let generation = format!("{batch}-{role}");
    let result = match role {
        "model" => native_jobs::scoped_allocated(&cfg, &generation, resume, || {
            interpolation::scheduler::run_coarse_with_retry(
                &cfg,
                super::stage::Backend::Local,
                &cfg.programs.launcher,
                &cfg.work_dir,
                &cfg.work_dir,
                true,
            )?;
            stages::finish(&cfg, Step::Coarse)?;
            log::complete_files(&cfg, Step::Coarse, "Coarse model", &[])
        }),
        "finalize" => finish(&cfg, resume),
        _ => native_jobs::scoped_allocated(&cfg, &generation, resume, || {
            phonon::run_branch(&cfg, role)
        }),
    };
    if role != "finalize" {
        if result.is_ok() {
            native_jobs::accept(&cfg, &generation)?;
        } else {
            native_jobs::reject(&cfg, &generation)?;
        }
    }
    let exported = if result.is_ok() && phonon::BRANCHES.contains(&role) {
        export(&cfg, role)
    } else {
        Ok(())
    };
    log::update(&cfg.work_dir, Step::Coarse, |d| {
        let status = if result.is_ok() {
            if role == "model" {
                "running"
            } else {
                "completed"
            }
        } else {
            "failed"
        };
        d.set(&section, "Status", status);
        if d.get("Stage allocation", "Submission ID") == Some(id) {
            d.set("Stage allocation", "Status", status);
        }
        if let Err(error) = &result {
            d.set(&section, "Failure", format!("{error:#}"));
            d.set("Stage", "Status", "failed");
            d.set("Problem", "Reason", format!("{role}: {error:#}"));
        }
        Ok(())
    })?;
    drop(branch_lock);
    result?;
    exported?;
    if role == "model" {
        // 释放模型任务占用前只提交子任务，不等待其科学执行。
        let _operation = log::DirectoryGuard::acquire(&cfg.work_dir)?;
        let submitted = submit_children(&cfg, config, resume, true);
        log::update(&cfg.work_dir, Step::Coarse, |d| {
            d.set(&section, "Status", "completed");
            if d.get("Stage allocation", "Submission ID") == Some(id) {
                d.set("Stage allocation", "Status", "completed");
            }
            if let Err(error) = &submitted {
                d.set("Stage", "Status", "failed");
                d.set(
                    "Problem",
                    "Reason",
                    format!("coarse interpolation submission: {error:#}"),
                );
            }
            Ok(())
        })?;
        submitted?;
    }
    Ok(())
}

fn export(cfg: &Config, branch: &str) -> Result<()> {
    let result = phonon::export_branch(cfg, branch);
    log::update(&cfg.work_dir, Step::Coarse, |d| {
        d.set(
            &label(branch),
            "Export status",
            if result.is_ok() {
                "completed"
            } else {
                "failed"
            },
        );
        if let Err(error) = &result {
            d.set(&label(branch), "Export failure", format!("{error:#}"));
            d.set(
                "Stage",
                "Status",
                "delivery failed; scientific results retained",
            );
            d.set("Problem", "Reason", format!("{branch} export: {error:#}"));
        }
        Ok(())
    })?;
    result
}

fn finish(cfg: &Config, resume: bool) -> Result<()> {
    for branch in phonon::BRANCHES {
        ensure!(branch_ready(cfg,branch)?,
            "execution_failed: {branch} incomplete; successful model and branch retained; use --resume -s");
        let doc = log::read(&cfg.work_dir, Step::Coarse)?;
        ensure!(resume || doc.get(&label(branch),"Export status")!=Some("failed"),
            "delivery_failed: {branch} export failed; scientific results retained; fix the cause and use --resume -s");
    }
    super::workspace_science::refresh_post(cfg, Step::Coarse)?;
    log::complete_files(cfg, Step::Coarse, "Derived delivery", &[])?;
    log::update(&cfg.work_dir, Step::Coarse, |d| {
        d.set("Stage", "Status", "completed");
        d.remove("Problem");
        for branch in phonon::BRANCHES {
            d.set(&label(branch), "Export status", "completed");
        }
        d.set(
            "Next step",
            "Action",
            "Stage scientific calculation and derived delivery complete; advance to the next stage",
        );
        Ok(())
    })
}

/// -r 在用户既有分配中顺序运行，不再申请两套额外资源。
pub(crate) fn run_local(config: &Path, resume: bool) -> Result<()> {
    let _reuse = super::reuse_files::Scope::enter();
    let cfg = log::load_config(config)?;
    let job = std::env::var("SLURM_JOB_ID")
        .context("allocation: -r requires Slurm")?
        .parse::<u64>()?;
    let allocation = slurm::running_allocation(job)?;
    ensure!(
        !allocation.terminal && allocation.state == "RUNNING",
        "allocation: current Slurm allocation is not running"
    );
    super::parallelism::preflight(&cfg, Step::Coarse, true)?;
    let _operation = log::DirectoryGuard::acquire(&cfg.work_dir)?;
    super::run_state::ready(&cfg.work_dir)?;
    workspace::check_active(&cfg, None)?;
    native_jobs::check_groups(&cfg)?;
    native_jobs::reconcile(&cfg, resume)?;
    let version = log::backup_config(config)?;
    log::register_config(&cfg, config, &version)?;
    let _config = log::ExecutionConfig::enter(&cfg.work_dir, &version);
    let generation = store::token();
    if !stages::reusable(&cfg, Step::Coarse).unwrap_or(false) {
        workspace::archive_step(&cfg, Step::Coarse)?;
        log::update(&cfg.work_dir, Step::Coarse, |d| {
            d.set("Stage", "Batch", &generation);
            d.set(
                "Stage",
                "Calculation configuration",
                log::relative(&cfg.work_dir, &version),
            );
            Ok(())
        })?;
        let result = native_jobs::scoped_allocated(&cfg, &generation, resume, || {
            interpolation::scheduler::run_coarse_with_retry(
                &cfg,
                super::stage::Backend::Local,
                &cfg.programs.launcher,
                &cfg.work_dir,
                &cfg.work_dir,
                true,
            )?;
            stages::finish(&cfg, Step::Coarse)
        });
        if result.is_ok() {
            native_jobs::accept(&cfg, &generation)?;
        } else {
            native_jobs::reject(&cfg, &generation)?;
        }
        result?;
    } else {
        log::report_reuse(&cfg, Step::Coarse, Some("model"));
    }
    if cfg.kpath.is_none() {
        return crate::delivery::decay::refresh(&cfg);
    }
    super::reuse_prepare::phonon_reference(&cfg);
    for branch in phonon::BRANCHES {
        if branch_ready(&cfg, branch).unwrap_or(false) {
            log::report_reuse(&cfg, Step::Coarse, Some(branch));
            continue;
        }
        clear_branch(&cfg, branch)?;
        let id = format!("{generation}-{branch}");
        let result =
            native_jobs::scoped_allocated(&cfg, &id, resume, || phonon::run_branch(&cfg, branch));
        if result.is_ok() {
            native_jobs::accept(&cfg, &id)?;
        } else {
            native_jobs::reject(&cfg, &id)?;
        }
        result?;
        let batch = log::read(&cfg.work_dir, Step::Coarse)?
            .get("Stage", "Batch")
            .unwrap_or(&generation)
            .to_owned();
        log::update(&cfg.work_dir, Step::Coarse, |d| {
            d.set(&label(branch), "Status", "completed");
            d.set(&label(branch), "Model batch", &batch);
            Ok(())
        })?;
        export(&cfg, branch)?;
    }
    finish(&cfg, resume)
}
