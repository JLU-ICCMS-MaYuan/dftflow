//! 第 8 步独立绘图；图表失败只记录警告，不改变科学结果或完成状态。
pub mod coupling;
pub mod dos;
pub mod gap_frequency;
pub mod gap_k;
mod gap_states;
pub mod gap_temperature;
pub mod io;
use crate::foundation::config::Config;
use anyhow::{ensure, Context, Result};
pub use qf_config::PlotFormat;
use qf_plot::superconductivity::Panel;
use rayon::prelude::*;
use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

thread_local! { static SKIP: Cell<bool> = const { Cell::new(false) }; }
/// CLI 当前调用内禁用自动绘图，不修改配置或后续调用。
pub fn set_skip(skip: bool) {
    SKIP.set(skip);
}
pub(crate) fn skipped() -> bool {
    SKIP.get()
}

#[derive(Debug, Default)]
pub struct DataFiles {
    pub lambda_pairs: Option<PathBuf>,
    pub lambda_k_pairs: Option<PathBuf>,
    pub a2f: Option<PathBuf>,
    pub imag_aniso: Vec<PathBuf>,
    pub pade_aniso: Vec<PathBuf>,
    pub pade_iso: Vec<PathBuf>,
    pub aniso_gap0: Vec<PathBuf>,
    pub imag_iso: Vec<PathBuf>,
    pub qdos: Vec<PathBuf>,
    pub point_records: Vec<PathBuf>,
    pub epw_output: Option<PathBuf>,
}
impl DataFiles {
    /// 只扫描当前方法目录，不按 MgB2 硬编码前缀；source.a2f 优先级低于原生谱。
    pub fn scan(dir: &Path) -> Result<Self> {
        let mut data = Self::default();
        let mut entries = fs::read_dir(dir)?
            .map(|e| e.map(|e| e.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        entries.sort();
        for path in entries {
            if !path.is_file() {
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy();
            if name.starts_with("point-") && name.ends_with(".json") {
                data.point_records.push(path);
            } else if name.ends_with(".lambda_pairs") {
                data.lambda_pairs = Some(path);
            } else if name.ends_with(".lambda_k_pairs") {
                data.lambda_k_pairs = Some(path);
            } else if name.ends_with(".a2f") {
                if name != "source.a2f" || data.a2f.is_none() {
                    data.a2f = Some(path);
                }
            } else if name.contains(".imag_aniso_gap0_") && io::temperature(&path).is_ok() {
                data.aniso_gap0.push(path);
            } else if name.contains(".imag_aniso_")
                && !name.contains(".imag_aniso_gap_FS_")
                && io::temperature(&path).is_ok()
            {
                data.imag_aniso.push(path);
            } else if name.contains(".pade_aniso_")
                && !name.contains(".pade_aniso_gap0_")
                && io::temperature(&path).is_ok()
            {
                data.pade_aniso.push(path);
            } else if name.contains(".imag_iso_") && io::temperature(&path).is_ok() {
                data.imag_iso.push(path);
            } else if name.contains(".pade_iso_") && io::temperature(&path).is_ok() {
                data.pade_iso.push(path);
            } else if name.contains(".qdos_") && io::temperature(&path).is_ok() {
                data.qdos.push(path);
            } else if name == "epw1.out" || (name == "epw.out" && data.epw_output.is_none()) {
                data.epw_output = Some(path);
            }
        }
        // source.a2f 链接已经明确选择了谱来源，只读取同前缀伴随分布，不搜索其他网格。
        if let Some(spectrum) = &data.a2f {
            if fs::symlink_metadata(spectrum)?.file_type().is_symlink() {
                let source = fs::canonicalize(spectrum)?;
                for (file, extension) in [
                    (&mut data.lambda_pairs, "lambda_pairs"),
                    (&mut data.lambda_k_pairs, "lambda_k_pairs"),
                ] {
                    let candidate = source.with_extension(extension);
                    if file.is_none() && candidate.is_file() {
                        *file = Some(candidate);
                    }
                }
            }
        }
        for files in [
            &mut data.imag_aniso,
            &mut data.pade_aniso,
            &mut data.pade_iso,
            &mut data.aniso_gap0,
            &mut data.imag_iso,
            &mut data.qdos,
        ] {
            files.sort_by(|a, b| {
                io::temperature(a)
                    .unwrap_or(f64::INFINITY)
                    .total_cmp(&io::temperature(b).unwrap_or(f64::INFINITY))
            });
        }
        Ok(data)
    }
    fn has_data(&self) -> bool {
        self.a2f.is_some()
            || !self.imag_aniso.is_empty()
            || !self.pade_aniso.is_empty()
            || !self.pade_iso.is_empty()
            || !self.aniso_gap0.is_empty()
            || !self.imag_iso.is_empty()
            || !self.qdos.is_empty()
            || !self.point_records.is_empty()
    }
}
#[derive(Debug, Default)]
pub struct PlotReport {
    pub files: Vec<PathBuf>,
    pub warnings: Vec<String>,
}

pub struct PlotTask {
    pub work_dir: PathBuf,
    pub result_dir: PathBuf,
    pub data: DataFiles,
    pub formats: Vec<PlotFormat>,
    messages: Mutex<Vec<String>>,
}
impl PlotTask {
    /// result_dir 为当前方法的最终输出目录；默认仅写 SVG。
    pub fn from_work_dir(work_dir: &Path, result_dir: PathBuf) -> Result<Self> {
        Ok(Self {
            work_dir: work_dir.into(),
            result_dir,
            data: DataFiles::scan(work_dir)?,
            formats: vec![PlotFormat::Svg],
            messages: Mutex::new(vec![]),
        })
    }
    /// 保留第 8 步之后的完整相对层级；拒绝不属于该阶段的输入路径。
    pub fn mirror_to_results(work_dir: &Path, results: &Path) -> Result<Self> {
        let stage = work_dir
            .ancestors()
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n == "8.epw-superconductivity")
            })
            .context("plot input must be inside 8.epw-superconductivity")?;
        let relative = work_dir.strip_prefix(stage)?;
        ensure!(
            method_relative(relative),
            "plot input must be a method directory inside 8.epw-superconductivity"
        );
        Self::from_work_dir(
            work_dir,
            results.join("8.epw-superconductivity").join(relative),
        )
    }
    pub(super) fn warn(&self, message: impl Into<String>) {
        let message = message.into();
        eprintln!("Warning: superconductivity plot: {message}");
        self.messages
            .lock()
            .unwrap()
            .push(format!("Warning: {message}"));
    }
    pub(super) fn load<T>(
        &self,
        path: &Path,
        parser: impl FnOnce(&Path) -> Result<T>,
    ) -> Option<T> {
        match parser(path) {
            Ok(data) => {
                self.messages
                    .lock()
                    .unwrap()
                    .push(format!("read: {}", path.display()));
                Some(data)
            }
            Err(error) => {
                self.warn(format!("{}: {error:#}", path.display()));
                None
            }
        }
    }
    /// 各图独立并行；日志在全部线程结束后一次写入，缺失或损坏数据不传播至科学流程。
    pub fn execute(&self) -> Result<PlotReport> {
        self.execute_jobs(&[
            ("coupling_strength", coupling::plot_coupling_triple),
            ("gap_imaginary_real", gap_frequency::plot_gap_imaginary_real),
            ("aniso_gap_vs_T", gap_temperature::plot_aniso_gap_vs_t),
            ("iso_gap_vs_T", gap_temperature::plot_iso_gap_vs_t),
            ("superconducting_dos", dos::plot_superconducting_dos),
            ("gap_aniso_k", gap_k::plot_gap_aniso_k),
        ])
    }
    /// 第 7 步只画已有谱及耦合分布，不请求第 8 步的能隙或 DOS。
    pub fn execute_coupling(&self) -> Result<PlotReport> {
        self.execute_jobs(&[("coupling_strength", coupling::plot_coupling_triple)])
    }
    fn execute_jobs(
        &self,
        jobs: &[(&str, fn(&PlotTask) -> Result<Option<Vec<Panel>>>)],
    ) -> Result<PlotReport> {
        ensure!(!self.formats.is_empty(), "plot formats cannot be empty");
        fs::create_dir_all(&self.result_dir)?;
        // 独立线程池最多五路，防止宿主线程数放大 PDF 转换内存。
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(jobs.len().min(5))
            .build()?;
        let files = pool.install(|| {
            jobs.par_iter()
                .flat_map(|(name, draw)| {
                    let result = (|| {
                        let Some(panels) = draw(self)? else {
                            return Ok(vec![]);
                        };
                        let base = self.result_dir.join(name);
                        let saved = qf_plot::superconductivity::save(
                            base.to_str().context("non-UTF8 output path")?,
                            &self.formats,
                            &panels,
                        )?;
                        for format in &self.formats {
                            if !saved
                                .iter()
                                .any(|p| p.ends_with(&format!(".{}", format.extension())))
                            {
                                self.warn(format!("{name}: {} output failed", format.extension()));
                            }
                        }
                        Ok::<_, anyhow::Error>(
                            saved.into_iter().map(PathBuf::from).collect::<Vec<_>>(),
                        )
                    })();
                    match result {
                        Ok(paths) => paths,
                        Err(e) => {
                            self.warn(format!("{name}: {e:#}"));
                            vec![]
                        }
                    }
                })
                .collect::<Vec<_>>()
        });
        let mut messages = self.messages.lock().unwrap().clone();
        messages.sort();
        messages.dedup();
        let warnings = messages
            .iter()
            .filter(|s| s.starts_with("Warning:"))
            .cloned()
            .collect();
        messages.extend(files.iter().map(|p| format!("saved: {}", p.display())));
        fs::write(self.result_dir.join("plot.log"), messages.join("\n") + "\n")?;
        Ok(PlotReport { files, warnings })
    }
}
/// 编号参数组内的方法目录；有界兼容旧的直接方法子目录，根目录不绘图。
pub(crate) fn method_relative(path: &Path) -> bool {
    let parts: Vec<_> = path.components().collect();
    let method = |part: &std::path::Component<'_>| {
        part.as_os_str()
            .to_str()
            .is_some_and(|name| name.starts_with("iso-") || name.starts_with("aniso-"))
    };
    match parts.as_slice() {
        [leaf] => method(leaf),
        [group, leaf] => {
            method(leaf)
                && group
                    .as_os_str()
                    .to_str()
                    .and_then(|name| name.split_once('.'))
                    .is_some_and(|(number, _)| !number.is_empty() && number.parse::<u64>().is_ok())
        }
        _ => false,
    }
}
/// 用方法和 μc 标注参数组，避免完整目录名遮挡相邻子图。
pub(super) fn parameter_title(dir: &Path) -> String {
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    let label = name.split("-Tc").next().unwrap_or(&name);
    label.replace("-mu", ", μc = ")
}
/// 第 7 步的显式请求覆盖所有已保存参数组，不由当前输入筛掉旧组。
pub fn plot_fine_existing(
    work_root: &Path,
    results: &Path,
    formats: &[PlotFormat],
) -> Result<PlotReport> {
    let stage = work_root.join("7.epw-fine");
    let mut dirs = vec![stage.clone()];
    for entry in fs::read_dir(&stage)? {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && entry
                .file_name()
                .to_string_lossy()
                .split_once('.')
                .is_some_and(|(n, _)| n.parse::<u64>().is_ok())
        {
            dirs.push(entry.path());
        }
    }
    dirs.sort();
    let mut report = PlotReport::default();
    for dir in dirs {
        let mut task = PlotTask::from_work_dir(
            &dir,
            results.join("7.epw-fine").join(dir.strip_prefix(&stage)?),
        )?;
        if dir == stage && task.data.a2f.is_none() {
            continue;
        }
        task.formats = formats.into();
        match task.execute_coupling() {
            Ok(r) => {
                report.files.extend(r.files);
                report.warnings.extend(r.warnings);
            }
            Err(error) => {
                let message = format!("{}: {error:#}", dir.display());
                eprintln!("Warning: fine-grid plot: {message}");
                report.warnings.push(message);
            }
        }
    }
    Ok(report)
}
/// 扫描第 8 步，手动模式不要求清单完成，也不加载或验证科学程序、赝势。
pub fn plot_existing(
    work_root: &Path,
    results: &Path,
    formats: &[PlotFormat],
) -> Result<PlotReport> {
    let stage = work_root.join("8.epw-superconductivity");
    ensure!(
        stage.is_dir(),
        "missing plot data directory: {}",
        stage.display()
    );
    let mut dirs = vec![stage.clone()];
    let mut report = PlotReport::default();
    while let Some(dir) = dirs.pop() {
        let data = DataFiles::scan(&dir)?;
        if method_relative(dir.strip_prefix(&stage)?) && data.has_data() {
            let mut task = PlotTask::mirror_to_results(&dir, results)?;
            task.formats = formats.into();
            match task.execute() {
                Ok(r) => {
                    report.files.extend(r.files);
                    report.warnings.extend(r.warnings);
                }
                Err(e) => {
                    let message = format!("{}: {e:#}", dir.display());
                    eprintln!("Warning: superconductivity plot: {message}");
                    report.warnings.push(message);
                }
            }
        }
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() && dir.strip_prefix(&stage)?.components().count() < 2 {
                dirs.push(entry.path());
            }
        }
    }
    Ok(report)
}
/// 自动绘图由第 8 步完成边界调用；所有出图错误仅作为警告返回。
pub fn auto_plot(cfg: &Config) {
    if SKIP.get() {
        return;
    }
    if let Err(error) = auto_plot_once(cfg) {
        eprintln!("Warning: superconductivity plot: {error:#}");
    }
}

/// 首次自动绘图按当前科学批次登记；已尝试的成功／失败均不自动重试。
fn auto_plot_once(cfg: &Config) -> Result<()> {
    use crate::foundation::{readable_state as log, stages::Step};
    let _guard = log::DirectoryGuard::acquire(&cfg.work_dir)?;
    let doc = log::read(&cfg.work_dir, Step::Superconductivity)?;
    let batch = doc.get("Stage", "Batch").unwrap_or("existing").to_owned();
    if doc.get("Automatic plotting", "Batch") == Some(batch.as_str()) {
        match doc.get("Automatic plotting", "Status") {
            Some("running" | "completed" | "completed with warnings") => return Ok(()),
            Some("failed") => {
                eprintln!(
                    "Warning: superconductivity plot: {}; automatic retry disabled; use --plot",
                    doc.get("Automatic plotting", "Reason")
                        .unwrap_or("previous attempt failed")
                );
                return Ok(());
            }
            _ => (),
        }
    }
    log::update(&cfg.work_dir, Step::Superconductivity, |d| {
        d.remove("Automatic plotting");
        d.set("Automatic plotting", "Batch", &batch);
        d.set("Automatic plotting", "Status", "running");
        Ok(())
    })?;
    let result = (|| -> Result<(PlotReport, bool)> {
        let formats = cfg.plot.formats()?;
        let results = crate::foundation::stage_results::root(cfg);
        if cfg.superconductivity.task != crate::foundation::config::SuperconductivityTask::Gap {
            return plot_existing(&cfg.work_dir, &results, &formats).map(|report| {
                let failed = report.files.is_empty() && !report.warnings.is_empty();
                (report, failed)
            });
        }
        let mut report = PlotReport::default();
        let mut failed = false;
        for mode in [
            crate::foundation::config::Mode::Iso,
            crate::foundation::config::Mode::Aniso,
        ] {
            if cfg.superconductivity.mode != crate::foundation::config::Mode::Both
                && cfg.superconductivity.mode != mode
            {
                continue;
            }
            let dir = Step::Superconductivity
                .directory(cfg)
                .join(super::batch::interpolation_params_directory(cfg))
                .join(super::batch::directory_name(cfg, mode));
            match PlotTask::mirror_to_results(&dir, &results).and_then(|mut task| {
                task.formats = formats.clone();
                task.execute()
            }) {
                Ok(r) => {
                    report.files.extend(r.files);
                    report.warnings.extend(r.warnings);
                }
                Err(error) => {
                    failed = true;
                    let message = format!("{}: {error:#}", dir.display());
                    eprintln!("Warning: superconductivity plot: {message}");
                    report.warnings.push(message);
                }
            }
        }
        ensure!(
            !report.files.is_empty() || !report.warnings.is_empty(),
            "required: no usable superconductivity plot data"
        );
        Ok((report, failed))
    })();
    log::update(&cfg.work_dir, Step::Superconductivity, |d| {
        match &result {
            Ok((report, failed)) => {
                d.set(
                    "Automatic plotting",
                    "Status",
                    if *failed {
                        "failed"
                    } else if report.warnings.is_empty() {
                        "completed"
                    } else {
                        "completed with warnings"
                    },
                );
                d.set("Automatic plotting", "Files", report.files.len());
                if !report.warnings.is_empty() {
                    d.set("Automatic plotting", "Reason", report.warnings.join("; "));
                }
            }
            Err(error) => {
                d.set("Automatic plotting", "Status", "failed");
                d.set("Automatic plotting", "Reason", format!("{error:#}"));
            }
        }
        Ok(())
    })?;
    let (report, _) = result?;
    println!(
        "superconductivity_plots: {}\nplot_warnings: {}",
        report.files.len(),
        report.warnings.len()
    );
    Ok(())
}

/// --plot-only 只读取根级路径及绘图格式，避免引发配置备份、程序检查或任务提交。
pub fn plot_config(path: &Path) -> Result<PlotReport> {
    let text = fs::read_to_string(path)?;
    let doc: toml::Value = toml::from_str(&text)?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let work = doc
        .get("work_dir")
        .and_then(|v| v.as_str())
        .unwrap_or("run");
    let work = parent.join(work);
    let section: qf_config::PlotSection = doc
        .get("plot")
        .map(|p| p.clone().try_into())
        .transpose()?
        .unwrap_or_default();
    let formats = section.validate_formats()?;
    ensure!(
        work.is_dir(),
        "required: existing plot workspace missing: {}",
        work.display()
    );
    let _guard = crate::foundation::readable_state::DirectoryGuard::acquire(&work)?;
    plot_existing(&work, &work.join("results"), &formats)
}
