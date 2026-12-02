//! 三个独立阶段入口，共用已有配置、状态和科学执行器。
use super::{
    cli::{self, EpwCommand, ResultsCommand},
    status,
    workflow::{self, Boundary},
};
use anyhow::{ensure, Context, Result};
use clap::{ArgGroup, Parser};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Phonon,
    Wannier,
    Superconductivity,
}
impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Phonon => "epw_phonon",
            Self::Wannier => "epw_wannier",
            Self::Superconductivity => "epw_superconductivity",
        }
    }
    pub fn boundary(self) -> Boundary {
        match self {
            Self::Phonon => Boundary::QeData,
            Self::Wannier => Boundary::Interpolation,
            Self::Superconductivity => Boundary::All,
        }
    }
    fn target(self, selected: Option<super::stages::Step>) -> Result<super::stages::Step> {
        use super::stages::Step;
        Ok(match (self, selected) {
            (Self::Phonon, None) => Step::Phonon,
            (Self::Phonon, Some(s @ (Step::Scf | Step::Nscf | Step::Electronic | Step::Phonon))) => s,
            (Self::Wannier, None) => Step::Coarse,
            (Self::Wannier, Some(s @ (Step::Wannier | Step::Coarse | Step::PathCoupling))) => s,
            (Self::Superconductivity, None) => Step::Superconductivity,
            (Self::Superconductivity, Some(s @ (Step::Fine | Step::Superconductivity))) => s,
            _ => anyhow::bail!("input_conflict: --stage does not belong to this program"),
        })
    }
}

#[derive(Parser)]
#[command(about = "Generate, submit or resume this stage; read input.toml and generate scripts by default")]
#[command(group(ArgGroup::new("operation").args(["check", "prepare_only", "status", "probe", "import", "migrate_state", "collect", "plot", "plot_only", "results_check", "export_comparison", "execute_attempt", "run_script", "all", "submit_chain"])))]
struct Options {
    #[arg(short = 'c', long, default_value = "input.toml")]
    config: PathBuf,
    /// 编号工作区：选择本程序的独立科学阶段。
    #[arg(help = "Select an independent scientific stage in the numbered workspace", long_help = "Select an independent scientific stage in the numbered workspace")]
    #[arg(long, value_enum)]
    stage: Option<super::stages::Step>,
    /// 一次性校验并导入旧 epwflow/work，保留原来源。
    #[arg(help = "Validate and import a legacy epwflow/work once, preserving the source", long_help = "Validate and import a legacy epwflow/work once, preserving the source")]
    #[arg(long)]
    import_work: Option<PathBuf>,
    /// 导入已有 PH save；仅执行 q2r、matdyn 和绘图。
    #[arg(help = "Import existing PH save data; run only q2r, matdyn and plotting", long_help = "Import existing PH save data; run only q2r, matdyn and plotting")]
    #[arg(long, value_name = "SAVE", conflicts_with_all = ["import_work", "migrate_state", "all", "run", "status", "probe", "import", "collect", "plot", "results_check", "export_comparison", "submit_chain"])]
    import_phonon: Option<PathBuf>,
    /// 一次性迁移旧编号工作区的隐藏状态；保留现用科学结果，不提交计算。
    #[arg(help = "Migrate legacy hidden state once, preserving scientific results without submitting calculations", long_help = "Migrate legacy hidden state once, preserving scientific results without submitting calculations")]
    #[arg(long, conflicts_with_all = ["submit", "run", "status", "check", "import_work", "all", "resume"])]
    migrate_state: bool,
    #[arg(long, hide = true)]
    workspace_attempt: Option<PathBuf>,
    #[arg(long, hide = true)]
    workspace_task: Option<PathBuf>,
    #[arg(long, hide = true)]
    allocated_stage: Option<super::stages::Step>,
    #[arg(long, hide = true, value_parser = ["qe_eband", "qe_eledos"])]
    electronic_branch: Option<String>,
    #[arg(long, hide = true, value_parser = ["model", "phonon-band", "phonon-dos", "finalize"])]
    coarse_task: Option<String>,
    #[arg(long, hide = true, value_parser = ["finalize"])]
    superconductivity_task: Option<String>,
    #[arg(long, hide = true, value_parser = ["epw-g", "qe-g", "epw-nesting", "finalize"])]
    path_coupling_task: Option<String>,
    #[arg(long, hide = true)]
    phonon_task: Option<String>,
    #[arg(long, hide = true)]
    allocation_id: Option<String>,
    #[arg(long, hide = true)]
    batch_finish: Option<String>,
    #[arg(long, hide = true)]
    batch_exit: Option<i32>,
    #[arg(short = 'w', long)]
    work: Option<PathBuf>,
    /// 第 3～6 步提交阶段分配并自动后处理；第 7、8 步提交原生任务。gap 每个方法独立提交。
    #[arg(help = "Submit stage allocations with automatic postprocessing; gap methods use independent native jobs", long_help = "Submit stage allocations with automatic postprocessing; gap methods use independent native jobs")]
    #[arg(short = 's', long, conflicts_with = "run")]
    submit: bool,
    /// 在现有 Slurm 分配内运行本阶段。
    #[arg(help = "Run this stage within an existing Slurm allocation", long_help = "Run this stage within an existing Slurm allocation")]
    #[arg(short = 'r', long)]
    run: bool,
    /// 恢复失败阶段；显式 --stage scf --resume -s 覆盖旧结果并强制重算，须搭配 -s 或 -r。
    #[arg(help = "Resume a failed stage; requires -s or -r. Explicit --stage scf --resume -s overwrites old results and forces SCF recalculation", long_help = "Resume a failed stage; requires -s or -r. Explicit --stage scf --resume -s overwrites old results and forces SCF recalculation")]
    #[arg(long)]
    resume: bool,
    /// 检查配置；结合 -w 检查本阶段数据。
    #[arg(help = "Check configuration; use -w to check this stage data", long_help = "Check configuration; use -w to check this stage data")]
    #[arg(long)]
    check: bool,
    #[arg(long)]
    prepare_only: bool,
    #[arg(long)]
    status: bool,
    #[arg(long)]
    refresh: bool,
    #[arg(long)]
    json: bool,
    #[arg(long)]
    probe: bool,
    #[arg(long, value_name = "MANIFEST")]
    import: Option<PathBuf>,
    #[arg(long)]
    collect: bool,
    #[arg(long, conflicts_with_all = ["submit", "run", "resume", "skip_plot", "import_work", "allocated_stage", "phonon_task", "electronic_branch"], help = "Redraw this stage from existing data without running or submitting calculations")]
    plot: bool,
    #[arg(long, conflicts_with_all = ["skip_plot", "submit", "run", "resume", "import_work", "import_phonon", "allocated_stage", "phonon_task", "electronic_branch"], help = "Plot existing superconductivity data without running calculations")]
    plot_only: bool,
    #[arg(long, help = "Disable automatic superconductivity plotting for this invocation")]
    skip_plot: bool,
    #[arg(long)]
    results_check: bool,
    #[arg(long)]
    results: Option<PathBuf>,
    #[arg(long)]
    output: Option<PathBuf>,
    #[arg(long, value_delimiter = ',', default_value = "png,svg,pdf")]
    formats: Vec<String>,
    #[arg(long, value_name = "SOURCES")]
    export_comparison: Option<PathBuf>,
    #[arg(long, hide = true)]
    execute_attempt: Option<String>,
    #[arg(long, hide = true)]
    run_script: bool,
    /// 仅 epw_phonon：准备当前就绪的原生脚本与待办清单，不提交。
    #[arg(help = "epw_phonon only: prepare ready native scripts and the pending-task list without submitting", long_help = "epw_phonon only: prepare ready native scripts and the pending-task list without submitting")]
    #[arg(long, conflicts_with_all = ["submit", "run", "resume"])]
    all: bool,
    #[arg(long, hide = true, conflicts_with_all = ["submit", "run", "resume"])]
    submit_chain: bool,
}

pub fn run(phase: Phase) {
    use clap::CommandFactory;
    let matches = Options::command().name(phase.name()).get_matches();
    let options =
        <Options as clap::FromArgMatches>::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    if let Err(e) = dispatch(phase, options) {
        status::fail(e);
    }
}

fn dispatch(phase: Phase, mut o: Options) -> Result<()> {
    ensure!(!(o.plot_only || o.skip_plot) || phase == Phase::Superconductivity,
        "input_conflict: --plot-only and --skip-plot belong to epw_superconductivity");
    crate::superconductivity::plot::set_skip(o.skip_plot);
    if o.plot_only {
        ensure!(o.stage.is_none_or(|s| s == super::stages::Step::Superconductivity), "input_conflict: --plot-only belongs to stage 8");
        if !o.config.exists() && o.config == PathBuf::from("input.toml") && PathBuf::from("inputepw.toml").is_file() { o.config = PathBuf::from("inputepw.toml"); }
        let report = crate::superconductivity::plot::plot_config(&o.config)?;
        println!("superconductivity_plots: {}\nplot_warnings: {}", report.files.len(), report.warnings.len());
        return Ok(());
    }
    if let Some(task) = &o.phonon_task {
        ensure!(phase == Phase::Phonon, "configuration: phonon tasks belong to epw_phonon");
        return crate::qe_data::phonon_parallel::allocated(&o.config, task,
            o.allocation_id.as_deref().context("allocation: phonon task allocation ID missing")?);
    }
    if let Some(branch) = &o.electronic_branch {
        return super::electronic_parallel::allocated(
            &o.config, branch, o.resume,
            o.allocation_id.as_deref().context("allocation: electronic branch allocation ID missing")?,
        );
    }
    if let Some(task) = &o.path_coupling_task {
        ensure!(phase == Phase::Wannier, "configuration: stage 9 tasks belong to epw_wannier");
        return crate::path_coupling::scheduler::allocated(&o.config, task, o.resume, o.allocation_id.as_deref().context("allocation: stage 9 task ID missing")?);
    }
    if o.superconductivity_task.is_some() {
        ensure!(phase == Phase::Superconductivity, "configuration: superconductivity finalization belongs to epw_superconductivity");
        return crate::superconductivity::finalize::allocated(&o.config,
            o.allocation_id.as_deref().context("allocation: superconductivity finalization ID missing")?);
    }
    if let Some(task) = &o.coarse_task {
        ensure!(phase == Phase::Wannier, "configuration: coarse tasks belong to epw_wannier");
        return super::coarse_parallel::allocated(&o.config, task, o.resume,
            o.allocation_id.as_deref().context("allocation: coarse task allocation ID missing")?);
    }
    if let Some(stage) = o.allocated_stage {
        return super::workspace::allocated(
            &o.config,
            stage,
            o.resume,
            o.allocation_id
                .as_deref()
                .context("allocation: stage allocation ID missing")?,
        );
    }
    if o.config == PathBuf::from("input.toml")
        && !o.config.exists()
        && PathBuf::from("inputepw.toml").is_file()
    {
        o.config = PathBuf::from("inputepw.toml");
    }
    if !o.config.is_file() {
        if let Some(work) = &o.work {
            if super::layout::enabled(work) {
                o.config = super::readable_state::current_config(work)?;
            }
        }
    }
    if o.plot && o.stage == Some(super::stages::Step::PathCoupling) {
        ensure!(phase == Phase::Wannier, "configuration: stage 9 belongs to epw_wannier");
        return crate::path_coupling::plot::from_config(&o.config);
    }
    if o.plot && o.results.is_none() && phase == Phase::Superconductivity
        && o.stage.is_none_or(|s| s == super::stages::Step::Superconductivity) {
        let report = crate::superconductivity::plot::plot_config(&o.config)?;
        ensure!(!report.files.is_empty(), "required: no usable superconductivity plot data");
        println!("superconductivity_plots: {}\nplot_warnings: {}", report.files.len(), report.warnings.len());
        return Ok(());
    }
    let saved_results_only = (o.plot || o.results_check) && o.results.is_some();
    // 显式绘图直接读取已有结果，不进入配置备份、任务恢复或科学执行路径。
    if o.plot && o.results.is_none() && o.config.is_file() {
        let cfg = super::config::Config::load(&o.config)?;
        if cfg.layout.as_deref() == Some("numbered") {
            use super::stages::Step;
            // 保留既有 epw_wannier --plot 的第 5 步默认含义。
            let selected = o.stage.or_else(|| (phase == Phase::Wannier).then_some(Step::Wannier));
            let stage = phase.target(selected)?;
            ensure!(super::layout::enabled(&cfg.work_dir),
                "required: existing numbered workspace metadata is missing: {}", cfg.work_dir.display());
            return redraw_stage(&cfg, stage);
        }
    }
    if !saved_results_only && o.config.is_file()
        && o.workspace_attempt.is_none()
        && o.workspace_task.is_none()
        && o.batch_finish.is_none()
        && o.work.as_ref().is_none_or(|work| super::layout::enabled(work))
    {
        let (cfg, ordinary) = super::config::Config::load(&o.config)
            .map(|cfg| (cfg, true))
            .or_else(|error| {
                if o.import_phonon.is_some() {
                    super::config::Config::load_nested(&o.config).map(|cfg| (cfg, false))
                } else {
                    Err(error)
                }
            })?;
        if cfg.layout.as_deref() == Some("numbered") && cfg.work_dir.join(".epwflow").exists() {
            if !o.migrate_state {
                super::run_state::ready(&cfg.work_dir)?;
            }
            // 显式迁移在旧任务与锁确认后保存原文，阻断时不提前创建新状态。
        } else {
            let version = super::readable_state::backup_config(&o.config)?;
            if ordinary && cfg.layout.as_deref() == Some("numbered") {
                super::readable_state::register_config(&cfg, &o.config, &version)?;
            }
        }
    }
    if let Some(group) = &o.batch_finish {
        return crate::superconductivity::batch::allocated_finish(
            &o.config,
            group,
            o.batch_exit.context("required: native method exit code")?,
        );
    }
    ensure!(
        o.workspace_attempt.is_none() && o.workspace_task.is_none(),
        "unsupported_version: legacy attempt scripts disabled; regenerate with the public command and current configuration"
    );
    if let Some(source) = &o.import_phonon {
        ensure!(
            phase == Phase::Phonon && o.stage.is_none_or(|s| s == super::stages::Step::Phonon),
            "configuration: --import-phonon belongs only to the epw_phonon phonon stage"
        );
        ensure!(
            !o.check || (!o.submit && !o.resume),
            "configuration: --check is read-only"
        );
        return super::phonon_import::command(&o.config, source, o.check, o.submit, o.resume);
    }
    if let Some(source) = &o.import_work {
        return super::workspace::import_legacy(&o.config, source);
    }
    if o.migrate_state {
        return super::run_state::migrate(&super::config::Config::load(&o.config)?, &o.config);
    }
    if let Some(work) = &o.work {
        super::run_state::ready(work)?;
    }
    let numbered =
        if !saved_results_only && o.config.is_file() && o.work.as_ref().is_none_or(|w| super::layout::enabled(w)) {
            super::config::Config::load(&o.config)?.layout.as_deref() == Some("numbered")
        } else {
            false
        };
    if numbered
        && !o.probe
        && o.import.is_none()
        && !o.collect
        && !o.plot
        && !o.results_check
        && o.export_comparison.is_none()
    {
        use super::stages::Step;
        ensure!(
            !o.all || phase == Phase::Phonon,
            "input_conflict: --all is managed only by epw_phonon"
        );
        ensure!(
            !o.resume || o.submit || o.run,
            "required: --resume requires -s or -r"
        );
        let target = phase.target(o.stage)?;
        let cfg = super::config::Config::load(&o.config)?;
        super::run_state::ready(&cfg.work_dir)?;
        if o.status {
            if o.json {
                status::print_json(&super::workspace::report(&cfg)?);
                return Ok(());
            }
            return super::workspace::status(&cfg);
        }
        if o.check {
            if target == Step::PathCoupling { crate::path_coupling::request::load(&cfg)?; }
            for s in super::stages::execution_steps(&cfg, target) {
                if s == target || !super::stages::reusable(&cfg, s)? {
                    super::parallelism::preflight(&cfg, s, false)?;
                }
            }
            if o.json {
                status::print_json(
                    &serde_json::json!({"operation_status":"ok","workflow_status":"configured","workflow_complete":false,"checks":["configuration","input_files","program_paths","mpi_pool_image"]}),
                );
            } else {
                println!("operation_status: ok\nworkflow_status: configured");
            }
            return Ok(());
        }
        if o.submit {
            if matches!(target, Step::Scf | Step::Nscf | Step::Electronic | Step::Phonon | Step::Wannier | Step::Coarse | Step::Fine | Step::PathCoupling) {
                return super::workspace::start_stage(&o.config, target, o.resume);
            }
            return super::native_workspace::advance(&o.config, target, true, o.resume);
        }
        if o.run {
            return super::workspace::start_allocated(&o.config, target, o.resume);
        }
        if matches!(target, Step::Scf | Step::Nscf | Step::Electronic | Step::Phonon | Step::Wannier | Step::Coarse | Step::Fine | Step::PathCoupling) && !o.all {
            return super::workspace::prepare_stage(&o.config, target, false, false);
        }
        super::native_workspace::advance(
            &o.config,
            if o.all {
                Step::Superconductivity
            } else {
                target
            },
            false,
            false,
        )?;
        return Ok(());
    }
    ensure!(
        o.stage.is_none(),
        "input_conflict: --stage requires the current layout='numbered' configuration"
    );
    if o.submit && !o.probe && o.work.is_none() {
        super::config::Config::load(&o.config)?;
    }
    ensure!(!o.submit || o.probe,
        "migration_required: new native submissions require layout='numbered'; set a new work_dir and explicitly import the old workspace with --import-work; internal-executor wrapper scripts cannot be submitted");
    let work = || o.work.clone().context("required: this operation requires -w/--work");
    let results = || o.results.clone().context("required: this operation requires --results");
    if o.all || o.submit_chain {
        ensure!(
            phase == Phase::Phonon,
            "input_conflict: chain scripts are managed only by epw_phonon"
        );
        if o.submit_chain {
            return super::chain::submit(&work()?);
        }
        let path = super::chain::generate(&o.config)?;
        println!("script: {}\nworkflow_complete: false", path.display());
        return Ok(());
    }
    let maintenance = o.check
        || o.prepare_only
        || o.status
        || o.import.is_some()
        || o.collect
        || o.plot
        || o.results_check
        || o.export_comparison.is_some();
    ensure!(
        !maintenance || (!o.submit && !o.run && !o.resume),
        "input_conflict: read-only, import or preparation operations cannot execute/submit/resume simultaneously"
    );
    ensure!(!o.refresh || o.status, "required: --refresh requires --status");
    ensure!(
        !o.resume || o.submit || o.run,
        "required: --resume requires -s or -r"
    );
    if let Some(attempt) = o.execute_attempt {
        return workflow::execute_phase(&work()?, &attempt, phase.boundary());
    }
    if o.run_script {
        return workflow::run_generated(&work()?, phase.boundary());
    }
    let command = if o.check {
        if let Some(work) = o.work {
            match phase {
                Phase::Phonon => EpwCommand::QeData {
                    command: crate::qe_data::cli::QeDataCommand::Check { work, json: o.json },
                },
                Phase::Wannier => EpwCommand::Interpolation {
                    command: crate::interpolation::cli::InterpolationCommand::Check {
                        work,
                        json: o.json,
                    },
                },
                Phase::Superconductivity => EpwCommand::Superconductivity {
                    command: crate::superconductivity::cli::SuperconductivityCommand::Check {
                        work,
                        json: o.json,
                    },
                },
            }
        } else {
            EpwCommand::Check {
                config: o.config,
                json: o.json,
            }
        }
    } else if o.prepare_only {
        EpwCommand::Prepare { config: o.config }
    } else if o.status {
        EpwCommand::Status {
            work: work()?,
            refresh: o.refresh,
            json: o.json,
        }
    } else if o.probe {
        EpwCommand::Probe {
            config: o.config,
            submit: o.submit,
            require_allocation: o.run,
        }
    } else if let Some(source) = o.import {
        match phase {
            Phase::Phonon => EpwCommand::QeData {
                command: crate::qe_data::cli::QeDataCommand::Import {
                    config: o.config,
                    source,
                },
            },
            Phase::Wannier => EpwCommand::Interpolation {
                command: crate::interpolation::cli::InterpolationCommand::Import {
                    config: o.config,
                    source,
                },
            },
            Phase::Superconductivity => EpwCommand::Superconductivity {
                command: crate::superconductivity::cli::SuperconductivityCommand::Import { source },
            },
        }
    } else if let Some(source) = o.export_comparison {
        ensure!(
            phase == Phase::Wannier,
            "input_conflict: comparison-source export belongs to epw_wannier"
        );
        EpwCommand::Interpolation {
            command: crate::interpolation::cli::InterpolationCommand::ExportComparison {
                source,
                output: o.output.context("required: --output required")?,
            },
        }
    } else if o.collect || o.plot || o.results_check {
        ensure!(
            phase != Phase::Phonon || (o.plot && o.results.is_some()) || (o.results_check && o.results.is_some()),
            "input_conflict: phase one plotting requires explicit saved results"
        );
        if o.collect && o.json {
            return crate::delivery::cli::run(crate::delivery::cli::DeliveryCommand::Collect {
                work: work()?,
                json: true,
            });
        }
        if o.collect {
            EpwCommand::Collect {
                work: work()?,
                output: o.output,
            }
        } else if o.plot {
            EpwCommand::Plot {
                results: results()?,
                output: o.output,
                formats: o.formats,
            }
        } else {
            EpwCommand::Results {
                command: ResultsCommand::Check {
                    results: results()?,
                    json: o.json,
                },
            }
        }
    } else {
        if o.resume {
            return workflow::resume_phase_with_mpi(
                &work()?,
                phase.boundary(),
                o.submit,
                o.run,
                None,
            );
        }
        if o.submit || o.run {
            return workflow::start_phase(&o.config, phase.boundary(), o.submit);
        }
        let path = workflow::generate_phase(&o.config, phase.boundary())?;
        println!("script: {}\nworkflow_complete: false", path.display());
        return Ok(());
    };
    cli::dispatch_command(command)
}

/// 只重绘目标阶段，绝不通过 refresh_post 补算原生后处理或上游数据。
fn redraw_stage(cfg: &super::config::Config, stage: super::stages::Step) -> Result<()> {
    use super::stages::Step;
    let output = super::stage_results::root(cfg).join(stage.directory(cfg).file_name().unwrap());
    let mut failures=Vec::new();
    let mut draw=|name:&str,result:Result<()>| {
        if let Err(error)=result {
            let reason=format!("{} / {name}: {error:#}",stage.name());
            eprintln!("Warning: plot: {reason}");
            failures.push(reason);
        }
    };
    match stage {
        Step::Scf | Step::Nscf => draw("band ranges",super::band_ranges::redraw_workspace(cfg, stage)),
        Step::Electronic | Step::Wannier => {
            let mut diagnostic_only=false;
            let combined=(|| {
                if super::combined_plot::redraw_stage(cfg, stage)?.is_none() {
                    if stage==Step::Electronic {
                        return super::workspace_qe_plot::redraw_electronic(cfg);
                    }
                    diagnostic_only=true;
                    eprintln!("Warning: plot: saved electronic bands and DOS unavailable; redrawing existing Wannier diagnostics");
                }
                Ok(())
            })();
            draw("electronic combinations",combined);
            if stage == Step::Electronic {
                draw("band ranges",super::band_ranges::redraw_workspace(cfg, stage));
            } else if diagnostic_only || stage.directory(cfg).join("diagnostics").is_dir() {
                draw("Wannier diagnostics",super::wannier_diagnostics::generate(cfg).map(|path| {
                    println!("diagnostic_plots: {}",path.display());
                }));
            }
        }
        Step::Phonon => {
            draw("phonon combination",if output.join("phonon.plot.json").is_file() {
                super::combined_plot::redraw(&output.join("phonon.plot.json"))
            } else {super::workspace_qe_plot::redraw_phonon(cfg)});
            let epc=output.join("qe-epc.plot.json");
            if epc.is_file() {
                draw("QE EPC and Tc",crate::qe_data::epc_plot::redraw(&epc,&cfg.plot.formats));
            } else if stage.directory(cfg).join("tc/completed.json").is_file() {
                draw("QE EPC and Tc",Err(anyhow::anyhow!("required: saved QE EPC plot data missing: {}",epc.display())));
            }
        }
        Step::Coarse => {
            draw("independent phonon data",crate::interpolation::phonon_comparison::export_existing(cfg));
            draw("phonon dispersion",crate::interpolation::phonon_comparison::redraw(cfg));
            draw("real-space decay",if output.join("decay.plot.json").is_file() {
                crate::delivery::decay::redraw(&output)
            } else {crate::delivery::decay::collect(&stage.directory(cfg).join("epw_coarse.in"),&output)});
        }
        Step::PathCoupling => return crate::path_coupling::plot::redraw(cfg),
        Step::Fine => {
            let report=crate::superconductivity::plot::plot_fine_existing(
                &cfg.work_dir,&super::stage_results::root(cfg),&cfg.plot.formats()?,
            )?;
            let dos=crate::interpolation::fine_phdos::plot_existing(cfg)?;
            ensure!(!report.files.is_empty() || !dos.is_empty(),"required: no usable fine-grid spectrum or phonon frequency data in {}",stage.directory(cfg).display());
            println!("fine_grid_plots: {}\nplot_warnings: {}",report.files.len(),report.warnings.len());
            println!("phonon_dos_plots: {}",dos.len());
        }
        Step::Superconductivity => {
            let report = crate::superconductivity::plot::plot_existing(
                &cfg.work_dir, &super::stage_results::root(cfg), &cfg.plot.formats()?,
            )?;
            ensure!(!report.files.is_empty(), "required: no usable superconductivity plot data in {}", stage.directory(cfg).display());
            println!("superconductivity_plots: {}\nplot_warnings: {}", report.files.len(), report.warnings.len());
        }
    }
    ensure!(failures.is_empty(),"plot_failed: {}",failures.join("; "));
    super::readable_state::update(&cfg.work_dir, stage, |doc| {
        doc.remove("Plot failure");
        Ok(())
    })?;
    println!("plots: {}", output.display());
    Ok(())
}

#[cfg(test)]
mod plot_options_tests {
    use super::*;
    #[test]
    fn superconductivity_plot_flags_and_conflicts() {
        assert!(Options::try_parse_from(["epw_superconductivity","--skip-plot"]).unwrap().skip_plot);
        assert!(Options::try_parse_from(["epw_superconductivity","--plot-only"]).unwrap().plot_only);
        assert!(Options::try_parse_from(["epw_superconductivity","--plot-only","--skip-plot"]).is_err());
    }
}
