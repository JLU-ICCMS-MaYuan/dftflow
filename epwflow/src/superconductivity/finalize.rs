//! 第 8 步独立方法结束后的只收集收尾；状态沿用阶段日志及 .jobs。
use crate::foundation::{
    config::{Config, Mode},
    native_jobs, readable_state as log, slurm,
    stages::{self, Step},
    store, workspace,
};
use anyhow::{ensure, Context, Result};
use std::{fs, path::Path, process::Command};

const SECTION: &str = "Finalize";

/// 活动收尾保护同一工作区；普通重复 -s 只报告等待，不重新提交。
pub(crate) fn pending(cfg: &Config) -> Result<bool> {
    let doc = log::read(&cfg.work_dir, Step::Superconductivity)?;
    let status = doc.get(SECTION, "Status").unwrap_or("not started");
    if !matches!(
        status,
        "submitting" | "submission unknown" | "submitted" | "running"
    ) {
        return Ok(false);
    }
    let job = log::jobs(&cfg.work_dir, Step::Superconductivity)?
        .get(SECTION).copied().context("scheduler_unknown: superconductivity finalizer receipt is unknown; duplicate submission prohibited")?;
    let state = slurm::accounting(job)?;
    if state.terminal {
        return Ok(false);
    }
    let version = log::resolve(
        &cfg.work_dir,
        doc.get(SECTION, "Configuration")
            .context("data_invalid: finalizer configuration missing")?,
    );
    let submitted = log::load_config(&version)?;
    ensure!(doc.get(SECTION, "Batch") == doc.get("Stage", "Batch")
        && stages::parameters(cfg, Step::Superconductivity)? == stages::parameters(&submitted, Step::Superconductivity)?,
        "input_conflict: superconductivity finalizer is active for a different request; wait for it to finish");
    Ok(true)
}

/// 与粗网格收尾相同的 afterany 模式，资源只取用户 Slurm header。
pub(crate) fn submit(cfg: &Config, generation: &str) -> Result<()> {
    if pending(cfg)? {
        return Ok(());
    }
    let mut dependencies = Vec::new();
    for mode in [Mode::Iso, Mode::Aniso] {
        if cfg.superconductivity.mode != Mode::Both && cfg.superconductivity.mode != mode {
            continue;
        }
        let name = if mode == Mode::Iso { "iso" } else { "aniso" };
        let task = native_jobs::group_task(cfg, name)?
            .context("data_invalid: selected method submission missing")?;
        ensure!(
            task.generation
                .strip_prefix(&format!("{generation}-"))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())),
            "input_conflict: method belongs to a different superconductivity batch"
        );
        // 依赖依据已经落盘的提交回执，不再用运行状态查询推翻成功的 sbatch 回执。
        ensure!(matches!(task.state.as_str(), "submitted" | "running" | "awaiting_validation" | "validated" | "failed"),
            "scheduler_unknown: selected method has no confirmed submission; finalization not submitted");
        if matches!(task.state.as_str(), "submitted" | "running") {
            dependencies.push(
                task.job
                    .filter(|job| *job > 0)
                    .context("scheduler_unknown: selected method job ID missing")?,
            );
        }
    }
    let version = log::current_config(&cfg.work_dir)?;
    let dir = Step::Superconductivity.directory(cfg);
    let script = dir.join("superconductivity-finalize.sh");
    let id = store::token();
    let q = slurm::shell_quote;
    let mut body = slurm::script_header(
        cfg,
        &dir,
        "epw-superconductivity-finalize",
        "slurm-finalize.log",
        "slurm-finalize.log",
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
        let position = body.find('\n').map_or(body.len(), |n| n + 1);
        body.insert_str(position, &dependency);
    }
    if let Some(env) = &cfg.programs.environment_script {
        body.push_str(&crate::foundation::workflow::source_environment(env)?);
    }
    body.push_str(&format!(
        "exec {} --config {} --superconductivity-task finalize --allocation-id {}{}\n",
        q(&std::env::current_exe()?.to_string_lossy()),
        q(&version.to_string_lossy()),
        q(&id),
        if super::plot::skipped() {
            " --skip-plot"
        } else {
            ""
        }
    ));
    store::atomic_bytes(&script, body.as_bytes())?;
    for section in [SECTION, "Stage allocation"] {
        log::set_job(&cfg.work_dir, Step::Superconductivity, section, None)?;
    }
    log::update(&cfg.work_dir, Step::Superconductivity, |d| {
        for section in [SECTION, "Stage allocation"] {
            d.remove(section);
            d.set(section, "Status", "submitting");
            d.set(section, "Submission ID", &id);
            d.set(section, "Batch", generation);
            d.set(
                section,
                "Configuration",
                log::relative(&cfg.work_dir, &version),
            );
            d.set(section, "Script", log::relative(&cfg.work_dir, &script));
        }
        d.set(
            SECTION,
            "Dependencies",
            dependencies
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(","),
        );
        Ok(())
    })?;
    let result = Command::new("sbatch")
        .arg("--parsable")
        .arg(&script)
        .current_dir(&dir)
        .output()
        .context("scheduler_unknown: cannot invoke sbatch for superconductivity finalizer")
        .and_then(|out| {
            ensure!(
                out.status.success(),
                "submission_failed: superconductivity finalizer sbatch failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            slurm::parse_job_id(String::from_utf8_lossy(&out.stdout).trim())
        });
    match result {
        Ok(job) => {
            for section in [SECTION, "Stage allocation"] {
                log::set_job(
                    &cfg.work_dir,
                    Step::Superconductivity,
                    section,
                    Some(job.job_id),
                )?;
            }
            log::update(&cfg.work_dir, Step::Superconductivity, |d| {
                for section in [SECTION, "Stage allocation"] {
                    if d.get(section, "Submission ID") == Some(id.as_str())
                        && d.get(section, "Status") == Some("submitting")
                    {
                        d.set(section, "Status", "submitted");
                    }
                }
                d.set("Next step", "Action", "Selected methods and automatic result collection/plotting submitted; no manual advance required");
                Ok(())
            })?;
            println!("job_id: {}; superconductivity_task: finalize", job.job_id);
            Ok(())
        }
        Err(error) => {
            log::update(&cfg.work_dir, Step::Superconductivity, |d| {
                let status = if format!("{error:#}").contains("submission_failed:") {
                    "failed"
                } else {
                    "submission unknown"
                };
                for section in [SECTION, "Stage allocation"] {
                    d.set(section, "Status", status);
                    d.set(section, "Failure", format!("{error:#}"));
                }
                Ok(())
            })?;
            Err(error)
        }
    }
}

/// Slurm 只唤醒收集；当前批次与分配身份通过后才允许写结果。
pub fn allocated(config: &Path, id: &str) -> Result<()> {
    let cfg = log::load_config(config)?;
    let _config = log::ExecutionConfig::enter(&cfg.work_dir, config);
    let _guard = log::DirectoryGuard::acquire(&cfg.work_dir)?;
    let doc = log::read(&cfg.work_dir, Step::Superconductivity)?;
    ensure!(
        doc.get(SECTION, "Submission ID") == Some(id),
        "input_conflict: stale superconductivity finalizer identity"
    );
    let generation = doc
        .get("Stage", "Batch")
        .context("data_invalid: superconductivity batch missing")?
        .to_owned();
    ensure!(
        doc.get(SECTION, "Batch") == Some(generation.as_str()),
        "input_conflict: stale superconductivity finalizer batch"
    );
    let frozen = log::resolve(
        &cfg.work_dir,
        doc.get(SECTION, "Configuration")
            .context("data_invalid: finalizer configuration missing")?,
    );
    ensure!(
        fs::canonicalize(config)? == fs::canonicalize(&frozen)?,
        "input_conflict: finalizer frozen configuration differs"
    );
    let current = log::computation_config(&cfg.work_dir, Step::Superconductivity)?;
    ensure!(
        stages::parameters(&cfg, Step::Superconductivity)?
            == stages::parameters(&log::load_config(&current)?, Step::Superconductivity)?,
        "input_conflict: finalizer request differs from the current stage"
    );
    let job: u64 = std::env::var("SLURM_JOB_ID")
        .context("allocation: superconductivity finalizer requires Slurm")?
        .parse()?;
    slurm::running_allocation(job)?;
    let recorded = log::jobs(&cfg.work_dir, Step::Superconductivity)?;
    ensure!(
        recorded.get(SECTION).is_none_or(|saved| *saved == job),
        "input_conflict: superconductivity finalizer job differs"
    );
    if matches!(doc.get(SECTION, "Status"), Some("completed" | "failed")) {
        ensure!(
            doc.get(SECTION, "Status") == Some("completed"),
            "execution_failed: finalizer already failed; use explicit recovery"
        );
        return Ok(());
    }
    workspace::check_active(&cfg, Some(id))?;
    for section in [SECTION, "Stage allocation"] {
        log::set_job(&cfg.work_dir, Step::Superconductivity, section, Some(job))?;
    }
    log::update(&cfg.work_dir, Step::Superconductivity, |d| {
        d.set(SECTION, "Status", "running");
        d.set("Stage allocation", "Status", "running");
        Ok(())
    })?;
    let result = (|| -> Result<()> {
        super::batch::collect_finished(&cfg, &generation)?;
        stages::finish(&cfg, Step::Superconductivity)?;
        if log::read(&cfg.work_dir, Step::Superconductivity)?.get("Stage", "Scientific status")
            == Some("completed")
        {
            super::plot::auto_plot(&cfg);
        }
        Ok(())
    })();
    log::update(&cfg.work_dir, Step::Superconductivity, |d| {
        let status = if result.is_ok() {
            "completed"
        } else {
            "failed"
        };
        for section in [SECTION, "Stage allocation"] {
            d.set(section, "Status", status);
        }
        match &result {
            Ok(()) => d.set("Next step", "Action", "Superconductivity result collection finished; inspect scientific and plotting status"),
            Err(error) => {
                d.set("Stage", "Status", "failed");
                d.set("Problem", "Reason", format!("{error:#}"));
                d.set(SECTION, "Failure", format!("{error:#}"));
                d.set("Next step", "Action", format!("After resolving the cause, run: {}", log::next_command(&cfg, Step::Superconductivity, true)?));
            }
        }
        Ok(())
    })?;
    result
}
