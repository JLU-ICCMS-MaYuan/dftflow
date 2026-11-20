//! 核验每个直接科学结果并独立导出；结果包只包含数值与重绘信息。
use super::{
    inputs, parse,
    request::{self, Request},
    BRANCHES, STAGE,
};
use crate::{
    foundation::{config::Config, store},
    interpolation::{comparison::PathPoint, comparison_data::Tick},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::PathBuf};

#[derive(Serialize, Deserialize)]
pub struct Bundle {
    pub schema_version: u32,
    pub role: String,
    pub model_batch: String,
    pub request: Request,
    pub path: Vec<PathPoint>,
    pub ticks: Vec<Tick>,
    pub reciprocal: [[f64; 3]; 3],
    pub dimensions: Option<[usize; 2]>,
    pub acoustic_cutoff_mev: f64,
    pub actual_input: String,
    pub native_parameters: Value,
    pub fermi_ev: Option<f64>,
    pub matrix: Option<parse::GData>,
    pub nesting: Option<parse::NestingData>,
}
pub fn output(cfg: &Config) -> PathBuf {
    crate::foundation::stage_results::root(cfg).join(STAGE)
}

fn selection(cfg: &Config, role: &str) -> Result<()> {
    let path = inputs::directory(cfg, role).join("selecq.fmt");
    let values = fs::read_to_string(path)?
        .split_whitespace()
        .map(str::parse::<usize>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let n = inputs::sampling(cfg, role)?.0.len();
    ensure!(
        values.len() == n + 2 && values[..2] == [n, n] && values[2..].iter().copied().eq(1..=n),
        "data_invalid: stage 9 {role} native q selection does not cover the entire requested path"
    );
    Ok(())
}

pub fn read(cfg: &Config, role: &str) -> Result<Bundle> {
    let request = request::load(cfg)?;
    let dir = inputs::directory(cfg, role);
    let (path, ticks) = inputs::sampling(cfg, role)?;
    let reciprocal = inputs::reciprocal(cfg)?;
    let q = path
        .iter()
        .map(|p| inputs::native_point(role, p.crystal, &reciprocal))
        .collect::<Vec<_>>();
    let k = inputs::native_point(role, request.k, &reciprocal);
    let actual_input =
        fs::read_to_string(dir.join(if role == "qe-g" { "ph.in" } else { "epw.in" }))?;
    let expected = if role == "qe-g" {
        inputs::qe_input(cfg)?
    } else {
        inputs::epw_input(cfg, role)?
    };
    ensure!(
        actual_input == expected,
        "input_conflict: stage 9 {role} scientific request changed"
    );
    if role != "qe-g" {
        selection(cfg, role)?;
        let saved = crate::interpolation::native_sampling::epw(&fs::read_to_string(
            dir.join("qpoints.dat"),
        )?)?;
        ensure!(
            saved.len() == path.len()
                && saved
                    .iter()
                    .zip(&path)
                    .all(|(a, b)| parse::close(a, &b.crystal, 1e-12)),
            "input_conflict: stage 9 {role} saved q sampling changed"
        );
        if role == "epw-g" {
            let saved = crate::interpolation::native_sampling::epw(&fs::read_to_string(
                dir.join("kpoints.dat"),
            )?)?;
            ensure!(
                saved == [request.k],
                "input_conflict: stage 9 epw-g must retain its requested single k"
            );
        }
    }
    let log = dir.join(if role == "qe-g" { "ph.out" } else { "epw.out" });
    let text = fs::read_to_string(&log)?;
    if role == "qe-g" {
        qf_io::qe_completion::checked_log(&log, false)?;
    }
    let acoustic_cutoff_mev = if role == "epw-nesting" {
        0.01
    } else {
        let call: Value = cfg.native_value(&[STAGE, "epw_g", "epw", "INPUTEPW"])?;
        let cm1: f64 = match call.get("eps_acoustic").and_then(Value::as_f64) {
            Some(value) => value,
            None => cfg.native_value(&[
                crate::foundation::native_config::COARSE,
                "epw",
                "INPUTEPW",
                "eps_acoustic",
            ])?,
        };
        ensure!(
            cm1.is_finite() && cm1 >= 0.,
            "configuration: invalid stage 9 acoustic cutoff"
        );
        (cm1 / crate::interpolation::differences::MEV_CM1).max(0.01)
    };
    let mut dimensions = None;
    let matrix = if role != "epw-nesting" {
        let bands = if role == "qe-g" {
            inputs::qe_source(cfg)?.1
        } else {
            cfg.wannier.num_wann as usize
        };
        let modes = crate::qe_data::qe_config::QeSettings::from_config(cfg)?
            .cell
            .positions
            .len()
            * 3;
        dimensions = Some([bands, modes]);
        let mut data = parse::matrix(&text, role != "qe-g", &q, k, bands, modes)?;
        frequency_status(&mut data, acoustic_cutoff_mev);
        validate_objects(&request, role, &data)?;
        Some(data)
    } else {
        None
    };
    let nesting = if role == "epw-nesting" {
        Some(parse::nesting(&text, &q)?)
    } else {
        None
    };
    Ok(Bundle {
        schema_version: 1,
        role: role.into(),
        model_batch: crate::foundation::readable_state::read(
            &cfg.work_dir,
            crate::foundation::stages::Step::Coarse,
        )?
        .get("Stage", "Batch")
        .unwrap_or("existing")
        .into(),
        request,
        path,
        ticks,
        reciprocal,
        dimensions,
        acoustic_cutoff_mev,
        actual_input,
        native_parameters: cfg.native_value(&[STAGE, inputs::call(role)])?,
        fermi_ev: if role == "qe-g" {
            None
        } else {
            Some(inputs::fermi(cfg, role)?)
        },
        matrix,
        nesting,
    })
}

/// 检查完整原生表的平均组；图中可只选择已经平均组的一个代表。
pub fn validate_objects(request: &Request, role: &str, data: &parse::GData) -> Result<()> {
    let qe = role == "qe-g";
    let pairs = request
        .band_pairs
        .iter()
        .map(|p| if qe { p.qe } else { p.epw })
        .collect::<BTreeSet<_>>();
    let modes = request
        .mode_pairs
        .iter()
        .map(|p| p[usize::from(!qe)])
        .collect::<BTreeSet<_>>();
    for point in &data.points {
        for pair in &pairs {
            for mode in &modes {
                let selected = point
                    .rows
                    .iter()
                    .find(|r| [r.ibnd, r.jbnd] == *pair && r.mode == *mode)
                    .context("data_invalid: selected stage 9 band/mode object missing")?;
                if selected.frequency_status != "valid" {
                    continue;
                }
                for row in &point.rows {
                    let di = (row.enk_ev - selected.enk_ev).abs();
                    let dj = (row.enkq_ev - selected.enkq_ev).abs();
                    let dw = (row.omega_mev - selected.omega_mev).abs();
                    // 四位小数的电子能量无法分辨 0.01 meV 邻近组界；不偷偷放大简并容差。
                    ensure!(!(di > 1e-10 && di < 0.00011) && !(dj > 1e-10 && dj < 0.00011), "data_invalid: printed electronic energies cannot resolve the selected degenerate group");
                    if di < 1e-5 && dj < 1e-5 && dw < 0.01 {
                        ensure!((row.g_sym_mev - selected.g_sym_mev).abs() <= 1e-7 * selected.g_sym_mev.abs().max(1.), "data_invalid: ambiguous degenerate group has inconsistent native g_sym");
                    }
                }
            }
        }
    }
    Ok(())
}

fn frequency_status(data: &mut parse::GData, cutoff: f64) {
    for row in data.points.iter_mut().flat_map(|p| &mut p.rows) {
        row.frequency_status = if row.omega_mev < 0. {
            "imaginary; native zero is not a physical absence of coupling".into()
        } else if row.omega_mev <= cutoff {
            format!("near-zero acoustic below {cutoff:.8e} meV; native zero is not a physical absence of coupling")
        } else {
            "valid".into()
        };
    }
}

/// 比较平均空间维数，不要求两套程序同号或逐个规范相位一致。
pub(crate) fn group_signature(
    point: &parse::GPoint,
    bands: [usize; 2],
    mode: usize,
) -> Result<[usize; 3]> {
    let selected = point
        .rows
        .iter()
        .find(|r| r.ibnd == bands[0] && r.jbnd == bands[1] && r.mode == mode)
        .context("data_invalid: selected comparison group missing")?;
    let initial = point
        .rows
        .iter()
        .filter(|r| (r.enk_ev - selected.enk_ev).abs() < 1e-5)
        .map(|r| r.ibnd)
        .collect::<BTreeSet<_>>();
    let final_e = point
        .rows
        .iter()
        .filter(|r| (r.enkq_ev - selected.enkq_ev).abs() < 1e-5)
        .map(|r| r.jbnd)
        .collect::<BTreeSet<_>>();
    let modes = point
        .rows
        .iter()
        .filter(|r| (r.omega_mev - selected.omega_mev).abs() < 0.01)
        .map(|r| r.mode)
        .collect::<BTreeSet<_>>();
    Ok([initial.len(), final_e.len(), modes.len()])
}

pub fn export(cfg: &Config, role: &str) -> Result<Bundle> {
    let bundle = read(cfg, role)?;
    let output = output(cfg);
    fs::create_dir_all(&output)?;
    // 完整原生表保存在轻量 JSON，CSV 方便逐项复查，不包括大模型或 payload。
    store::write(&output.join(format!("{role}.json")), &bundle)?;
    let mut csv = if bundle.matrix.is_some() {
        String::from("point,segment,distance_2pi_alat,q1_crystal,q2_crystal,q3_crystal,ibnd,jbnd,spin,mode,enk_eV,enkq_eV,omega_meV,g_sym_meV,raw_meV,re_meV,im_meV,frequency_status\n")
    } else {
        String::from(
            "point,segment,distance_2pi_alat,q1_crystal,q2_crystal,q3_crystal,native_nesting\n",
        )
    };
    for (i, point) in bundle.path.iter().enumerate() {
        let prefix = format!(
            "{},{},{:.16e},{:.16e},{:.16e},{:.16e}",
            i + 1,
            point.segment_id,
            point.distance,
            point.crystal[0],
            point.crystal[1],
            point.crystal[2]
        );
        if let Some(data) = &bundle.matrix {
            for row in &data.points[i].rows {
                let optional = |v: Option<f64>| v.map(|v| format!("{v:.16e}")).unwrap_or_default();
                csv.push_str(&format!(
                    "{prefix},{},{},{},{},{:.16e},{:.16e},{:.16e},{:.16e},{},{},{},{}\n",
                    row.ibnd,
                    row.jbnd,
                    row.spin,
                    row.mode,
                    row.enk_ev,
                    row.enkq_ev,
                    row.omega_mev,
                    row.g_sym_mev,
                    optional(row.raw_mev),
                    optional(row.re_mev),
                    optional(row.im_mev),
                    row.frequency_status
                ));
            }
        } else if let Some(data) = &bundle.nesting {
            csv.push_str(&format!("{prefix},{:.16e}\n", data.points[i].value));
        }
    }
    store::atomic_bytes(&output.join(format!("{role}.csv")), csv.as_bytes())?;
    Ok(bundle)
}

pub fn validate(cfg: &Config) -> Result<()> {
    for role in BRANCHES {
        read(cfg, role)?;
    }
    Ok(())
}

pub fn load_bundle(cfg: &Config, role: &str) -> Result<Bundle> {
    let mut bundle: Bundle = store::read(&output(cfg).join(format!("{role}.json")))?;
    ensure!(
        bundle.schema_version == 1 && bundle.role == role && !bundle.path.is_empty(),
        "data_invalid: stage 9 plot bundle invalid"
    );
    ensure!(
        bundle.path.iter().all(|p| p.distance.is_finite()
            && p.distance >= 0.
            && p.crystal.iter().all(|v| v.is_finite()))
            && bundle
                .path
                .windows(2)
                .all(|p| p[0].segment_id <= p[1].segment_id
                    && p[0].distance <= p[1].distance + 1e-10),
        "data_invalid: nonfinite stage 9 plot sampling"
    );
    ensure!(
        bundle.acoustic_cutoff_mev.is_finite() && bundle.acoustic_cutoff_mev >= 0.,
        "data_invalid: invalid saved acoustic cutoff"
    );
    if let Some(data) = &mut bundle.matrix {
        frequency_status(data, bundle.acoustic_cutoff_mev);
        ensure!(
            data.points.len() == bundle.path.len(),
            "data_invalid: incomplete matrix plot data"
        );
        let [bands, modes] = bundle
            .dimensions
            .context("data_invalid: matrix plot dimensions missing")?;
        for (point, path) in data.points.iter().zip(&bundle.path) {
            parse::validate_window_table(point, data.band_window, bands, modes)?;
            ensure!(
                parse::close(
                    &point.q,
                    &inputs::native_point(role, path.crystal, &bundle.reciprocal),
                    5.1e-8
                ) && parse::close(
                    &point.k,
                    &inputs::native_point(role, bundle.request.k, &bundle.reciprocal),
                    5.1e-8
                ),
                "data_invalid: saved matrix plot coordinates disagree"
            );
        }
        validate_objects(&bundle.request, role, data)?;
    } else {
        let data = bundle
            .nesting
            .as_ref()
            .context("data_invalid: plot bundle missing science")?;
        ensure!(
            data.points.len() == bundle.path.len()
                && data
                    .points
                    .iter()
                    .all(|p| p.value.is_finite() && p.value >= 0.),
            "data_invalid: incomplete nesting plot data"
        );
        ensure!(
            data.points
                .iter()
                .zip(&bundle.path)
                .all(|(p, path)| parse::close(
                    &p.q,
                    &inputs::native_point(role, path.crystal, &bundle.reciprocal),
                    5.1e-6
                )),
            "data_invalid: saved nesting coordinates disagree"
        );
    }
    Ok(bundle)
}
