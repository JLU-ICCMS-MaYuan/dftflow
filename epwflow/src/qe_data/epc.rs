//! 第 4 步经典 QE EPC：共同电子输入、原生逐点格式及独立归集。
use super::{
    manifest::{PhResponse, QPoint},
    qe_config::QeSettings,
    xml,
};
use crate::foundation::{config::Config, stages::Step, store};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spectrum {
    pub q: [f64; 3],
    pub w2: Vec<f64>,
    pub smearings: Vec<f64>,
    pub dos: Vec<f64>,
    pub fermi_ev: Vec<f64>,
    pub lambda: Vec<Vec<f64>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Point {
    pub global_index: usize,
    pub local_index: usize,
    pub q: [f64; 3],
    pub weight: usize,
    pub spectrum: Spectrum,
    pub elements: Vec<String>,
    /// 每个模式的质量加权元素模方；由同批 GF 逐模复核。
    pub mode_weights: Vec<Vec<f64>>,
    pub files: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Collection {
    pub schema_version: u32,
    pub input_key: String,
    pub points: Vec<Point>,
}

pub fn parse(path: &Path) -> Result<Spectrum> {
    let text = fs::read_to_string(path)?;
    let mut lines = text.lines().filter(|s| !s.trim().is_empty());
    let header = xml::numbers(lines.next().context("data_invalid: EPC header missing")?)?;
    ensure!(
        header.len() == 5,
        "data_invalid: invalid EPC header {}",
        path.display()
    );
    let (ns, nm) = (header[3] as usize, header[4] as usize);
    ensure!(
        ns > 0
            && ns <= 50
            && nm > 0
            && nm <= 100
            && header[3] == ns as f64
            && header[4] == nm as f64,
        "not_applicable: native lambda.x supports 1..50 smearings and 1..100 modes"
    );
    let mut w2 = vec![];
    while w2.len() < nm {
        w2.extend(xml::numbers(
            lines
                .next()
                .context("data_invalid: truncated EPC frequencies")?,
        )?);
    }
    ensure!(w2.len() == nm, "data_invalid: EPC mode count mismatch");
    let broad = regex::Regex::new(r"Gaussian Broadening:\s*([\d.Ee+\-]+)\s+Ry, ngauss=\s*0\s*$")?;
    let dos_re = regex::Regex::new(r"DOS\s*=\s*([\d.Ee+\-]+).*Ef=\s*([\d.Ee+\-]+)")?;
    let mode =
        regex::Regex::new(r"lambda\(\s*(\d+)\)\s*=\s*([\d.Ee+\-]+)\s+gamma=\s*([\d.Ee+\-]+)")?;
    let mut result = Spectrum {
        q: [header[0], header[1], header[2]],
        w2,
        smearings: vec![],
        dos: vec![],
        fermi_ev: vec![],
        lambda: vec![],
    };
    for _ in 0..ns {
        let cap = broad
            .captures(
                lines
                    .next()
                    .context("data_invalid: missing EPC broadening")?,
            )
            .context("data_invalid: invalid EPC broadening")?;
        let sigma: f64 = cap[1].parse()?;
        ensure!(
            sigma.is_finite()
                && sigma > 0.
                && result.smearings.last().is_none_or(|old| *old < sigma),
            "data_invalid: invalid EPC smearing order"
        );
        result.smearings.push(sigma);
        let cap = dos_re
            .captures(lines.next().context("data_invalid: EPC DOS missing")?)
            .context("data_invalid: invalid EPC DOS")?;
        let dos: f64 = cap[1].parse()?;
        let ef: f64 = cap[2].parse()?;
        ensure!(
            dos.is_finite() && dos > 0. && ef.is_finite(),
            "not_applicable: EPC requires finite metallic DOS"
        );
        result.dos.push(dos);
        result.fermi_ev.push(ef);
        let mut values = vec![];
        for nu in 1..=nm {
            let cap = mode
                .captures(lines.next().context("data_invalid: truncated EPC modes")?)
                .context("data_invalid: invalid EPC mode")?;
            let value: f64 = cap[2].parse()?;
            let gamma: f64 = cap[3].parse()?;
            ensure!(
                cap[1].parse::<usize>()? == nu && value.is_finite() && gamma.is_finite(),
                "data_invalid: EPC mode identity/nonfinite value"
            );
            values.push(value);
        }
        result.lambda.push(values);
    }
    ensure!(lines.next().is_none(), "data_invalid: trailing EPC records");
    Ok(result)
}

fn same_q(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1.1e-6)
}

/// 共同电子任务只执行一次；完全复用 SCF 物理输入，显式记录稠密网格。
pub fn prepare_electrons(qe: &QeSettings, work: &Path) -> Result<PathBuf> {
    let cfg = qe.config;
    let stage = Step::Phonon.directory(cfg);
    let dir = stage.join("epc-electrons");
    fs::create_dir_all(&dir)?;
    let mut grid = [0u32; 3];
    fn gcd(a: u32, b: u32) -> u32 {
        if b == 0 {
            a
        } else {
            gcd(b, a % b)
        }
    }
    for (i, g) in grid.iter_mut().enumerate() {
        let coarse = cfg.qe.scf.k_grid[i];
        let q = cfg.phonon.q_grid[i];
        let unit = coarse
            .checked_mul(q / gcd(coarse, q))
            .context("configuration: EPC grid overflow")?;
        *g = unit
            .checked_mul(cfg.qe.nscf.k_grid[i].div_ceil(unit).max(1))
            .context("configuration: EPC dense grid overflow")?;
        ensure!(
            cfg.qe.scf.k_shift[i] == 0,
            "not_applicable: interpolated EPC requires an unshifted PH electronic grid"
        );
    }
    let mut input = qe.scf_input("./out")?;
    input = regex::Regex::new(r"(?im)^\s*calculation\s*=.*$")?
        .replace(&input, " calculation='nscf'")
        .into_owned();
    // SCF XML 决定 PH 带数；稠密计算不能沿用独立 NSCF 的另一套 nbnd。
    let schema = crate::foundation::layout::path(work, "scf/snapshot")
        .join(format!("{}.save/data-file-schema.xml", cfg.qe.prefix));
    let text = fs::read_to_string(&schema)?;
    let doc = roxmltree::Document::parse(&text)?;
    let nbnd = xml::text(doc.root_element(), "nbnd")?
        .trim()
        .parse::<usize>()?;
    input = regex::Regex::new(r"(?im)^\s*(?:nbnd|la2[fF])\s*=.*\n")?
        .replace_all(&input, "")
        .into_owned();
    input = input.replacen(
        "&SYSTEM",
        &format!("&SYSTEM\n la2F=.true.\n nbnd={nbnd}"),
        1,
    );
    let card = regex::Regex::new(r"(?is)K_POINTS.*$")?;
    input = card
        .replace(
            &input,
            format!(
                "K_POINTS automatic\n{} {} {} 0 0 0\n",
                grid[0], grid[1], grid[2]
            ),
        )
        .into_owned();
    let key = store::hash_bytes(&serde_json::to_vec(&(
        input.clone(),
        store::hash_file(&schema)?,
        store::hash_file(&cfg.programs.pw.path)?,
    ))?);
    let record = dir.join("completed.json");
    let a2f = dir.join(format!("out/{}.a2Fsave", cfg.qe.prefix));
    if record.is_file() {
        let old: serde_json::Value = store::read(&record)?;
        ensure!(old["key"]==key,"input_conflict: EPC common electronic inputs changed; retain existing results and use a separate workspace");
        ensure!(
            old["a2Fsave"] == store::hash_file(&a2f)?,
            "data_invalid: EPC a2Fsave changed"
        );
        qf_io::qe_completion::checked_log(&dir.join("epc_electrons.out"), false)?;
        return Ok(a2f);
    }
    if !crate::foundation::native_jobs::continuing(&dir, "epc_electrons")? {
        crate::foundation::workspace_data::stage_ground_state(
            &crate::foundation::layout::path(work, "scf/snapshot"),
            &dir.join("out"),
            &cfg.qe.prefix,
        )?;
        fs::write(dir.join("epc_electrons.in"), &input)?;
    }
    super::execution::run(
        &cfg.programs.pw,
        &dir.join("epc_electrons.in"),
        &dir,
        &cfg.programs.launcher,
        crate::foundation::stage::Backend::Local,
        "epc_electrons",
        false,
    )?;
    let values = xml::numbers(&fs::read_to_string(&a2f)?)?;
    ensure!(
        values.len() > 2
            && values[0] == nbnd as f64
            && values[1] > 0.
            && values
                .get(2 + (nbnd + 4) * values[1] as usize..2 + (nbnd + 4) * values[1] as usize + 3)
                == Some(grid.map(f64::from).as_slice()),
        "data_invalid: incompatible a2Fsave band count/dense grid"
    );
    store::write(
        &record,
        &serde_json::json!({"key":key,"grid":grid,"nbnd":nbnd,"a2Fsave":store::hash_file(&a2f)?}),
    )?;
    Ok(a2f)
}

/// 原生 Cartesian GF 的第一颗星与同次 PH 位移逐模收缩，拒绝无法配对的简并基。
fn projection(
    path: &Path,
    local_index: usize,
    spectrum: &Spectrum,
    dyn_file: &Path,
    cfg: &Config,
) -> Result<(Vec<String>, Vec<Vec<f64>>, usize)> {
    let text = fs::read_to_string(dyn_file)?;
    let doc = roxmltree::Document::parse(&text)?;
    let root = doc.root_element();
    let qe = QeSettings::from_config(cfg)?;
    let atom_elements = qe
        .cell
        .elements
        .iter()
        .zip(&qe.cell.counts)
        .flat_map(|(e, n)| std::iter::repeat_n(e.clone(), *n))
        .collect::<Vec<_>>();
    let nm = spectrum.w2.len();
    ensure!(
        nm == atom_elements.len() * 3,
        "data_invalid: EPC structure/mode count mismatch"
    );
    let masses = (1..=atom_elements.len())
        .map(|a| -> Result<f64> {
            let atom = root
                .descendants()
                .find(|n| n.has_tag_name(format!("ATOM.{a}").as_str()))
                .context("data_invalid: EPC dynamical atom missing")?;
            let index: usize = atom
                .attribute("INDEX")
                .context("data_invalid: EPC atom mass index missing")?
                .parse()?;
            let mass: f64 = xml::text(root, &format!("MASS.{index}"))?.trim().parse()?;
            ensure!(
                mass.is_finite() && mass > 0.,
                "data_invalid: EPC dynamical mass invalid"
            );
            Ok(mass)
        })
        .collect::<Result<Vec<_>>>()?;
    let mut vectors = vec![];
    let mut weights = vec![];
    const AMU_RY: f64 = 1.66053906660e-27 / 9.1093837015e-31 / 2.;
    const RY_TO_THZ: f64 = 4.3597447222071e-18 / 2. / 6.62607015e-34 / 1e12;
    for m in 0..nm {
        let frequency = xml::numbers(xml::text(root, &format!("OMEGA.{}", m + 1))?)?[0];
        let printed_tolerance = if spectrum.w2[m] == 0. {
            1e-20
        } else {
            0.51 * 10f64.powi(spectrum.w2[m].abs().log10().floor() as i32 - 5)
        };
        ensure!(
            (frequency.signum() * (frequency / RY_TO_THZ).powi(2) - spectrum.w2[m]).abs()
                <= printed_tolerance,
            "data_invalid: EPC/dynamical basis frequency mismatch at mode {}",
            m + 1
        );
        let v = xml::numbers(xml::text(root, &format!("DISPLACEMENT.{}", m + 1))?)?;
        ensure!(
            v.len() == 2 * nm,
            "data_invalid: incomplete EPC eigenvectors"
        );
        let norm: f64 = v
            .chunks_exact(6)
            .zip(&masses)
            .map(|(v, mass)| mass * v.iter().map(|x| x * x).sum::<f64>())
            .sum();
        ensure!(
            norm.is_finite() && norm > 0.,
            "data_invalid: zero EPC eigenvector"
        );
        let mut w = vec![0.; qe.cell.elements.len()];
        for ((v, e), mass) in v.chunks_exact(6).zip(&atom_elements).zip(&masses) {
            let i = qe.cell.elements.iter().position(|x| x == e).unwrap();
            w[i] += mass * v.iter().map(|x| x * x).sum::<f64>() / norm;
        }
        weights.push(w);
        vectors.push(
            v.iter()
                .map(|x| x / (norm * AMU_RY).sqrt())
                .collect::<Vec<_>>(),
        );
    }
    for i in 0..nm {
        for j in 0..=i {
            let mut re = 0.;
            let mut im = 0.;
            for a in 0..atom_elements.len() {
                for k in 3 * a..3 * a + 3 {
                    let u = &vectors[i];
                    let v = &vectors[j];
                    let mass = masses[a] * AMU_RY;
                    re += (u[2 * k] * v[2 * k] + u[2 * k + 1] * v[2 * k + 1]) * mass;
                    im += (u[2 * k] * v[2 * k + 1] - u[2 * k + 1] * v[2 * k]) * mass;
                }
            }
            ensure!(
                (re - if i == j { 1. } else { 0. }).abs() < 1e-8 && im.abs() < 1e-8,
                "data_invalid: incomplete/nonorthogonal EPC mass-weighted eigenbasis"
            );
        }
    }
    let mut star = None;
    for s in 0..spectrum.smearings.len() {
        let raw = fs::read_to_string(path.join(format!("a2Fq2r.{}.{}", 51 + s, local_index)))?;
        let lines = raw.lines().collect::<Vec<_>>();
        let first = xml::numbers(lines.first().context("data_invalid: missing GF header")?)?;
        ensure!(
            first.len() == 3
                // elph.inp_lambda 的展宽只打印三位小数，按其原生精度配对。
                && (first[0] - spectrum.smearings[s]).abs() <= 5.01e-4
                && (first[2] - spectrum.dos[s]).abs() < 5.1e-7,
            "data_invalid: EPC GF smearing/DOS mismatch"
        );
        let count: usize = lines
            .get(1)
            .context("data_invalid: missing q star")?
            .trim()
            .parse()?;
        ensure!(
            count > 0 && star.is_none_or(|old| old == count),
            "data_invalid: inconsistent EPC star weights"
        );
        star = Some(count);
        let matrices = gf_matrices(&raw, nm / 3)?;
        ensure!(
            matrices.len() == count && same_q(matrices[0].0, spectrum.q),
            "data_invalid: EPC GF q star mismatch"
        );
        let matrix = &matrices[0].1;
        let mut predictions = vec![0.; nm];
        let mut tolerances = vec![0.; nm];
        for (m, v) in vectors.iter().enumerate() {
            if spectrum.w2[m].abs().sqrt() * 109737.315685 < 20. {
                continue;
            }
            let mut sum = 0.;
            let mut round_bound = 0.;
            for i in 0..nm {
                for j in 0..nm {
                    let (ar, ai) = (v[2 * i], v[2 * i + 1]);
                    let (br, bi) = (v[2 * j], v[2 * j + 1]);
                    let g = matrix[i * nm + j];
                    sum += (ar * br + ai * bi) * g[0] + (ai * br - ar * bi) * g[1];
                    round_bound += (ar.hypot(ai) * br.hypot(bi)) * 7.1e-9;
                }
            }
            predictions[m] = sum / 2. / spectrum.w2[m] / first[2];
            tolerances[m] = 5.1e-5
                + round_bound / 2. / spectrum.w2[m].abs() / first[2]
                + predictions[m].abs() * 2e-5;
        }
        let mut begin = 0;
        while begin < nm {
            let mut end = begin + 1;
            // 原生按打印精度完全简并的组；不用近频率猜测基底。
            while end < nm && spectrum.w2[end] == spectrum.w2[begin] {
                end += 1;
            }
            if spectrum.w2[begin].abs().sqrt() * 109737.315685 >= 20. {
                let paired = (begin..end)
                    .all(|m| (predictions[m] - spectrum.lambda[s][m]).abs() <= tolerances[m]);
                if !paired {
                    // PH 写完 XML 后可在简并子空间作对称性旋转。只有元素投影算符
                    // 在该空间为标量时，元素贡献才与这次旋转无关；同时核对 GF 的迹。
                    let native: f64 = spectrum.lambda[s][begin..end].iter().sum();
                    let projected: f64 = predictions[begin..end].iter().sum();
                    let tol: f64 = tolerances[begin..end].iter().sum();
                    ensure!(end-begin>1 && (native-projected).abs()<=tol,"data_invalid: EPC eigenbasis cannot be paired: smearing {} modes {}..{} native={} GF trace={} tolerance={}; PH retained",s+1,begin+1,end,native,projected,tol);
                    for e in 0..qe.cell.elements.len() {
                        let weight = weights[begin][e];
                        for i in begin..end {
                            for j in begin..end {
                                let mut re = 0.;
                                let mut im = 0.;
                                for (a, element) in atom_elements.iter().enumerate() {
                                    if element != &qe.cell.elements[e] {
                                        continue;
                                    }
                                    for k in 3 * a..3 * a + 3 {
                                        let vi = &vectors[i];
                                        let vj = &vectors[j];
                                        let mass = masses[a] * AMU_RY;
                                        re += (vi[2 * k] * vj[2 * k]
                                            + vi[2 * k + 1] * vj[2 * k + 1])
                                            * mass;
                                        im += (vi[2 * k] * vj[2 * k + 1]
                                            - vi[2 * k + 1] * vj[2 * k])
                                            * mass;
                                    }
                                }
                                ensure!((re-if i==j {weight}else{0.}).abs()<1e-7 && im.abs()<1e-7,"not_applicable: unmatched degenerate EPC basis mixes element projectors; cannot infer element lambda from frequency labels");
                            }
                        }
                    }
                }
            }
            begin = end;
        }
    }
    Ok((qe.cell.elements, weights, star.unwrap()))
}

pub fn gf_matrices(raw: &str, nat: usize) -> Result<Vec<([f64; 3], Vec<[f64; 2]>)>> {
    let lines = raw.lines().collect::<Vec<_>>();
    let mut result = vec![];
    let n = nat * 3;
    let mut pos = 0;
    while pos < lines.len() {
        if !lines[pos].trim_start().starts_with("q =") {
            pos += 1;
            continue;
        }
        let qtext = lines[pos]
            .split_once('(')
            .context("data_invalid: GF q")?
            .1
            .split_once(')')
            .context("data_invalid: GF q")?
            .0;
        let q = xml::vector(qtext)?;
        pos += 1;
        let mut matrix = vec![[0.; 2]; n * n];
        for a in 0..nat {
            for b in 0..nat {
                while pos < lines.len() && lines[pos].trim().is_empty() {
                    pos += 1;
                }
                let ids =
                    xml::numbers(lines.get(pos).context("data_invalid: truncated GF atoms")?)?;
                pos += 1;
                ensure!(
                    ids == vec![(a + 1) as f64, (b + 1) as f64],
                    "data_invalid: GF atom identity"
                );
                for i in 0..3 {
                    let v = xml::numbers(lines.get(pos).context("data_invalid: truncated GF")?)?;
                    pos += 1;
                    ensure!(v.len() == 6, "data_invalid: GF matrix row");
                    for j in 0..3 {
                        matrix[(3 * a + i) * n + 3 * b + j] = [v[2 * j], v[2 * j + 1]];
                    }
                }
            }
        }
        result.push((q, matrix));
    }
    Ok(result)
}

fn copy_owned(source: &Path, target: &Path) -> Result<String> {
    let temp = target.with_extension(format!("copy-{}", store::token()));
    let copied: Result<String> = (|| {
        let hash = store::hash_file(source)?;
        fs::copy(source, &temp)?;
        ensure!(
            store::hash_file(&temp)? == hash && store::hash_file(source)? == hash,
            "input_conflict: EPC source changed during collection"
        );
        fs::rename(&temp, target)?;
        Ok(hash)
    })();
    if copied.is_err() {
        let _ = fs::remove_file(&temp);
    }
    copied
}

/// 所有本地文件的 q 后缀都来自显式任务映射；坐标先核对再复制。
fn copy_point(
    source: &Path,
    staging: &Path,
    q: &QPoint,
) -> Result<(Spectrum, BTreeMap<String, String>, PathBuf)> {
    let file = source.join(format!("elph.inp_lambda.{}", q.local_index));
    let spectrum = parse(&file)?;
    ensure!(
        same_q(spectrum.q, q.cartesian),
        "data_invalid: EPC q mismatch at global q={}",
        q.global_index
    );
    let local = staging.join(format!("elph-point-{}", q.local_index));
    fs::create_dir_all(&local)?;
    for dir in [staging, &local] {
        ensure!(
            !fs::symlink_metadata(dir)?.file_type().is_symlink(),
            "input_conflict: EPC staging directory is a link"
        );
    }
    let mut files = BTreeMap::new();
    for (src, dst, local_name) in std::iter::once((
        file,
        format!("elph.inp_lambda.{}", q.global_index),
        format!("elph.inp_lambda.{}", q.local_index),
    ))
    .chain((0..spectrum.smearings.len()).map(|s| {
        (
            source.join(format!("a2Fq2r.{}.{}", 51 + s, q.local_index)),
            format!("a2Fq2r.{}.{}", 51 + s, q.global_index),
            format!("a2Fq2r.{}.{}", 51 + s, q.local_index),
        )
    })) {
        let sha = store::hash_file(&src)?;
        for target in [staging.join(&dst), local.join(local_name)] {
            ensure!(
                !fs::symlink_metadata(&target).is_ok_and(|m| m.file_type().is_symlink()),
                "input_conflict: EPC staging target is a link"
            );
            ensure!(
                copy_owned(&src, &target)? == sha,
                "input_conflict: EPC source changed between copies"
            );
        }
        files.insert(dst, sha);
    }
    Ok((spectrum, files, local))
}

pub fn collect(cfg: &Config, points: &[QPoint], responses: &[PhResponse]) -> Result<()> {
    let sources = points
        .iter()
        .map(|q| {
            let response = responses
                .iter()
                .find(|r| r.q_id == q.global_index)
                .context("data_invalid: missing EPC response source")?;
            Ok(response
                .dyn_file
                .parent()
                .context("data_invalid: EPC response directory missing")?
                .join("elph_dir"))
        })
        .collect::<Result<Vec<_>>>()?;
    collect_sources(cfg, points, responses, &sources)
}

fn collect_sources(
    cfg: &Config,
    points: &[QPoint],
    responses: &[PhResponse],
    sources: &[PathBuf],
) -> Result<()> {
    recover_publication(cfg)?;
    ensure!(
        !points.is_empty() && points.len() == responses.len() && points.len() == sources.len(),
        "data_invalid: EPC q/source counts differ"
    );
    let root = Step::Phonon.directory(cfg);
    let dest = root.join("elph_dir");
    let staging = root.join("elph-collect.pending");
    fs::create_dir_all(&staging)?;
    let mut records = vec![];
    let mut ids = BTreeSet::new();
    for (q, source) in points.iter().zip(sources) {
        ensure!(
            ids.insert(q.global_index),
            "data_invalid: duplicate EPC global q"
        );
        let response = responses
            .iter()
            .find(|r| r.q_id == q.global_index)
            .context("data_invalid: missing EPC response")?;
        let (spectrum, files, local) = copy_point(source, &staging, q)?;
        if let Some(first) = records.first().map(|r: &Point| &r.spectrum) {
            ensure!(
                first.smearings == spectrum.smearings
                    && first.dos == spectrum.dos
                    && first.fermi_ev == spectrum.fermi_ev
                    && first.w2.len() == spectrum.w2.len(),
                "data_invalid: incompatible EPC electronic inputs across q points"
            );
        }
        let (elements, mode_weights, weight) =
            projection(&local, q.local_index, &spectrum, &response.dyn_file, cfg)?;
        fs::remove_dir_all(&local)?;
        records.push(Point {
            global_index: q.global_index,
            local_index: q.local_index,
            q: q.cartesian,
            weight,
            spectrum,
            elements,
            mode_weights,
            files,
        });
    }
    ensure!(
        !records.is_empty() && records.len() <= 200,
        "not_applicable: native lambda.x supports 1..200 q points"
    );
    let expected: usize = cfg.phonon.q_grid.iter().map(|n| *n as usize).product();
    ensure!(
        records.iter().map(|p| p.weight).sum::<usize>() == expected,
        "data_invalid: EPC q star weights do not cover the configured grid"
    );
    let collection = Collection {
        schema_version: 1,
        input_key: input_key(cfg)?,
        points: records,
    };
    store::write(&staging.join("collection.json"), &collection)?;
    // 在完整暂存树验证完毕之前不改变正式交付；失败时源点和旧正式目录均保留。
    validate_at(&staging)?;
    let previous = root.join("elph-collect.previous");
    ensure!(
        !previous.exists(),
        "input_conflict: interrupted EPC publication; retain {} and recover before retry",
        previous.display()
    );
    if dest.exists() {
        fs::rename(&dest, &previous)?;
    }
    if let Err(e) = fs::rename(&staging, &dest) {
        if previous.exists() {
            fs::rename(&previous, &dest)?;
        }
        return Err(e.into());
    }
    if previous.exists() {
        fs::remove_dir_all(previous)?;
    }
    Ok(())
}

pub fn validate_at(dir: &Path) -> Result<Collection> {
    let data: Collection = store::read(&dir.join("collection.json"))?;
    ensure!(
        data.schema_version == 1 && !data.points.is_empty(),
        "data_invalid: invalid EPC collection"
    );
    let mut seen = BTreeSet::new();
    for p in &data.points {
        ensure!(
            seen.insert(p.global_index) && p.weight > 0,
            "data_invalid: duplicate/invalid EPC q"
        );
        for (name, sha) in &p.files {
            ensure!(
                Path::new(name).components().count() == 1,
                "data_invalid: invalid EPC path"
            );
            let path = dir.join(name);
            let metadata = fs::symlink_metadata(&path)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(
                    metadata.nlink() == 1,
                    "data_invalid: EPC must be an independent copy"
                );
            }
            ensure!(
                metadata.is_file()
                    && !metadata.file_type().is_symlink()
                    && store::hash_file(&path)? == *sha,
                "data_invalid: EPC copy changed {}",
                path.display()
            );
        }
        let spectrum = parse(&dir.join(format!("elph.inp_lambda.{}", p.global_index)))?;
        ensure!(
            same_q(spectrum.q, p.q) && spectrum == p.spectrum,
            "data_invalid: EPC record mismatch"
        );
        ensure!(
            p.mode_weights.len() == p.spectrum.w2.len()
                && p.mode_weights.iter().all(|w| w.len() == p.elements.len()
                    && w.iter().all(|x| x.is_finite() && *x >= 0.)
                    && (w.iter().sum::<f64>() - 1.).abs() < 1e-8),
            "data_invalid: invalid element mode weights"
        );
    }
    Ok(data)
}

/// 从正式声子 save 恢复旧 PH；只缺失的 EPC 点调用 trans=false。
pub fn complete(cfg: &Config) -> Result<()> {
    recover_publication(cfg)?;
    if crate::foundation::phonon_import::bound(cfg) {
        return Ok(());
    }
    let root = Step::Phonon.directory(cfg);
    let dest = root.join("elph_dir");
    if dest.join("collection.json").is_file() {
        let old: Collection = store::read(&dest.join("collection.json"))?;
        ensure!(old.input_key==input_key(cfg)?,"input_conflict: EPC electronic/PH inputs changed; existing PH retained, use a separate workspace");
        if validate_at(&dest).is_ok() {
            return Ok(());
        }
    }
    let qe = QeSettings::from_config(cfg)?;
    let geometry = super::phonon::geometry(&qe, &cfg.work_dir)?;
    let save = root.join("save");
    let prefix = &cfg.qe.prefix;
    let points = super::qmap::parse_dyn0(
        &save.join(format!("{prefix}.dyn0.xml")),
        &geometry,
        cfg.phonon.q_grid,
        cfg.phonon.mode == crate::foundation::config::PhMode::Coords,
    )?;
    let old: Option<Collection> = if dest.join("collection.json").is_file() {
        Some(store::read(&dest.join("collection.json"))?)
    } else {
        None
    };
    let mut responses = vec![];
    for q in &points {
        let original = if cfg.phonon.mode == crate::foundation::config::PhMode::Nosplit {
            root.clone()
        } else {
            root.join(format!("q/q{:04}", q.global_index))
        };
        let raw = original.join("elph_dir");
        let dir = root.join(format!("epc-recovery/q{:04}", q.global_index));
        fs::create_dir_all(dir.join("elph_dir"))?;
        let dyn_file = dir.join(format!("{prefix}.dyn.xml"));
        fs::copy(
            save.join(format!("{prefix}.dyn_q{}.xml", q.global_index)),
            &dyn_file,
        )?;
        let good = old
            .as_ref()
            .and_then(|c| c.points.iter().find(|p| p.global_index == q.global_index))
            .filter(|p| {
                p.files
                    .iter()
                    .all(|(n, h)| store::hash_file(&dest.join(n)).is_ok_and(|x| x == *h))
            });
        let raw_spectrum = if raw
            .join(format!("elph.inp_lambda.{}", q.local_index))
            .is_file()
        {
            parse(&raw.join(format!("elph.inp_lambda.{}", q.local_index))).ok()
        } else {
            None
        };
        let reused = if let Some(point) = good {
            for name in point.files.keys() {
                let (base, _) = name.rsplit_once('.').context("data_invalid: EPC name")?;
                fs::copy(
                    dest.join(name),
                    dir.join("elph_dir")
                        .join(format!("{base}.{}", q.local_index)),
                )?;
            }
            true
        } else if let Some(spectrum) = raw_spectrum.filter(|s| same_q(s.q, q.cartesian)) {
            fs::copy(
                raw.join(format!("elph.inp_lambda.{}", q.local_index)),
                dir.join(format!("elph_dir/elph.inp_lambda.{}", q.local_index)),
            )?;
            for s in 0..spectrum.smearings.len() {
                fs::copy(
                    raw.join(format!("a2Fq2r.{}.{}", 51 + s, q.local_index)),
                    dir.join(format!("elph_dir/a2Fq2r.{}.{}", 51 + s, q.local_index)),
                )?;
            }
            true
        } else {
            false
        };
        if !reused {
            let a2f = prepare_electrons(&qe, &cfg.work_dir)?;
            crate::foundation::reuse_files::electronic(
                cfg,
                &crate::foundation::layout::path(&cfg.work_dir, "scf/snapshot"),
                &dir.join("out"),
                true,
            )?;
            fs::copy(a2f, dir.join(format!("out/{prefix}.a2Fsave")))?;
            let ph0 = dir.join("out/_ph0");
            fs::create_dir_all(&ph0)?;
            fs::copy(
                save.join(format!("{prefix}.dvscf_q{}", q.global_index)),
                ph0.join(format!("{prefix}.dvscf1")),
            )?;
            let phsave = ph0.join(format!("{prefix}.phsave"));
            fs::create_dir_all(&phsave)?;
            let pattern = super::collect_ph::normalized_patterns(
                &save.join(format!("{prefix}.phsave/patterns.{}.xml", q.global_index)),
                1,
            )?;
            fs::write(phsave.join("patterns.1.xml"), pattern)?;
            super::native_ph::patterns(
                &phsave.join("patterns.1.xml"),
                1,
                geometry.atoms.len() * 3,
            )?;
            // 单坐标原生调用，后续归集仍使用原任务的全局编号。
            let mut input = qe.phonon_q_input(
                "./out",
                &crate::foundation::config::PhMode::Coords,
                Some(q),
                q.global_index,
            )?;
            for (key, value) in [
                ("trans", ".false."),
                ("ldisp", ".false."),
                ("only_init", ".false."),
                ("recover", ".false."),
                ("fildyn", &format!("'{prefix}.dyn.xml'")),
                ("electron_phonon", "'interpolated'"),
            ] {
                let re = regex::Regex::new(&format!(r"(?im)^\s*{key}\s*=.*$"))?;
                if re.is_match(&input) {
                    input = re
                        .replace_all(&input, format!(" {key}={value}"))
                        .into_owned();
                } else {
                    input = input.replacen("&INPUTPH", &format!("&INPUTPH\n {key}={value}"), 1);
                }
            }
            input = regex::Regex::new(r"(?im)^\s*(?:start_q|last_q|nq[123])\s*=.*\n")?
                .replace_all(&input, "")
                .into_owned();
            fs::write(dir.join("epc.in"), input)?;
            super::execution::run(
                &cfg.programs.ph,
                &dir.join("epc.in"),
                &dir,
                &cfg.programs.launcher,
                crate::foundation::stage::Backend::Local,
                "epc",
                false,
            )?;
            // 单 q 原生输出始终是 .1；转换回 collect 预期的局部编号。
            if q.local_index != 1 {
                let elph = dir.join("elph_dir");
                let s = parse(&elph.join("elph.inp_lambda.1"))?;
                fs::rename(
                    elph.join("elph.inp_lambda.1"),
                    elph.join(format!("elph.inp_lambda.{}", q.local_index)),
                )?;
                for s in 0..s.smearings.len() {
                    fs::rename(
                        elph.join(format!("a2Fq2r.{}.1", 51 + s)),
                        elph.join(format!("a2Fq2r.{}.{}", 51 + s, q.local_index)),
                    )?;
                }
            }
        }
        responses.push(PhResponse {
            q_id: q.global_index,
            dyn_file,
            patterns: save.join(format!("{prefix}.phsave/patterns.{}.xml", q.global_index)),
            dvscf: Some(save.join(format!("{prefix}.dvscf_q{}", q.global_index))),
            control_metadata: save.join(format!("{prefix}.phsave/control_ph.xml")),
            format: super::native_ph::FORMAT.into(),
            perturbations: geometry.atoms.len() * 3,
        });
    }
    collect(cfg, &points, &responses)
}

/// 两次目录原子改名之间被中断时先恢复上一次正式交付。
fn recover_publication(cfg: &Config) -> Result<()> {
    let root = Step::Phonon.directory(cfg);
    let dest = root.join("elph_dir");
    let previous = root.join("elph-collect.previous");
    if previous.exists() {
        if dest.exists() {
            validate_at(&dest)?;
            fs::remove_dir_all(previous)?;
        } else {
            validate_at(&previous)?;
            fs::rename(previous, dest)?;
        }
    }
    Ok(())
}

/// EPC 身份不包含 μ*；PH 的身份由原有阶段独立维护。
pub fn input_key(cfg: &Config) -> Result<String> {
    let stage: serde_json::Value = cfg.native_value(&[&cfg.phonon_stage()])?;
    let controls = [stage.pointer("/ph/INPUTPH"), stage.pointer("/q/ph/INPUTPH")]
        .into_iter()
        .flatten()
        .map(|p| {
            let mut controls = ["electron_phonon", "el_ph_sigma", "el_ph_nsigma"]
                .into_iter()
                .map(|k| (k, p.get(k).cloned()))
                .collect::<BTreeMap<_, _>>();
            if let Some(mass) = p.get("amass") {
                controls.insert("amass", Some(mass.clone()));
            }
            controls
        })
        .collect::<Vec<_>>();
    Ok(store::hash_bytes(&serde_json::to_vec(&(
        crate::foundation::stages::scientific_key(cfg, Step::Scf)?,
        cfg.qe.nscf.k_grid,
        &cfg.phonon,
        cfg.atomic_masses.clone(),
        store::hash_file(&cfg.programs.ph.path)?,
        controls,
    ))?))
}

#[cfg(test)]
mod collection_tests {
    use super::*;
    const AL: &str = include_str!("../../tests/fixtures/qe_epc_0082/al-elph.inp_lambda.2");
    fn point(id: usize, q: [f64; 3]) -> QPoint {
        QPoint {
            global_index: id,
            local_index: 1,
            directory: format!("q{id:04}"),
            crystal: q,
            cartesian: q,
            alat: 1.,
            reciprocal_basis: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            source_dyn0: PathBuf::new(),
        }
    }
    #[test]
    fn coords_copies_two_local_ones_and_survives_source_deletion() {
        let root = std::env::temp_dir().join(format!("epc-map-{}", store::token()));
        let dst = root.join("pending");
        fs::create_dir_all(&dst).unwrap();
        for (id, q) in [(1, [-0.25, 0.25, -0.25]), (2, [0.25, -0.25, 0.25])] {
            let src = root.join(format!("q{id}"));
            fs::create_dir_all(&src).unwrap();
            let mut lines = AL.lines().map(str::to_owned).collect::<Vec<_>>();
            lines[0] = format!("{} {} {} 10 3", q[0], q[1], q[2]);
            fs::write(src.join("elph.inp_lambda.1"), lines.join("\n")).unwrap();
            for s in 51..=60 {
                fs::write(
                    src.join(format!("a2Fq2r.{s}.1")),
                    format!("q{id} smearing {s}"),
                )
                .unwrap();
            }
            let (_, files, local) = copy_point(&src, &dst, &point(id, q)).unwrap();
            fs::remove_dir_all(local).unwrap();
            fs::remove_dir_all(src).unwrap();
            for (name, sha) in files {
                assert_eq!(store::hash_file(&dst.join(name)).unwrap(), sha);
            }
            assert_eq!(
                parse(&dst.join(format!("elph.inp_lambda.{id}"))).unwrap().q,
                q
            );
            assert_eq!(
                fs::read_to_string(dst.join(format!("a2Fq2r.51.{id}"))).unwrap(),
                format!("q{id} smearing 51")
            );
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn copy_failure_and_wrong_mapping_keep_sources_and_published_tree() {
        let root = std::env::temp_dir().join(format!("epc-failure-{}", store::token()));
        let src = root.join("q");
        let dst = root.join("pending");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dst).unwrap();
        fs::write(root.join("published"), "existing valid result").unwrap();
        fs::write(src.join("elph.inp_lambda.1"), AL).unwrap();
        let q = point(2, [-0.25, 0.25, -0.25]);
        assert!(copy_point(&src, &dst, &point(2, [0., 0., 0.])).is_err());
        assert!(copy_point(&src, &dst, &q).is_err()); // 原生档文件尚缺，不发布部分结果。
        assert_eq!(
            fs::read_to_string(root.join("published")).unwrap(),
            "existing valid result"
        );
        assert_eq!(
            fs::read_to_string(src.join("elph.inp_lambda.1")).unwrap(),
            AL
        );
        for s in 51..=60 {
            fs::write(src.join(format!("a2Fq2r.{s}.1")), "recovered input").unwrap();
        }
        assert!(copy_point(&src, &dst, &q).is_ok());
        fs::remove_dir_all(root).unwrap();
    }
}
