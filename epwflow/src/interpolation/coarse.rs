//! EPW 内置 Wannier 化与粗网格，消费已逐文件核验的 F2 原生数据。
use super::super::foundation::{stage::Backend, store, scientific_logs};
use super::{
    epw_config::EpwConfig,
    manifest::{Artifact, CoarseData},
    restart,
};
use crate::qe_data::{manifest::QeManifest, save};
use anyhow::{ensure, Context, Result};
use std::{fs, path::Path};

#[derive(Debug, Clone)]
pub struct CoarseResult {
    pub kpoints: usize,
    pub qpoints: usize,
    pub nwann: usize,
    pub artifacts: Vec<Artifact>,
}

pub fn stage_f2(f2: &QeManifest, work: &Path) -> Result<()> {
    f2.verify()?;
    let dir = crate::foundation::layout::path(&work, "coarse");
    ensure!(
        crate::foundation::native_jobs::empty_execution_directory(&dir)?
            || (crate::foundation::layout::enabled(work)
                && !dir.join("out").exists()
                && !scientific_logs::output(&dir, "epw_coarse").exists()),
        "input_conflict: The coarse grid target is in place. Keep it on site"
    );
    let states = f2.states.as_ref().context("data_invalid: Missing F2 NSCF")?;
    if crate::foundation::layout::enabled(work) {
        crate::foundation::workspace_data::stage_electronic_work(
            states.wavefunctions.parent().context("NSCF root missing")?,&dir.join("out"),&states.wavefunctions.file_stem().context("NSCF prefix missing")?.to_string_lossy())?;
    } else {
        save::copy_tree(states.wavefunctions.parent().context("NSCF root missing")?,&dir.join("out"))?;
        let ph_dir=f2.phonon_files.first().context("PH data missing")?.dyn_file.parent().context("PH root missing")?;
        save::copy_tree(ph_dir,&dir.join("save"))?;
    }
    if crate::foundation::layout::enabled(work) {
        let source = work.join("5.epw-wannier");
        let completion = crate::foundation::stages::completion(
            &crate::qe_data::direct::current(work)?,
            crate::foundation::stages::Step::Wannier,
        )?;
        completion.verify()?;
        let prefix = states
            .wavefunctions
            .file_stem()
            .context("data_invalid: NSCF No prefix")?
            .to_string_lossy();
        for suffix in ["ukk", "wout", "bvec", "mmn"] {
            let name = format!("{prefix}.{suffix}");
            if qf_io::epw_payload::unchecked(&source.join(&name)) {
                crate::foundation::workspace_data::link(&source.join(&name), &dir.join(&name))?;
                continue;
            }
            let identity = completion
                .outputs
                .iter()
                .find(|id| id.path == source.join(&name))
                .with_context(|| {
                    format!("input_conflict: Wannier The receipt was not tied {name},It has to be rebuilt by a public order 5 Step")
                })?;
            identity.verify()?;
            crate::foundation::workspace_data::link(&source.join(&name),&dir.join(&name))?;
        }
    }
    f2.verify()
}

pub fn run_epw(
    epw_cfg: &EpwConfig,
    dir: &Path,
    input_name: &str,
    launcher: &[String],
    backend: Backend,
) -> Result<()> {
    ensure!(
        backend == Backend::Local,
        "allocation: EPW To be in F1 Synchronize in registered distribution"
    );
    let program = &epw_cfg.cfg.programs.epw;
    crate::foundation::parallelism::check_epw_images(&program.args)?;
    let stem = Path::new(input_name).file_stem().and_then(|s| s.to_str())
        .context("configuration: EPW Enter missing master name")?;
    crate::foundation::workspace::native_script(
        program,
        &dir.join(input_name),
        dir,
        launcher,
        stem,
        false,
        false,
    )?;
    let mut cmd = launcher.to_vec();
    cmd.push(program.path.to_string_lossy().into_owned());
    cmd.extend(program.args.clone());
    cmd.extend([
        "-inp".into(),
        dir.join(input_name).to_string_lossy().into_owned(),
    ]);
    let report = super::super::foundation::process::run_report_named(&cmd, dir, stem)?;
    if !crate::foundation::native_jobs::enabled() {
        report.copy_logs(dir, stem)?;
    }
    let output = if crate::foundation::native_jobs::enabled() {
        report.stdout_path.clone()
    } else { dir.join(format!("{stem}.out")) };
    ensure!(
        report.exit_status == Some(0),
        "execution_failed: EPW Quit Status {:?}",
        report.exit_status
    );
    super::native::checked_log(&fs::read_to_string(output)?, 0)
}

pub fn run_coarse(
    epw_cfg: &EpwConfig,
    work: &Path,
    launcher: &[String],
    backend: Backend,
) -> Result<CoarseResult> {
    prepare_coarse(epw_cfg, work)?;
    let dir = crate::foundation::layout::path(work, "coarse");
    if !crate::foundation::layout::enabled(work) {
        run_epw(epw_cfg, &dir, "epw_wannier.in", launcher, backend)?;
    }
    run_epw(
        epw_cfg,
        &crate::foundation::layout::path(&work, "coarse"),
        "epw_coarse.in",
        launcher,
        backend,
    )?;
    collect_coarse(work, epw_cfg)
}

pub(super) fn prepare_coarse(epw_cfg: &EpwConfig, work: &Path) -> Result<()> {
    let dir = crate::foundation::layout::path(&work, "coarse");
    ensure!(
        dir.join("out").is_dir() && (crate::foundation::layout::enabled(work)||dir.join("save").is_dir()),
        "data_invalid: coarse Grid Missing native F2 Save Data"
    );
    ensure!(
        !dir.join("epw_coarse.in").exists() && !scientific_logs::output(&dir, "epw_coarse").exists(),
        "input_conflict: The coarse grid is on site"
    );
    if !crate::foundation::layout::enabled(work) {
        qf_wannier::write_selection(&dir.join("window-selection.json"), &epw_cfg.window_selection()?)?;
        epw_cfg.require_window_support()?;
    }
    if !crate::foundation::layout::enabled(work) {
        fs::write(
            dir.join("epw_wannier.in"),
            epw_cfg.native_input(
                super::epw_config::NativeStage::WannierOnly,
                "./out",
                &if crate::foundation::layout::enabled(work) {crate::foundation::workspace_data::relative(&dir,&crate::foundation::stages::Step::Phonon.directory_in(work).join("save"))?.to_string_lossy().into_owned()}else{"./save".into()},
                epw_cfg.cfg.interpolation.phonon_smearings_mev[0],
            )?,
        )?;
    }
    fs::write(
        dir.join("epw_coarse.in"),
        if crate::foundation::layout::enabled(work) { epw_cfg.coarse_model_input("./out",
            &crate::foundation::workspace_data::relative(&dir,&crate::foundation::stages::Step::Phonon.directory_in(work).join("save"))?.to_string_lossy())? } else { epw_cfg.native_input(
            super::epw_config::NativeStage::ReuseWannier,
            "./out",
            &if crate::foundation::layout::enabled(work) {crate::foundation::workspace_data::relative(&dir,&crate::foundation::stages::Step::Phonon.directory_in(work).join("save"))?.to_string_lossy().into_owned()}else{"./save".into()},
            epw_cfg.cfg.interpolation.phonon_smearings_mev[0],
        )? },
    )?;
    Ok(())
}

pub fn collect_coarse(work: &Path, epw_cfg: &EpwConfig) -> Result<CoarseResult> {
    let dir = crate::foundation::layout::path(&work, "coarse");
    let expected = epw_cfg.native_input(super::epw_config::NativeStage::ReuseWannier, "./out", &if crate::foundation::layout::enabled(work) {crate::foundation::workspace_data::relative(&dir,&crate::foundation::stages::Step::Phonon.directory_in(work).join("save"))?.to_string_lossy().into_owned()}else{"./save".into()}, epw_cfg.cfg.interpolation.phonon_smearings_mev[0])?;
    let normalize = |text: &str| { let mut lines = text.lines().filter(|line| {
        let key = line.split_once('=').map(|(k,_)|k.trim());
        !crate::foundation::layout::enabled(work) || !key.is_some_and(|k|
            ["interpolate", "nkf1", "nkf2", "nkf3", "nqf1", "nqf2", "nqf3", "filkf", "filqf"].contains(&k))
    }).map(|line| line.split('!').next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")).filter(|line|!line.is_empty()).collect::<Vec<_>>();
        lines.sort(); lines.join("\n") };
    ensure!(normalize(&fs::read_to_string(dir.join("epw_coarse.in"))?) == normalize(&expected),
        "input_conflict: The coarse grid actually entered does not match the current parameter");
    super::native::checked_log(&fs::read_to_string(scientific_logs::output(&dir, "epw_coarse"))?, 0)?;
    let cfg = epw_cfg.cfg;
    let structure = crate::qe_data::qe_config::QeSettings::from_config(cfg)?;
    let modes = structure.cell.positions.len() * 3;
    let mut paths = restart::files(
        &dir,
        &dir.join("out"),
        &cfg.qe.prefix,
        cfg.wannier.num_wann as usize,
        modes,
    )?;
    paths.extend([
        ("coarse_log".into(), scientific_logs::output(&dir, "epw_coarse")),
        ("coarse_input".into(), dir.join("epw_coarse.in")),

    ]);
    if !crate::foundation::layout::enabled(work) {
        super::wannier::check_native(&dir.join(format!("{}.wout", cfg.qe.prefix)), cfg.wannier.num_wann as usize)?;
        epw_cfg.check_native_windows(&fs::read_to_string(dir.join(format!("{}.wout", cfg.qe.prefix)))?)?;
    }
    if crate::foundation::layout::enabled(work) {
        return Ok(CoarseResult{kpoints:cfg.qe.nscf.k_grid.iter().map(|n|*n as usize).product(),qpoints:cfg.phonon.q_grid.iter().map(|n|*n as usize).product(),nwann:cfg.wannier.num_wann as usize,artifacts:Vec::new()});
    }
    let digest = if crate::foundation::layout::enabled(work) {String::new()} else {store::hash_file(&dir.join("epw_coarse.in"))?};
    let artifacts = paths
        .into_iter()
        .map(|(role, p)| {
            let identity = store::Identity::capture(&p)?;
            ensure!(qf_io::epw_payload::unchecked(&p) || identity.bytes > 0,
                "data_invalid: Empty coarse-grid product {}", p.display());
            Ok(Artifact {
                role,
                relative_path: p.strip_prefix(work)?.into(),
                byte_size: identity.bytes,
                sha256: identity.sha256,
                producer_stage: "coarse".into(),
                input_digest: digest.clone(),
                format_version: restart::FORMAT.into(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(CoarseResult {
        kpoints: cfg.qe.nscf.k_grid.iter().map(|x| *x as usize).product(),
        qpoints: cfg.phonon.q_grid.iter().map(|x| *x as usize).product(),
        nwann: cfg.wannier.num_wann as usize,
        artifacts,
    })
}

pub fn into_coarse_data(r: &CoarseResult) -> CoarseData {
    CoarseData {
        kpoints: r.kpoints,
        qpoints: r.qpoints,
        nwann: r.nwann,
        ephmat_role: "coarse_epmatwp".into(),
        artifacts: r.artifacts.clone(),
    }
}

/// 粗网格只交接实际 NSCF、PH 与 Wannier 文件，不读取来源阶段回执。
pub(crate) fn stage_native(cfg:&crate::foundation::config::Config)->Result<()> {
    let work=&cfg.work_dir;
    let dir=crate::foundation::stages::Step::Coarse.directory(cfg);
    if crate::foundation::reuse_prepare::consuming(&dir) { return Ok(()); }
    crate::foundation::reuse_files::electronic(cfg,&crate::foundation::layout::path(work,"nscf/out"),&dir.join("out"),true)?;
    let source=crate::foundation::stages::Step::Wannier.directory(cfg);
    let mut used=vec![];
    for suffix in ["ukk","mmn","bvec"] {
        let path=source.join(format!("{}.{suffix}",cfg.qe.prefix));
        crate::foundation::reuse_files::link(&path,&dir.join(path.file_name().unwrap()))?;
        used.push(path);
    }
    used.extend(crate::foundation::reuse_files::phonon_inputs(cfg)?);
    crate::foundation::reuse_files::report(work,used);
    Ok(())
}
