//! 已有来源的提交前准备与内部 worker 消费；身份仍由原有分配回执约束。
use super::{config::Config, layout, reuse_files, stages::Step};
use anyhow::Result;
use std::{cell::RefCell, path::{Path, PathBuf}};

thread_local! { static TARGETS: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) }; }

pub(crate) struct Consume(Vec<PathBuf>);
impl Consume {
    /// 只由已核验回执的隐藏入口进入；公开 -r 不受 Slurm 环境变量影响。
    pub(crate) fn enter(targets: Vec<PathBuf>) -> Self {
        Self(TARGETS.with(|v| v.replace(targets)))
    }
}
impl Drop for Consume {
    fn drop(&mut self) { TARGETS.with(|v| { v.replace(std::mem::take(&mut self.0)); }); }
}
pub(crate) fn consuming(dir: &Path) -> bool {
    TARGETS.with(|v| v.borrow().iter().any(|p| p == dir))
}
pub(crate) fn internal() -> bool { TARGETS.with(|v| !v.borrow().is_empty()) }

/// 静态交接仍使用唯一文件选择、复制和相对链接实现，不在这里核验原始载荷。
pub(crate) fn stage(cfg: &Config, step: Step) -> Result<()> {
    let dir = step.directory(cfg);
    match step {
        Step::Nscf => reuse_files::electronic(cfg, &layout::path(&cfg.work_dir, "scf/snapshot"), &dir.join("out"), false)?,
        Step::Phonon => {
            if super::workspace_science::partial_phonon(cfg)?.is_none() {
                let target = if cfg.phonon.mode == super::config::PhMode::Nosplit {dir} else {layout::path(&cfg.work_dir, "ph_init")};
                reuse_files::electronic(cfg, &layout::path(&cfg.work_dir, "scf/snapshot"), &target.join("out"), true)?;
            }
        }
        Step::Wannier => {
            reuse_files::electronic(cfg, &layout::path(&cfg.work_dir, "nscf/out"), &dir.join("out"), true)?;
            electronic_reference(cfg);
        }
        Step::Coarse => {
            crate::interpolation::coarse::stage_native(cfg)?;
            phonon_reference(cfg);
        }
        Step::Fine => {
            let structure = crate::qe_data::qe_config::QeSettings::from_config(cfg)?;
            let epw = crate::interpolation::epw_config::EpwConfig::from_config(cfg)?.with_species(&structure.cell.elements)?;
            let dir = crate::interpolation::fine::directory(cfg)?;
            // 已准备或失败的组交由原 attempt 继续／清理，不提前覆盖旧科学。
            if super::native_jobs::empty_execution_directory(&dir)? {
                crate::interpolation::fine::prepare_fine_at(&epw,&cfg.work_dir,&dir,cfg.interpolation.phonon_smearings_mev[0])?;
            }
        }
        _ => (),
    }
    Ok(())
}

pub(crate) fn phonon_reference(cfg: &Config) {
    if cfg.kpath.is_some() && !internal() {
        let ph = Step::Phonon.directory(cfg);
        reuse_files::report(&cfg.work_dir, [ph.join(format!("{}.phband.freq",cfg.qe.prefix))].into_iter().filter(|p| p.is_file()));
    }
}
pub(crate) fn electronic_reference(cfg: &Config) {
    // 电子比较读取已有 QE 路径和均匀网格；新 Wannier 产物在生成之后接用。
    if !internal() {
        reuse_files::report(&cfg.work_dir, [crate::interpolation::electronic_sampling::xml(cfg),
            Step::Electronic.directory(cfg).join(format!("qe_eband/out/{}.save/data-file-schema.xml",cfg.qe.prefix))].into_iter().filter(|p| p.is_file()));
    }
}
