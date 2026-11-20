//! 第六步只消费声子参考和本阶段模型；不读取电子曲线或来源清单。
use super::{
    epw_config::{EpwConfig, NativeStage},
    native,
};
use crate::foundation::{
    combined_plot::{self, Curve, Figure},
    config::Config,
    native_config::COARSE,
    stages::Step,
};
use anyhow::{ensure, Context, Result};
use std::fs;

fn numbers(line: &str) -> Result<Vec<f64>> {
    line.split_whitespace()
        .map(|s| {
            let value = s.replace(['D', 'd'], "e").parse::<f64>()?;
            ensure!(
                value.is_finite(),
                "data_invalid: non-finite phonon comparison value"
            );
            Ok(value)
        })
        .collect()
}

pub(crate) fn reciprocal_lattice(crystal: &str) -> Result<[[f64; 3]; 3]> {
    // 前四个标量后依次为实格和倒格矩阵；Fortran 格式化输出可将矩阵分行。
    let header = crystal.split_whitespace().take(22).collect::<Vec<_>>();
    ensure!(
        header.len() == 22,
        "data_invalid: crystal.fmt lattice data incomplete"
    );
    let bg = numbers(&header[13..22].join(" "))?;
    Ok(std::array::from_fn(|i| {
        std::array::from_fn(|j| bg[3 * i + j])
    }))
}
fn curve(name: &str, points: Vec<(f64, f64)>) -> Curve {
    Curve {
        name: name.into(),
        points,
        color: if name == "QE" {
            [0, 0, 0]
        } else {
            [0, 102, 204]
        },
        dashed: name == "EPW",
    }
}

pub const BRANCHES: [&str; 2] = ["phonon-band", "phonon-dos"];

pub fn dos_grid(cfg: &Config) -> Result<[u32; 3]> {
    let stage: serde_json::Value = cfg.native_value(&[COARSE, "workflow"])?;
    let grid = if let Some(value) = stage.get("dos_qmesh") {
        serde_json::from_value(value.clone()).context(
            "configuration: workflow.6.epw-coarse.dos_qmesh requires three positive integers",
        )?
    } else {
        let mut grid = [0; 3];
        for (axis, n) in cfg.phonon.q_grid.iter().enumerate() {
            grid[axis] = n
                .checked_mul(4)
                .context("configuration: phonon DOS grid is too large")?;
        }
        grid
    };
    ensure!(grid.iter().all(|n| *n > 0) && grid.iter().try_fold(1usize, |p,n|p.checked_mul(*n as usize)).is_some_and(|n| n <= 10_000_000),
        "configuration: workflow.6.epw-coarse.dos_qmesh requires three positive integers, at most 10000000 points");
    Ok(grid)
}

fn path_sampling(
    cfg: &Config,
) -> Result<(
    Vec<super::comparison::PathPoint>,
    Vec<super::comparison_data::Tick>,
)> {
    let dir = Step::Coarse.directory(cfg);
    let reciprocal = reciprocal_lattice(&fs::read_to_string(dir.join("crystal.fmt"))?)?;
    super::automatic_comparison::path_points(
        cfg.kpath
            .as_ref()
            .context("configuration: stage 6 phonon interpolation requires kpath")?,
        &reciprocal,
        cfg.native_value::<u32>(&[COARSE, "workflow", "points_per_edge"])? as usize,
    )
}

pub fn points(cfg: &Config, branch: &str) -> Result<Vec<[f64; 3]>> {
    match branch {
        "phonon-band" => Ok(path_sampling(cfg)?
            .0
            .into_iter()
            .map(|p| p.crystal)
            .collect()),
        "phonon-dos" => {
            let grid = dos_grid(cfg)?;
            let mut points = Vec::new();
            for a in 0..grid[0] {
                for b in 0..grid[1] {
                    for c in 0..grid[2] {
                        points.push([
                            a as f64 / grid[0] as f64,
                            b as f64 / grid[1] as f64,
                            c as f64 / grid[2] as f64,
                        ]);
                    }
                }
            }
            Ok(points)
        }
        _ => anyhow::bail!("configuration: unknown coarse interpolation branch {branch}"),
    }
}

pub fn branch_input(cfg: &Config) -> Result<String> {
    let structure = crate::qe_data::qe_config::QeSettings::from_config(cfg)?;
    let epw = EpwConfig::from_config(cfg)?.with_species(&structure.cell.elements)?;
    let dir = Step::Coarse.directory(cfg);
    let text = fs::read_to_string(dir.join("epwdata.fmt"))?;
    let fermi = numbers(
        text.lines()
            .next()
            .context("data_invalid: coarse Fermi energy missing")?,
    )?;
    ensure!(
        fermi.len() == 1,
        "data_invalid: coarse Fermi energy invalid"
    );
    let input = epw.native_input(
        NativeStage::ReuseWannier,
        "./out",
        "./save",
        cfg.interpolation.phonon_smearings_mev[0],
    )?;
    let mut controls = vec![
        ("epwread", ".true.".into()),
        ("epbread", ".false.".into()),
        ("epwwrite", ".false.".into()),
        ("wannierize", ".false.".into()),
        ("elph", ".true.".into()),
        ("band_plot", ".true.".into()),
        ("filkf", "'kpoints.dat'".into()),
        ("filqf", "'qpoints.dat'".into()),
        // 由 EPW 根据 filqf 与 fsthick 选择并写出原生 q 窗口文件。
        ("selecqread", ".false.".into()),
        ("prtgkk", ".false.".into()),
        ("efermi_read", ".true.".into()),
        (
            "fermi_energy",
            format!("{:.16e}", fermi[0] * super::native_matrices::RY_EV),
        ),
        ("fsthick", "100.0".into()),
        ("a2f", ".false.".into()),
        ("phonselfen", ".false.".into()),
        ("elecselfen", ".false.".into()),
        ("eliashberg", ".false.".into()),
        ("ephwrite", ".false.".into()),
    ];
    if super::epw_config::supports_interpolate(&cfg.programs.epw.path)? {
        controls.push(("interpolate", ".true.".into()));
    }
    Ok(super::epw_config::input_controls(
        &input,
        &controls,
        &[
            "nkf1",
            "nkf2",
            "nkf3",
            "nqf1",
            "nqf2",
            "nqf3",
            "interpolate",
        ],
    ))
}

/// 两个任务只链接模型，分别拥有可写 out；不重复扫描完整大矩阵。
pub fn prepare_branch(cfg: &Config, branch: &str) -> Result<()> {
    if crate::foundation::reuse_prepare::consuming(&Step::Coarse.directory(cfg).join(branch)) { return Ok(()); }
    let q = points(cfg, branch)?;
    let dir = Step::Coarse.directory(cfg).join(branch);
    link_model(cfg, &dir)?;
    EpwConfig::write_points(&dir, &[[0., 0., 0.]], &q)?;
    fs::write(dir.join("epw.in"), branch_input(cfg)?)?;
    Ok(())
}

/// 各只读消费任务共用同一模型接续；只创建任务自己的链接和 out。
pub(crate) fn link_model(cfg: &Config, dir: &std::path::Path) -> Result<()> {
    let model = Step::Coarse.directory(cfg);
    fs::create_dir_all(dir.join("out"))?;
    let mut used = Vec::new();
    for name in [
        format!("{}.ukk", cfg.qe.prefix),
        "epwdata.fmt".into(),
        "crystal.fmt".into(),
        "vmedata.fmt".into(),
        "dmedata.fmt".into(),
    ] {
        let source = model.join(&name);
        crate::qe_data::save::nonempty(&source)?;
        crate::foundation::reuse_files::link(&source, &dir.join(&name))?;
        used.push(source);
    }
    for name in ["wigner.fmt", "quadrupole.fmt"] {
        let source = model.join(name);
        if source.is_file() {
            crate::foundation::reuse_files::link(&source, &dir.join(name))?;
            used.push(source);
        }
    }
    let source = model.join("out").join(format!("{}.epmatwp", cfg.qe.prefix));
    crate::qe_data::save::nonempty(&source)?;
    crate::foundation::reuse_files::link(
        &source,
        &dir.join("out").join(source.file_name().unwrap()),
    )?;
    used.push(source);
    crate::foundation::reuse_files::report(&cfg.work_dir, used);
    Ok(())
}

pub fn collect_branch(cfg: &Config, branch: &str) -> Result<native::NativeBands> {
    let dir = Step::Coarse.directory(cfg).join(branch);
    ensure!(
        fs::read_to_string(dir.join("epw.in"))? == branch_input(cfg)?,
        "input_conflict: {branch} input changed; resume this branch"
    );
    native::checked_log(&fs::read_to_string(dir.join("epw.out"))?, 0)?;
    let q = points(cfg, branch)?;
    let saved_k = super::native_sampling::epw(&fs::read_to_string(dir.join("kpoints.dat"))?)?;
    ensure!(
        saved_k == [[0., 0., 0.]],
        "input_conflict: {branch} requires exactly one electronic Gamma point"
    );
    let saved_q = super::native_sampling::epw(&fs::read_to_string(dir.join("qpoints.dat"))?)?;
    ensure!(
        saved_q.len() == q.len()
            && saved_q
                .iter()
                .flatten()
                .zip(q.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 1e-12),
        "input_conflict: {branch} saved q request changed"
    );
    let selection = fs::read_to_string(dir.join("selecq.fmt"))?
        .split_whitespace()
        .map(str::parse::<usize>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    ensure!(
        selection.len() == q.len() + 2
            && selection[..2] == [q.len(), q.len()]
            && selection[2..].iter().copied().eq(1..=q.len()),
        "input_conflict: {branch} must select every requested q point"
    );
    let reciprocal = reciprocal_lattice(&fs::read_to_string(
        Step::Coarse.directory(cfg).join("crystal.fmt"),
    )?)?;
    let requested = q
        .iter()
        .map(|p| std::array::from_fn(|i| (0..3).map(|j| p[j] * reciprocal[j][i]).sum()))
        .collect::<Vec<_>>();
    let mut bands = native::parse_bands(&fs::read_to_string(dir.join("phband.freq"))?)?;
    let modes = crate::qe_data::qe_config::QeSettings::from_config(cfg)?
        .cell
        .positions
        .len()
        * 3;
    super::native_sampling::output(&bands, &requested, modes)?;
    for value in bands.values.iter_mut().flatten() {
        *value *= super::differences::MEV_CM1;
    }
    Ok(bands)
}

pub fn run_branch(cfg: &Config, branch: &str) -> Result<()> {
    prepare_branch(cfg, branch)?;
    let structure = crate::qe_data::qe_config::QeSettings::from_config(cfg)?;
    let epw = EpwConfig::from_config(cfg)?.with_species(&structure.cell.elements)?;
    super::coarse::run_epw(
        &epw,
        &Step::Coarse.directory(cfg).join(branch),
        "epw.in",
        &cfg.programs.launcher,
        crate::foundation::stage::Backend::Local,
    )?;
    collect_branch(cfg, branch)?;
    Ok(())
}

fn density_values(cfg: &Config, bands: &native::NativeBands) -> Result<Vec<(f64, f64)>> {
    let sigma = cfg.comparison.clone().unwrap_or_default().phonon_sigma_cm1;
    ensure!(
        sigma.is_finite() && sigma > 0. && !bands.values.is_empty(),
        "configuration: invalid phonon DOS sampling or smearing"
    );
    let frequencies = bands.values.iter().flatten().copied().collect::<Vec<_>>();
    let minimum = frequencies.iter().copied().fold(f64::INFINITY, f64::min) - 4. * sigma;
    let maximum = frequencies
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
        + 4. * sigma;
    Ok((0..501)
        .map(|i| {
            let x = minimum + (maximum - minimum) * i as f64 / 500.;
            let value = frequencies
                .iter()
                .map(|w| (-((x - w) / sigma).powi(2)).exp())
                .sum::<f64>()
                / (bands.values.len() as f64 * sigma * std::f64::consts::PI.sqrt());
            (x, value)
        })
        .collect())
}

/// 成功分支独立交付，不依赖另一分支或 QE 参考。
pub fn export_branch(cfg: &Config, branch: &str) -> Result<()> {
    let bands = collect_branch(cfg, branch)?;
    let output = crate::foundation::stage_results::root(cfg).join("6.epw-coarse");
    fs::create_dir_all(&output)?;
    if branch == "phonon-band" {
        let path = path_sampling(cfg)?.0;
        write_dispersion(&output.join("epw_phband.dat"), &path, &bands.values)
    } else {
        write_density(
            cfg,
            &output.join("epw_phdos.dat"),
            &density_values(cfg, &bands)?,
        )
    }
}

fn write_dispersion(
    path: &std::path::Path,
    points: &[super::comparison::PathPoint],
    values: &[Vec<f64>],
) -> Result<()> {
    let mut text = String::from("# segment distance[2pi/alat] q1 q2 q3 frequencies[cm^-1]\n");
    for (point, frequencies) in points.iter().zip(values) {
        text.push_str(&format!(
            "{} {:.16e} {:.16e} {:.16e} {:.16e}",
            point.segment_id, point.distance, point.crystal[0], point.crystal[1], point.crystal[2]
        ));
        for value in frequencies {
            text.push_str(&format!(" {value:.16e}"));
        }
        text.push('\n');
    }
    crate::foundation::store::atomic_bytes(path, text.as_bytes())
}
fn write_density(cfg: &Config, path: &std::path::Path, values: &[(f64, f64)]) -> Result<()> {
    let sigma = cfg.comparison.clone().unwrap_or_default().phonon_sigma_cm1;
    let mut text=format!("# frequency[cm^-1] DOS[states/(cm^-1)/cell]\n# qmesh={:?} Gaussian exp(-(dw/sigma)^2)/(sigma*sqrt(pi)); sigma={sigma} cm^-1\n",dos_grid(cfg)?);
    for (frequency, value) in values {
        text.push_str(&format!("{frequency:.16e} {value:.16e}\n"));
    }
    crate::foundation::store::atomic_bytes(path, text.as_bytes())
}

pub fn export_existing(cfg: &Config) -> Result<()> {
    let dir = Step::Coarse.directory(cfg);
    if !BRANCHES.iter().any(|b| dir.join(b).exists()) {
        return redraw(cfg);
    }
    let mut errors = Vec::new();
    for branch in BRANCHES {
        match export_branch(cfg, branch) {
            Err(error) => errors.push(format!("{branch}: {error:#}")),
            Ok(()) => {
                crate::foundation::readable_state::update(&cfg.work_dir, Step::Coarse, |doc| {
                    let label = format!("Coarse task · {branch}");
                    doc.set(&label, "Export status", "completed");
                    if let Some(fields) = doc.sections.get_mut(&label) {
                        fields.remove("Export failure");
                    }
                    Ok(())
                })?
            }
        }
    }
    ensure!(
        errors.is_empty(),
        "data_invalid: independent phonon data incomplete: {}",
        errors.join("; ")
    );
    Ok(())
}

pub fn run(cfg: &Config) -> Result<()> {
    redraw(cfg)
}

/// 只读原生结果再导出，不以绘图隐式启动科学计算。
pub fn redraw(cfg: &Config) -> Result<()> {
    if cfg.kpath.is_none() {
        return Ok(());
    }
    let (mut path, ticks) = path_sampling(cfg)?;
    let mut export_cfg = cfg.clone();
    let dir = Step::Coarse.directory(cfg);
    let (band, dos) = if BRANCHES.iter().any(|b| dir.join(b).exists()) {
        (
            collect_branch(cfg, "phonon-band")?,
            collect_branch(cfg, "phonon-dos")?,
        )
    } else {
        // 有界兼容旧混合结果，按其实际点序检查；新请求不再生成这种文件。
        native::checked_log(&fs::read_to_string(dir.join("epw_compare.out"))?, 0)?;
        let mut all = native::parse_bands(&fs::read_to_string(dir.join("phband.freq"))?)?;
        let requested = super::native_sampling::epw(&fs::read_to_string(dir.join("qpoints.dat"))?)?;
        let previous = crate::foundation::readable_state::checkpoint_config(
            cfg,
            Step::Coarse,
            "Substep · comparison-epw",
        )?
        .unwrap_or(cfg.clone());
        export_cfg.set_native(
            &[COARSE, "workflow", "dos_qmesh"],
            serde_json::json!(dos_grid(&previous)?),
        )?;
        let count = dos_grid(&previous)?
            .iter()
            .map(|n| *n as usize)
            .product::<usize>();
        ensure!(
            requested.len() > count,
            "data_invalid: legacy phonon request lacks separate path and mesh sampling"
        );
        let path_count = requested.len() - count;
        let reciprocal = reciprocal_lattice(&fs::read_to_string(dir.join("crystal.fmt"))?)?;
        let cart = requested
            .iter()
            .map(|p| std::array::from_fn(|i| (0..3).map(|j| p[j] * reciprocal[j][i]).sum()))
            .collect::<Vec<_>>();
        let modes = crate::qe_data::qe_config::QeSettings::from_config(cfg)?
            .cell
            .positions
            .len()
            * 3;
        super::native_sampling::output(&all, &cart, modes)?;
        for value in all.values.iter_mut().flatten() {
            *value *= super::differences::MEV_CM1;
        }
        path = super::comparison::native_path(
            &path,
            &all.points_cartesian[..path_count],
            &reciprocal,
        )?;
        let rest = all.values.split_off(path_count);
        let coords = all.points_cartesian.split_off(path_count);
        (
            all,
            native::NativeBands {
                points_cartesian: coords,
                values: rest,
            },
        )
    };
    let ph = Step::Phonon.directory(cfg);
    let qe_band = ph.join(format!("{}.phband.freq", cfg.qe.prefix));
    let qe_dos = ph.join(format!("{}.phdos.dat", cfg.qe.prefix));
    let reference = native::parse_matdyn_path(&fs::read_to_string(&qe_band)?)?;
    let density = fs::read_to_string(&qe_dos)?;
    if !crate::foundation::reuse_prepare::internal() {
        crate::foundation::reuse_files::report(&cfg.work_dir, [qe_band, qe_dos]);
    }
    let reciprocal = reciprocal_lattice(&fs::read_to_string(dir.join("crystal.fmt"))?)?;
    let structure = crate::qe_data::qe_config::QeSettings::from_config(cfg)?;
    let qe_path = super::comparison::native_path(&path, &reference.points_cartesian, &reciprocal)?;
    let mut curves = Vec::new();
    for (name, positions, values) in [
        ("QE", qe_path.as_slice(), reference.values.as_slice()),
        ("EPW", path.as_slice(), &band.values),
    ] {
        for mode in 0..structure.cell.positions.len() * 3 {
            ensure!(
                values.iter().all(|r| r.len() > mode),
                "data_invalid: incomplete phonon modes"
            );
            let mut start = 0;
            for end in 1..=positions.len() {
                if end == positions.len()
                    || positions[end].segment_id != positions[start].segment_id
                {
                    curves.push(curve(
                        name,
                        (start..end)
                            .map(|i| (positions[i].distance, values[i][mode]))
                            .collect(),
                    ));
                    start = end;
                }
            }
        }
    }
    let qe_density = density
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with(['#', '!']))
        .map(|l| {
            let row = numbers(l)?;
            ensure!(
                row.len() >= 2,
                "data_invalid: phonon DOS needs frequency and density"
            );
            ensure!(row[1] >= 0., "data_invalid: negative phonon DOS");
            Ok((row[0], row[1]))
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(!qe_density.is_empty(), "data_invalid: empty QE phonon DOS");
    let maximum = band
        .values
        .iter()
        .flatten()
        .copied()
        .chain(dos.values.iter().flatten().copied())
        .chain(qe_density.iter().map(|p| p.0))
        .fold(0., f64::max);
    let minimum = band
        .values
        .iter()
        .flatten()
        .copied()
        .chain(dos.values.iter().flatten().copied())
        .chain(qe_density.iter().map(|p| p.0))
        .fold(0., f64::min);
    let sigma = cfg.comparison.clone().unwrap_or_default().phonon_sigma_cm1;
    ensure!(
        sigma > 0. && maximum > minimum,
        "configuration: invalid phonon DOS bounds or smearing"
    );
    let epw_density = density_values(cfg, &dos)?;
    let output = crate::foundation::stage_results::root(cfg).join("6.epw-coarse");
    fs::create_dir_all(&output)?;
    write_dispersion(&output.join("epw_phband.dat"), &path, &band.values)?;
    write_density(&export_cfg, &output.join("epw_phdos.dat"), &epw_density)?;
    combined_plot::write(
        &output.join("phonon.png"),
        &Figure {
            kind: "Combined".into(),
            renderer_version: combined_plot::VERSION,
            title: "QE / EPW phonon dispersion and DOS".into(),
            bounds: [minimum, maximum],
            dos_reference_bounds: None,
            bands: curves,
            dos: vec![curve("QE", qe_density), curve("EPW", epw_density)],
            labels: ticks.into_iter().map(|t| (t.distance, t.label)).collect(),
            window: vec![],
            notes: vec![format!(
                "QE native stage-4 DOS; EPW Gaussian sigma={sigma} cm-1; native sampling retained"
            )],
        },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaussian_dos_preserves_mode_count_and_negative_frequencies() {
        let cfg: Config = toml::from_str(include_str!("../../tests/fixtures/input.toml")).unwrap();
        let bands = native::NativeBands {
            points_cartesian: vec![[0.; 3], [0.5, 0., 0.]],
            values: vec![vec![-100.; 6], vec![-100.; 6]],
        };
        let values = density_values(&cfg, &bands).unwrap();
        let integral = values
            .windows(2)
            .map(|w| (w[1].0 - w[0].0) * (w[0].1 + w[1].1) / 2.)
            .sum::<f64>();
        assert!((integral / 6. - 1.).abs() < 1e-3);
        let peak = values.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        assert!(
            (peak.0 + 100.).abs() < 1e-10,
            "Imaginary frequencies must retain their negative sign"
        );
    }

    #[test]
    fn native_crystal_lattice_accepts_wrapped_fortran_matrices() {
        let scalars = "3\n9\n16.0 4\n";
        let at = "1 0 0\n-0.5 0.866025403768109 0\n0 0 1.14988451781708\n";
        let bg = "1 0.577350269200512 0\n0 1.15470053840102 0\n0 0 0.869652547282210\n";
        let native = format!("{scalars}{at}{bg}195.148793266901\n5.80845109704360\nF\n");
        let matrix = reciprocal_lattice(&native).unwrap();
        assert_eq!(
            matrix,
            [
                [1., 0.577350269200512, 0.],
                [0., 1.15470053840102, 0.],
                [0., 0., 0.869652547282210]
            ]
        );
        let packed = format!(
            "{scalars}{}\n{}\nF\n",
            at.replace('\n', " "),
            bg.replace('\n', " ")
        );
        assert_eq!(reciprocal_lattice(&packed).unwrap(), matrix);
        assert!(reciprocal_lattice(&format!("{scalars}{at}1 0 0\n")).is_err());
        assert!(reciprocal_lattice(&native.replace("1.15470053840102", "NaN")).is_err());
    }
}
