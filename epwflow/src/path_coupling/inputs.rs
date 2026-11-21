//! 直接文件接续；EPW 只读共享模型，PH 使用含原始 payload 的独立副本。
use super::{request, STAGE};
use crate::{
    foundation::{config::Config, layout, stages::Step},
    interpolation::{
        self,
        epw_config::{self, EpwConfig},
    },
    qe_data::{self, qe_config::QeSettings, xml::Geometry},
};
use anyhow::{ensure, Context, Result};
use serde_json::json;
use std::{fs, path::PathBuf};

pub fn directory(cfg: &Config, role: &str) -> PathBuf {
    Step::PathCoupling.directory(cfg).join(role)
}
pub fn call(role: &str) -> &'static str {
    match role {
        "epw-g" => "epw_g",
        "qe-g" => "qe_g",
        _ => "nesting",
    }
}
pub fn scf_xml(cfg: &Config) -> PathBuf {
    layout::path(&cfg.work_dir, "scf/snapshot")
        .join(format!("{}.save/data-file-schema.xml", cfg.qe.prefix))
}
pub fn cart(point: [f64; 3], reciprocal: &[[f64; 3]; 3]) -> [f64; 3] {
    std::array::from_fn(|j| (0..3).map(|i| point[i] * reciprocal[i][j]).sum())
}
/// PH 打印笛卡尔坐标，EPW 在 plot_band 转换前打印晶体坐标。
pub(crate) fn native_point(role: &str, point: [f64; 3], reciprocal: &[[f64; 3]; 3]) -> [f64; 3] {
    if role == "qe-g" {
        cart(point, reciprocal)
    } else {
        point
    }
}
pub fn reciprocal(cfg: &Config) -> Result<[[f64; 3]; 3]> {
    interpolation::phonon_comparison::reciprocal_lattice(&fs::read_to_string(
        Step::Coarse.directory(cfg).join("crystal.fmt"),
    )?)
}
pub fn sampling(
    cfg: &Config,
    role: &str,
) -> Result<(
    Vec<interpolation::comparison::PathPoint>,
    Vec<interpolation::comparison_data::Tick>,
)> {
    let r = request::load(cfg)?;
    let intervals = match role {
        "epw-g" => r.epw_points_per_edge,
        "qe-g" => r
            .qe_points_per_edge
            .context("configuration: stage 9 qe_points_per_edge required for qe-g")?,
        "epw-nesting" => r.nesting_points_per_edge,
        _ => anyhow::bail!("configuration: unknown stage 9 task {role}"),
    };
    interpolation::automatic_comparison::path_points(
        cfg.kpath
            .as_ref()
            .context("configuration: stage 9 kpath required")?,
        &reciprocal(cfg)?,
        intervals,
    )
}

pub fn fermi(cfg: &Config, role: &str) -> Result<f64> {
    let r = request::load(cfg)?;
    let value = match r.fermi_source.as_str() {
        "f2" => {
            let xml = layout::path(&cfg.work_dir, "nscf/out")
                .join(format!("{}.save/data-file-schema.xml", cfg.qe.prefix));
            let value = qe_data::nscf::parse_xml(&xml)?.fermi;
            value
        }
        "explicit" => cfg.native_value(&[STAGE, call(role), "epw", "INPUTEPW", "fermi_energy"])?,
        "scf" => qe_data::nscf::parse_xml(&scf_xml(cfg))?.fermi,
        _ => {
            let text = fs::read_to_string(Step::Coarse.directory(cfg).join("epwdata.fmt"))?;
            let values = qe_data::xml::numbers(
                text.lines()
                    .next()
                    .context("data_invalid: coarse Fermi energy missing")?,
            )?;
            ensure!(
                values.len() == 1,
                "data_invalid: coarse Fermi energy invalid"
            );
            values[0] * interpolation::native_matrices::RY_EV
        }
    };
    ensure!(
        value.is_finite(),
        "data_invalid: stage 9 nonfinite Fermi energy"
    );
    Ok(value)
}

pub fn epw_input(cfg: &Config, role: &str) -> Result<String> {
    ensure!(
        role == "epw-g" || role == "epw-nesting",
        "configuration: invalid EPW path role"
    );
    let nesting = role == "epw-nesting";
    // 既有只读重读模板负责模型原生参数；阶段 9 的调用只覆盖自己显式的参数。
    let base = interpolation::phonon_comparison::branch_input(cfg)?;
    let parameters: serde_json::Map<String, serde_json::Value> =
        cfg.native_value(&[STAGE, call(role), "epw", "INPUTEPW"])?;
    let mut overrides = Vec::new();
    for (name, value) in &parameters {
        if let Some(array) = value.as_array() {
            for (i, value) in array.iter().enumerate() {
                overrides.push((format!("{name}({})", i + 1), qf_input::to_qe_value(value)));
            }
        } else {
            overrides.push((name.clone(), qf_input::to_qe_value(value)));
        }
    }
    let mut text = epw_config::input_controls(
        &base,
        &overrides
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect::<Vec<_>>(),
        &[],
    );
    let mut controls = vec![
        ("epwread", ".true.".into()),
        ("epbread", ".false.".into()),
        ("epwwrite", ".false.".into()),
        ("wannierize", ".false.".into()),
        ("ep_coupling", ".true.".into()),
        ("elph", ".true.".into()),
        ("outdir", "'./out'".into()),
        ("dvscf_dir", "'./save'".into()),
        ("prtgkk", if nesting { ".false." } else { ".true." }.into()),
        ("nest_fn", if nesting { ".true." } else { ".false." }.into()),
        ("nsmear", "1".into()),
        ("band_plot", ".true.".into()),
        ("mp_mesh_k", ".false.".into()),
        ("selecqread", ".false.".into()),
        ("filqf", "'qpoints.dat'".into()),
        ("efermi_read", ".true.".into()),
        ("fermi_energy", format!("{:.16e}", fermi(cfg, role)?)),
        ("a2f", ".false.".into()),
        ("ephwrite", ".false.".into()),
        ("eliashberg", ".false.".into()),
        ("phonselfen", ".false.".into()),
        ("elecselfen", ".false.".into()),
    ];
    if !nesting {
        controls.push(("filkf", "'kpoints.dat'".into()));
    }
    text = epw_config::input_controls(
        &text,
        &controls,
        if nesting {
            &["filkf", "nqf1", "nqf2", "nqf3"]
        } else {
            &["nkf1", "nkf2", "nkf3", "nqf1", "nqf2", "nqf3"]
        },
    );
    Ok(text)
}

/// 查实际 XML 采样而非名义网格；不递归验证上游，也不读取 payload 元数据。
pub fn qe_source(cfg: &Config) -> Result<(Geometry, usize)> {
    let r = request::load(cfg)?;
    let xml = scf_xml(cfg);
    let scf_log = Step::Scf.directory(cfg).join("scf.out");
    qf_io::qe_completion::checked_log(&scf_log, true)?;
    let energy = qe_data::scf::parse_scf_energy(&fs::read_to_string(&scf_log)?)?;
    let geometry = qe_data::xml::validate_save(
        &layout::path(&cfg.work_dir, "scf/snapshot"),
        &cfg.qe.prefix,
        &QeSettings::from_config(cfg)?,
        Some(energy),
    )?;
    let states = qe_data::nscf::parse_xml(&xml)?;
    ensure!(
        r.band_pairs
            .iter()
            .all(|p| p.qe.iter().all(|n| *n <= states.nbnd)),
        "configuration: stage 9 selected QE bands exceed the actual SCF band count"
    );
    ensure!(
        r.band_pairs
            .iter()
            .all(|p| p.qe.iter().all(|b| *b <= states.nbnd)),
        "required: selected QE bands exceed the actual SCF band count"
    );
    let k = cart(r.k, &geometry.reciprocal);
    ensure!(states.kpoints.iter().any(|point| point.iter().zip(k).all(|(a,b)| (*a-b).abs() < 1e-8)), "required: stage 9 qe-g initial k {:?} is absent from the actual SCF sampling; no upstream calculation was started", r.k);
    let bg = reciprocal(cfg)?;
    let raw = fs::read_to_string(Step::Coarse.directory(cfg).join("crystal.fmt"))?;
    let header = qe_data::xml::numbers(
        &raw.split_whitespace()
            .take(24)
            .collect::<Vec<_>>()
            .join(" "),
    )?;
    ensure!(
        header.len() == 24
            && header[0] == geometry.atoms.len() as f64
            && (header[23] - geometry.alat).abs() < 1e-7 * geometry.alat.abs().max(1.)
            && header[4..13]
                .chunks_exact(3)
                .zip(&geometry.lattice)
                .all(|(a, b)| a
                    .iter()
                    .zip(b)
                    .all(|(x, y)| (x * header[23] - y).abs() < 1e-7)),
        "input_conflict: stage 9 QE and EPW absolute lattices or atom counts differ"
    );
    ensure!(
        bg.iter()
            .flatten()
            .zip(geometry.reciprocal.iter().flatten())
            .all(|(a, b)| (a - b).abs() < 1e-7),
        "input_conflict: stage 9 QE and EPW reciprocal lattices differ"
    );
    Ok((geometry, states.nbnd))
}

pub fn qe_input(cfg: &Config) -> Result<String> {
    ensure!(
        request::qe_enabled(cfg),
        "configuration: stage 9 qe-g is not configured"
    );
    let (geometry, _) = qe_source(cfg)?;
    let r = request::load(cfg)?;
    let k = cart(r.k, &geometry.reciprocal);
    let mut params: qf_config::SectionMap = cfg.native_value(&[STAGE, "qe_g", "ph", "INPUTPH"])?;
    for (key, value) in [
        ("ldisp", json!(true)),
        ("qplot", json!(true)),
        ("q_in_band_form", json!(false)),
        ("electron_phonon", json!("prt")),
        ("recover", json!(false)),
        ("lqdir", json!(true)),
        ("only_init", json!(false)),
        ("only_wfc", json!(false)),
        ("fildyn", json!("path.dyn.xml")),
        ("fildvscf", json!("dvscf")),
        ("trans", json!(true)),
        ("kx", json!(k[0])),
        ("ky", json!(k[1])),
        ("kz", json!(k[2])),
    ] {
        params.insert(key.into(), value);
    }
    let mut input = qf_input::ph::render_inputph(&cfg.qe.prefix, "./out", &params);
    let q = sampling(cfg, "qe-g")?.0;
    input.push_str(&format!("{}\n", q.len()));
    for point in q {
        let p = cart(point.crystal, &geometry.reciprocal);
        input.push_str(&format!("{:.16e} {:.16e} {:.16e} 1\n", p[0], p[1], p[2]));
    }
    Ok(input)
}

pub fn prepare(cfg: &Config, role: &str) -> Result<()> {
    ensure!(
        request::branches(cfg).any(|selected| selected == role),
        "configuration: unknown or disabled stage 9 task"
    );
    let dir = directory(cfg, role);
    fs::create_dir_all(&dir)?;
    if role == "qe-g" {
        let input = qe_input(cfg)?;
        let source = layout::path(&cfg.work_dir, "scf/snapshot");
        qe_data::save::copy_tree_reported(&source, &dir.join("out"), &cfg.work_dir)?;
        crate::foundation::reuse_files::report(&cfg.work_dir, [Step::Coarse.directory(cfg).join("crystal.fmt")]);
        fs::write(dir.join("ph.in"), input)?;
    } else {
        interpolation::phonon_comparison::link_model(cfg, &dir)?;
        let q = sampling(cfg, role)?
            .0
            .into_iter()
            .map(|p| p.crystal)
            .collect::<Vec<_>>();
        EpwConfig::write_points(&dir, &[request::load(cfg)?.k], &q)?;
        if role == "epw-nesting" {
            fs::remove_file(dir.join("kpoints.dat"))?;
        }
        fs::write(dir.join("epw.in"), epw_input(cfg, role)?)?;
        match request::load(cfg)?.fermi_source.as_str() {
            "f2" => crate::foundation::reuse_files::report(&cfg.work_dir, [layout::path(&cfg.work_dir,"nscf/out").join(format!("{}.save/data-file-schema.xml",cfg.qe.prefix))]),
            "scf" => crate::foundation::reuse_files::report(&cfg.work_dir, [scf_xml(cfg)]),
            _ => (),
        }
    }
    Ok(())
}
pub fn prepare_all(cfg: &Config) -> Result<()> {
    for role in request::branches(cfg) {
        prepare(cfg, role)?;
    }
    Ok(())
}

pub fn run(cfg: &Config, role: &str) -> Result<()> {
    prepare(cfg, role)?;
    let dir = directory(cfg, role);
    if role == "qe-g" {
        qe_data::execution::run(
            &cfg.programs.ph,
            &dir.join("ph.in"),
            &dir,
            &cfg.programs.launcher,
            crate::foundation::stage::Backend::Local,
            "ph",
            false,
        )?;
    } else {
        interpolation::coarse::run_epw(
            &EpwConfig::from_config(cfg)?,
            &dir,
            "epw.in",
            &cfg.programs.launcher,
            crate::foundation::stage::Backend::Local,
        )?;
    }
    Ok(())
}
