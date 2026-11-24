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

/// 归集细网格数据；空文件、截断矩阵、索引错位、非有限数均检出（FR-007/SC-003）。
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
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs,
    };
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
    let ikmap = fs::read(matrix.join("ikmap"))?;
    ensure!(
        ikmap.len() == ktotal * 8,
        "data_invalid: Native ikmap The length does not match"
    );
    let nkfs = e
        .states
        .iter()
        .map(|s| s.kpoint)
        .collect::<BTreeSet<_>>()
        .len();
    for (i, bytes) in ikmap.chunks_exact(4).enumerate() {
        let n = i32::from_le_bytes(bytes.try_into().unwrap());
        ensure!(
            n >= 0 && n as usize <= if i < ktotal { nkfs } else { e.kpoints },
            "data_invalid: Native ikmap Index Crosses"
        );
    }
    // EPW 6.1 将单 image 的池数与写入计数放在矩阵目录，不再写旧 npool 文件。
    let image_restart = matrix.join("restart_0.fmt");
    let per_image = image_restart.exists();
    let restart_path = if per_image { image_restart } else { dir.join("restart.fmt") };
    let restart = fs::read_to_string(&restart_path)
        .with_context(|| format!("data_invalid: Unable to read {}", restart_path.display()))?
        .split_whitespace()
        .map(str::parse::<u64>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let header_len = if per_image { 5 } else { 4 };
    ensure!(restart.len() >= header_len, "data_invalid: Incomplete fine restart header");
    let npool = restart[3] as usize;
    ensure!((1..=64).contains(&npool), "data_invalid: Numerical matrix fraction invalid");
    ensure!(!per_image || restart[4] == 1,
        "data_invalid: Fine restart requires a single image");
    let pool_file = matrix.join("npool");
    if !per_image || pool_file.exists() {
        let bytes = fs::read(&pool_file)?;
        ensure!(bytes.len() == 4, "data_invalid: Native npool Format Unmatched");
        ensure!(i32::from_le_bytes(bytes.try_into().unwrap()) == npool as i32,
            "data_invalid: Native npool differs from restart pool count");
    }
    let mut shards = BTreeMap::new();
    for file in fs::read_dir(&matrix)? {
        let path = file?.path();
        let name = path.file_name().unwrap().to_string_lossy();
        if let Some(suffix) = name.strip_prefix("ephmat") {
            let id = suffix
                .parse::<usize>()
                .context("data_invalid: Matrix Fraction Number Invalid")?;
            ensure!(
                shards.insert(id, path).is_none(),
                "data_invalid: Repeat matrix fractions"
            );
        }
    }
    ensure!(
        shards.len() == npool as usize && shards.keys().copied().eq(1..=npool as usize),
        "data_invalid: Missing raw matrix fractions"
    );
    // io_supercond.f90 的最终写入计数可检出完整头部后截断的矩阵。
    let selection = fs::read_to_string(dir.join("selecq.fmt"))?
        .split_whitespace()
        .map(str::parse::<u64>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let selected = *selection.first().context("data_invalid: Number of fine grid selections missing")?;
    let qtotal = cfg.interpolation.q_grid.iter().map(|n| *n as u64).product::<u64>();
    ensure!(selected > 0 && selected <= qtotal
        && selection.get(1) == Some(&qtotal)
        && selection.len() as u64 == selected + 2
        && selection[2..].iter().all(|n| *n > 0 && *n <= qtotal)
        && selection[2..].iter().collect::<BTreeSet<_>>().len() as u64 == selected,
        "data_invalid: Line Grid Selection Number, Complete q The number or index does not match");
    ensure!(
        restart.len() == header_len + 2 * npool
            && restart[0] == selected
            && selected > 0
            && restart[1] == 0
            && restart[2] == 0
            && restart[3] == npool as u64,
        "data_invalid: The fine grid restart count is incomplete or layout does not match"
    );
    let mut covered = 0usize;
    let mut roles = vec![
        ("fine_restart".into(), restart_path),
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
    if pool_file.is_file() { roles.push(("fine_npool".into(), pool_file)); }
    for (id, path) in shards {
        use std::io::Read;
        let mut header = [0u8; 8];
        fs::File::open(&path)?.read_exact(&mut header)?;
        let n = i32::from_le_bytes(header[4..8].try_into().unwrap());
        ensure!(
            i32::from_le_bytes(header[..4].try_into().unwrap()) == id as i32
                && n >= 0
                && fs::metadata(&path)?.len() % 8 == 0,
            "data_invalid: Matrix Header/ Layout Error"
        );
        let expected_bytes = restart[header_len + id - 1]
            .checked_mul(8)
            .and_then(|x| x.checked_add(8))
            .context("data_invalid: Fine Matrix Size Spill")?;
        ensure!(
            fs::metadata(&path)?.len() == expected_bytes,
            "data_invalid: The matrix fraction load is different from the final writing count"
        );
        let mut matrix_file = std::io::BufReader::new(fs::File::open(&path)?);
        matrix_file.read_exact(&mut header)?;
        let mut remaining = expected_bytes - 8;
        let mut buffer = [0u8; 65536];
        while remaining > 0 {
            let size = remaining.min(buffer.len() as u64) as usize;
            matrix_file.read_exact(&mut buffer[..size])?;
            ensure!(
                buffer[..size]
                    .chunks_exact(8)
                    .all(|b| f64::from_le_bytes(b.try_into().unwrap()).is_finite()),
                "data_invalid: The fine matrix contains non-finite numbers"
            );
            remaining -= size as u64;
        }
        covered += n as usize;
        roles.push((format!("fine_ephmat_{id:04}"), path));
    }
    ensure!(covered == nkfs, "data_invalid: The matrix fraction does not cover all the ferme noodles k");
    let mut artifacts = vec![];
    for (role, path) in roles {
        if crate::foundation::layout::enabled(work) {continue;}
        let byte_size = fs::metadata(&path)?.len();
        ensure!(byte_size > 0, "data_invalid: native character is empty");
        artifacts.push(Artifact {
            role,
            relative_path: path.strip_prefix(work)?.into(),
            byte_size,
            sha256: if crate::foundation::layout::enabled(work) {String::new()} else {store::hash_file(&path)?},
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
        ephmat_shards: npool as usize,
        artifacts,
    })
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
