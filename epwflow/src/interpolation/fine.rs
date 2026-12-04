use super::super::foundation::stage::Backend;
use super::super::foundation::store;
use super::epw_config::EpwConfig;
use super::manifest::{Artifact, FineData};
use anyhow::{ensure, Context, Result};
use std::path::Path;

/// 细网格运行结果（FR-007）。
#[derive(Debug, Clone)]
pub struct FineResult {
    pub kpoints: usize,
    pub qpoints: usize,
    pub frequencies: Vec<f64>,
    pub energies: Vec<f64>,
    pub weights: Vec<f64>,
    pub kqmap: usize,
    pub ephmat_shards: usize,
    pub artifacts: Vec<Artifact>,
}

/// 默认单展宽路径；生产调度使用 run_fine_at 为各展宽隔离目录。
pub fn run_fine(
    epw_cfg: &EpwConfig,
    work: &Path,
    smearing_mev: f64,
    launcher: &[String],
    backend: Backend,
) -> Result<FineResult> {
    run_fine_at(epw_cfg, work, &crate::foundation::layout::path(&work, "fine"), smearing_mev, launcher, backend)
}

pub fn run_fine_at(
    epw_cfg: &EpwConfig, work: &Path, dir: &Path, smearing_mev: f64,
    launcher: &[String], backend: Backend,
) -> Result<FineResult> {
    prepare_fine_at(epw_cfg, work, dir, smearing_mev)?;
    super::coarse::run_epw(epw_cfg, dir, "epw_fine.in", launcher, backend)?;
    collect_native_fine_at(work, dir, epw_cfg)
}

pub(crate) fn prepare_fine_at(
    epw_cfg: &EpwConfig, work: &Path, dir: &Path, smearing_mev: f64,
) -> Result<()> {
    if crate::foundation::reuse_prepare::consuming(dir) {
        ensure!(std::fs::read_to_string(dir.join("epw_fine.in"))? == epw_cfg.epw_fine_input("./out",smearing_mev)?,
            "input_conflict: prepared fine input changed; regenerate the stage script");
        return Ok(());
    }
    let structure = crate::qe_data::qe_config::QeSettings::from_config(epw_cfg.cfg)?;
    let coarse = crate::foundation::layout::path(&work, "coarse");
    super::restart::stage(
        &coarse,
        &coarse.join("out"),
        &epw_cfg.cfg.qe.prefix,
        epw_cfg.cfg.wannier.num_wann as usize,
        structure.cell.positions.len() * 3,
        dir,
    )?;
    std::fs::write(
        dir.join("epw_fine.in"),
        epw_cfg.epw_fine_input("./out", smearing_mev)?,
    )?;
    Ok(())
}

/// 归集流程实际消费的细网格数据；原生矩阵正文只交接。
pub fn collect_fine(work: &Path, epw_cfg: &EpwConfig) -> Result<FineResult> {
    collect_native_fine_at(work, &crate::foundation::layout::path(&work, "fine"), epw_cfg)
}

/// 单一列 f64 文本读取（空格/换行分隔）。
pub fn read_f64_col(path: &Path) -> Result<Vec<f64>> {
    let txt = std::fs::read_to_string(path)
        .with_context(|| format!("data_invalid: Unable to read {}", path.display()))?;
    let mut v = Vec::new();
    for tok in txt.split_whitespace() {
        v.push(
            tok.parse::<f64>()
                .with_context(|| format!("data_invalid: Non-value {tok}"))?,
        );
    }
    Ok(v)
}

/// 由归集结果构造 FineData（FR-007）。
pub fn into_fine_data(r: &FineResult) -> FineData {
    FineData {
        kpoints: r.kpoints,
        qpoints: r.qpoints,
        energies: r.energies.clone(),
        frequencies: r.frequencies.clone(),
        weights: r.weights.clone(),
        kqmap: r.kqmap,
        ephmat_shards: r.ephmat_shards,
        layout: if r
            .artifacts
            .iter()
            .all(|a| a.format_version == super::native_matrices::FORMAT)
        {
            super::native_matrices::FORMAT.to_string()
        } else {
            "fine".to_string()
        },
        artifacts: r.artifacts.clone(),
    }
}

/// 原生角色直接来自 EPW，不把简化文本转写成二进制矩阵元。
pub fn collect_native_fine_at(work: &Path, dir: &Path, epw_cfg: &EpwConfig) -> Result<FineResult> {
    use super::native_matrices::{self, FORMAT};
    use std::fs;
    let cfg = epw_cfg.cfg;
    super::native::checked_log(&fs::read_to_string(crate::foundation::scientific_logs::output(dir, "epw_fine"))?, 0)?;
    let matrix = dir.join("out").join(format!("{}.ephmat", cfg.qe.prefix));
    let e = native_matrices::eigenvalues(&fs::read(matrix.join("egnv"))?)?;
    native_matrices::band_offset(&fs::read_to_string(crate::foundation::scientific_logs::output(dir, "epw_fine"))?, e.bands)?;
    ensure!(
        e.grid == cfg.interpolation.k_grid,
        "data_invalid: Native egnv Grid does not match"
    );
    let freq =
        native_matrices::frequencies(&fs::read(matrix.join("freq"))?, cfg.interpolation.q_grid)?;
    let ktotal = cfg
        .interpolation
        .k_grid
        .iter()
        .map(|x| *x as usize)
        .product::<usize>();
    let shards = matrix_shards(&matrix)?;
    let shard_count = shards.len();
    let mut roles = vec![
        ("fine_egnv".to_string(), matrix.join("egnv")),
        ("fine_freq".into(), matrix.join("freq")),
        ("fine_ikmap".into(), matrix.join("ikmap")),
        ("fine_crystal".into(), dir.join("crystal.fmt")),
        ("fine_selecq".into(), dir.join("selecq.fmt")),
        (
            "fine_a2f".into(),
            dir.join(format!("{}.a2f", cfg.qe.prefix)),
        ),
        ("fine_log".into(), crate::foundation::scientific_logs::output(dir, "epw_fine")),
    ];
    if matrix.join("npool").is_file() {
        roles.push(("fine_npool".into(), matrix.join("npool")));
    }
    for (index, path) in shards.into_iter().enumerate() {
        roles.push((format!("fine_ephmat_{:04}", index + 1), path));
    }
    let mut artifacts = vec![];
    for (role, path) in roles {
        if crate::foundation::layout::enabled(work) {continue;}
        let identity = store::Identity::capture(&path)?;
        ensure!(qf_io::epw_payload::unchecked(&path) || identity.bytes > 0,
            "data_invalid: native character is empty");
        artifacts.push(Artifact {
            role,
            relative_path: path.strip_prefix(work)?.into(),
            byte_size: identity.bytes,
            sha256: identity.sha256,
            producer_stage: "fine".into(),
            input_digest: if crate::foundation::layout::enabled(work) {String::new()} else {store::hash_file(&dir.join("epw_fine.in"))?},
            format_version: FORMAT.into(),
        });
    }
    Ok(FineResult {
        kpoints: e.kpoints,
        qpoints: cfg
            .interpolation
            .q_grid
            .iter()
            .map(|x| *x as usize)
            .product(),
        frequencies: freq.iter().map(|w| w / 0.123984).collect(),
        energies: e.energies_ev,
        weights: e.states.iter().map(|s| s.weight).collect(),
        kqmap: ktotal,
        ephmat_shards: shard_count,
        artifacts,
    })
}

/// 枚举实际要链接的分片，不根据重启计数推断预期文件集合。
pub(crate) fn matrix_shards(matrix: &Path) -> Result<Vec<std::path::PathBuf>> {
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(matrix)? {
        let entry = entry?;
        if entry.file_name().to_str().and_then(|n| n.strip_prefix("ephmat"))
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|c| c.is_ascii_digit()))
        {
            paths.push(entry.path());
        }
    }
    paths.sort();
    Ok(paths)
}

/// 同一组电子参数始终使用编号目录；不按声子谱展宽复制细矩阵。
pub fn directory(cfg: &crate::foundation::config::Config) -> Result<std::path::PathBuf> {
    let root = crate::foundation::layout::path(&cfg.work_dir, "fine");
    if !crate::foundation::layout::enabled(&cfg.work_dir) { return Ok(root); }
    let i = &cfg.interpolation;
    let grid = |g: [u32;3]| format!("{}x{}x{}",g[0],g[1],g[2]);
    let suffix = format!("k{}-q{}-fsthick{}eV-degaussw{}eV",grid(i.k_grid),grid(i.q_grid),i.fsthick_ev,i.degaussw_ev);
    let mut maximum = 0u64;
    let mut found = None;
    if root.is_dir() {
        for entry in std::fs::read_dir(&root)? {
            let entry=entry?;
            if !entry.file_type()?.is_dir() {continue;}
            let name=entry.file_name(); let name=name.to_string_lossy();
            if let Some((number, parameters))=name.split_once('.') {
                if let Ok(number)=number.parse::<u64>() {
                    maximum=maximum.max(number);
                    if parameters==suffix {
                        ensure!(found.is_none(),"input_conflict: duplicate fine parameter directories for {suffix}");
                        found=Some(entry.path());
                    }
                }
            }
        }
    }
    Ok(found.unwrap_or_else(||root.join(format!("{:02}.{suffix}",maximum+1))))
}
