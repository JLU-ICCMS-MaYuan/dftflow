//! 串行原生 lambda.x 参数组；元素分量只分配原生逐模 λ，不代算谱或 Tc。
use super::epc;
use crate::foundation::{
    config::{Config, Program},
    stages::Step,
    store,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub mu_star: Vec<f64>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            mu_star: vec![0.1, 0.13, 0.16],
        }
    }
}
impl Settings {
    pub fn decode(value: &serde_json::Value) -> Result<Self> {
        let settings: Self = serde_json::from_value(value.clone())?;
        ensure!(
            !settings.mu_star.is_empty()
                && settings
                    .mu_star
                    .iter()
                    .all(|x| x.is_finite() && *x >= 0. && *x < 1.),
            "configuration: stage-4 tc.mu_star requires a nonempty list in [0,1)"
        );
        let mut seen = std::collections::BTreeSet::new();
        ensure!(
            settings.mu_star.iter().all(|x| seen.insert(x.to_string())),
            "configuration: duplicate stage-4 mu_star"
        );
        Ok(settings)
    }
    pub fn from_config(cfg: &Config) -> Result<Self> {
        let stage: serde_json::Value = cfg.native_value(&[&cfg.phonon_stage()])?;
        match stage.get("tc") {
            Some(value) => Self::decode(value),
            None => Ok(Self::default()),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub smearing_ry: f64,
    pub lambda: f64,
    pub spectral_lambda: f64,
    pub omega_log_k: f64,
    pub elements: BTreeMap<String, f64>,
    pub fractions: BTreeMap<String, f64>,
    pub tc_k: BTreeMap<String, f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Data {
    pub schema_version: u32,
    #[serde(default)]
    pub zero_coupling_noise: Vec<serde_json::Value>,
    pub mu_star: Vec<f64>,
    pub spectrum_smearing_thz: f64,
    pub spectrum_max_thz: f64,
    pub rows: Vec<Row>,
}

pub fn program(cfg: &Config) -> Result<Program> {
    Ok(cfg.programs.get("lambda")?.clone())
}

fn collection(cfg: &Config) -> PathBuf {
    Step::Phonon.directory(cfg).join("elph_dir")
}
fn request_key(cfg: &Config, c: &epc::Collection) -> Result<String> {
    Ok(store::hash_bytes(&serde_json::to_vec(&(
        3,
        c,
        Settings::from_config(cfg)?,
        program(cfg)?.path,
        program(cfg)?.args,
        store::hash_file(&program(cfg)?.path)?,
    ))?))
}
pub fn pending(cfg: &Config) -> Result<bool> {
    if crate::foundation::phonon_import::bound(cfg) {
        return Ok(false);
    }
    let file = Step::Phonon.directory(cfg).join("tc/completed.json");
    if !file.is_file()
        || !crate::foundation::stage_results::root(cfg)
            .join(cfg.phonon_stage())
            .join("qe-epc.plot.json")
            .is_file()
    {
        return Ok(true);
    }
    let c = match epc::validate_at(&collection(cfg)) {
        Ok(c) => c,
        Err(_) => return Ok(true),
    };
    let old: serde_json::Value = store::read(&file)?;
    if old["key"] != request_key(cfg, &c)? {
        return Ok(true);
    }
    for mu in Settings::from_config(cfg)?.mu_star {
        let dir = Step::Phonon.directory(cfg).join(format!("tc/mu{mu}"));
        if [
            "lambda.in",
            "lambda.out",
            "lambda.dat",
            "alpha2F.dat",
            "completed.json",
        ]
        .iter()
        .any(|n| !dir.join(n).is_file())
        {
            return Ok(true);
        }
        let group: serde_json::Value = store::read(&dir.join("completed.json"))?;
        let Some(files) = group["files"].as_object() else {
            return Ok(true);
        };
        for (name, sha) in files {
            if sha != &serde_json::json!(store::hash_file(&dir.join(name))?) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn native_tables(dir: &Path, smearings: &[f64], direct: &[f64]) -> Result<Vec<(f64, f64, f64)>> {
    let rows = qf_io::read_numeric_rows(&fs::read_to_string(dir.join("lambda.dat"))?);
    ensure!(
        rows.len() == smearings.len()
            && rows
                .iter()
                .all(|r| r.len() == 5 && r.iter().all(|x| x.is_finite())),
        "data_invalid: invalid native lambda.dat"
    );
    let out = fs::read_to_string(dir.join("lambda.out"))?;
    ensure!(
        !regex::Regex::new(
            r"(?i)(?:\bNaN\b|\bInf(?:inity)?\b|Error in routine|Fortran runtime error)"
        )?
        .is_match(&out),
        "not_applicable: native lambda.x reported invalid spectrum/results; PH/save retained"
    );
    let table = out
        .split_once("T_c")
        .context("data_invalid: lambda.x Tc table missing")?
        .1;
    let tc = qf_io::read_numeric_rows(table);
    ensure!(
        tc.len() == smearings.len()
            && tc
                .iter()
                .all(|r| r.len() == 3 && r.iter().all(|x| x.is_finite())),
        "data_invalid: incomplete native Tc table"
    );
    // 原生格式超过 10 档时会换行，按每个能量点的完整记录归并，保留所有数值。
    let a2f = qf_io::read_numeric_rows(&fs::read_to_string(dir.join("alpha2F.dat"))?)
        .into_iter()
        // 展宽标题本身也会换行；原生能量网格从第一条 E=0 记录开始。
        .skip_while(|row| row.first() != Some(&0.))
        .flatten()
        .collect::<Vec<_>>();
    let width = smearings.len() + 1;
    ensure!(
        a2f.len() == 2000 * width
            && a2f.iter().all(|x| x.is_finite())
            && a2f
                .chunks_exact(width)
                .zip(a2f.chunks_exact(width).skip(1))
                .all(|(a, b)| a[0] < b[0]),
        "data_invalid: invalid native alpha2F.dat"
    );
    let mut result = vec![];
    for (i, (r, t)) in rows.iter().zip(tc).enumerate() {
        ensure!(
            (r[0] - smearings[i]).abs() < 1e-9
                && (r[1] - direct[i]).abs() <= 5.1e-7
                && (t[0] - r[1]).abs() <= 5.1e-6
                && (t[1] - r[3]).abs() < 0.0011
                && r[1] > 0.
                && r[2] > 0.
                && r[3] > 0.
                && t[2] >= 0.,
            "data_invalid: native lambda direct sum/Tc table mismatch at smearing {}",
            smearings[i]
        );
        result.push((r[2], r[3], t[2]));
    }
    Ok(result)
}

pub fn run(cfg: &Config) -> Result<()> {
    if !pending(cfg)? {
        return Ok(());
    }
    let c = epc::validate_at(&collection(cfg))?;
    let settings = Settings::from_config(cfg)?;
    let p = program(cfg)?;
    let first = &c.points[0];
    let smearings = &first.spectrum.smearings;
    // 只有 QE elphsum 已按自身 20 cm^-1 门置零的模式可做无贡献数值适配。
    // 原始归集文件不改写、不删模式；派生输入与原始频率及原因一并保留。
    let mut noise = vec![];
    let mut native_inputs = vec![];
    for point in &c.points {
        let mut w2 = point.spectrum.w2.clone();
        let mut changed = false;
        for (m, w) in w2.iter_mut().enumerate() {
            if *w >= 0. {
                continue;
            }
            let cm1 = -w.abs().sqrt() * 109737.315685;
            ensure!(cm1.abs()<20. && point.spectrum.lambda.iter().all(|r|r[m]==0.),"not_applicable: native lambda.x cannot interpret imaginary mode q={} mode={} frequency={} cm^-1; PH/save and stage-6 inputs retained",point.global_index,m+1,cm1);
            noise.push(serde_json::json!({"global_q":point.global_index,"mode":m+1,"raw_w2":*w,"frequency_cm1":cm1,"reason":"QE elphsum 20 cm^-1 cutoff; all native mode lambdas are zero"}));
            *w = 0.;
            changed = true;
        }
        let raw = collection(cfg).join(format!("elph.inp_lambda.{}", point.global_index));
        if changed {
            let text = fs::read_to_string(&raw)?;
            let lines = text.lines().collect::<Vec<_>>();
            let mut end = 1;
            let mut count = 0;
            while count < w2.len() {
                count += super::xml::numbers(lines[end])?.len();
                end += 1;
            }
            let mut input = format!("{}\n", lines[0]);
            for values in w2.chunks(6) {
                input.push_str(
                    &values
                        .iter()
                        .map(|x| format!("{x:.9E}"))
                        .collect::<Vec<_>>()
                        .join(" "),
                );
                input.push('\n');
            }
            input.push_str(&lines[end..].join("\n"));
            input.push('\n');
            let name = format!("lambda-input.{}", point.global_index);
            store::atomic_bytes(&collection(cfg).join(&name), input.as_bytes())?;
            native_inputs.push(name);
        } else {
            native_inputs.push(format!("elph.inp_lambda.{}", point.global_index));
        }
    }
    if !noise.is_empty() {
        println!("Stage 4 lambda.x: {} zero-coupling numerical-noise modes recorded; original EPC inputs retained",noise.len());
    }
    let maximum = c
        .points
        .iter()
        .flat_map(|p| p.spectrum.w2.iter())
        .copied()
        .fold(0., f64::max)
        .sqrt()
        * 3289.828;
    let emax = (maximum * 1.1 + 1.).ceil();
    let degaussq = 0.1;
    let sum = c.points.iter().map(|p| p.weight as f64).sum::<f64>();
    let mut direct = vec![0.; smearings.len()];
    let mut elements = vec![BTreeMap::<String, f64>::new(); smearings.len()];
    for point in &c.points {
        for s in 0..smearings.len() {
            for (nu, lambda) in point.spectrum.lambda[s].iter().enumerate() {
                direct[s] += lambda * point.weight as f64 / sum;
                for (e, w) in point.elements.iter().zip(&point.mode_weights[nu]) {
                    *elements[s].entry(e.clone()).or_default() +=
                        lambda * w * point.weight as f64 / sum;
                }
            }
        }
    }
    let mut data = Data {
        schema_version: 1,
        zero_coupling_noise: noise,
        mu_star: settings.mu_star.clone(),
        spectrum_smearing_thz: degaussq,
        spectrum_max_thz: emax,
        rows: smearings
            .iter()
            .enumerate()
            .map(|(s, sigma)| Row {
                smearing_ry: *sigma,
                lambda: direct[s],
                spectral_lambda: 0.,
                omega_log_k: 0.,
                elements: elements[s].clone(),
                fractions: BTreeMap::new(),
                tc_k: BTreeMap::new(),
            })
            .collect(),
    };
    for row in &mut data.rows {
        ensure!(
            row.lambda > 0. && (row.elements.values().sum::<f64>() - row.lambda).abs() < 1e-10,
            "data_invalid: element lambda sum mismatch"
        );
        row.fractions = row
            .elements
            .iter()
            .map(|(e, x)| (e.clone(), x / row.lambda))
            .collect();
    }
    for mu in &settings.mu_star {
        ensure!(direct.iter().all(|l|l-mu*(1.+0.62*l)>0.),"not_applicable: native Tc denominator is nonpositive for mu*={mu}; all PH/EPC data retained");
        let dir = Step::Phonon.directory(cfg).join(format!("tc/mu{mu}"));
        fs::create_dir_all(&dir)?;
        crate::foundation::workspace_data::link(&collection(cfg), &dir.join("elph_dir"))?;
        let mut input = format!("{emax} {degaussq} 0\n{}\n", c.points.len());
        for point in &c.points {
            input.push_str(&format!(
                "{:.9} {:.9} {:.9} {}\n",
                point.q[0], point.q[1], point.q[2], point.weight
            ));
        }
        let epc_identity = store::hash_bytes(&serde_json::to_vec(&c)?);
        for name in &native_inputs {
            input.push_str(&format!("elph_dir/{name} ! EPC {epc_identity}\n"));
        }
        input.push_str(&format!("{mu}\n"));
        let key = store::hash_bytes(&serde_json::to_vec(&(
            3,
            &p.path,
            input.clone(),
            &c,
            &p.args,
            store::hash_file(&p.path)?,
        ))?);
        let receipt = dir.join("completed.json");
        let old = if receipt.is_file() {
            Some(store::read::<serde_json::Value>(&receipt)?)
        } else {
            None
        };
        let reused = old.as_ref().is_some_and(|v| v["key"] == key);
        if reused {
            let old = old.as_ref().unwrap();
            if let Some(files) = old["files"].as_object() {
                for (name, sha) in files {
                    ensure!(
                        sha == &serde_json::json!(store::hash_file(&dir.join(name))?),
                        "data_invalid: native Tc output changed: {}",
                        dir.join(name).display()
                    );
                }
            }
        }
        if !reused {
            if crate::foundation::native_jobs::enabled() {
                crate::foundation::native_jobs::forget_finished_task(cfg, &dir, "lambda")?;
            }
            fs::write(dir.join("lambda.in"), &input)?;
            if crate::foundation::native_jobs::enabled() {
                let mut argv = vec![p.path.to_string_lossy().into_owned()];
                argv.extend(p.args.clone());
                argv.extend([
                    "-inp".into(),
                    dir.join("lambda.in").to_string_lossy().into_owned(),
                ]);
                let report = crate::foundation::process::run_report_named(&argv, &dir, "lambda")?;
                ensure!(
                    report.exit_status == Some(0),
                    "execution_failed: native lambda.x failed; see {}",
                    report.stdout_path.display()
                );
            } else {
                let out = fs::File::create(dir.join("lambda.out"))?;
                let status = Command::new(&p.path)
                    .args(&p.args)
                    .current_dir(&dir)
                    .stdin(fs::File::open(dir.join("lambda.in"))?)
                    .stdout(Stdio::from(out.try_clone()?))
                    .stderr(Stdio::from(out))
                    .status()?;
                ensure!(
                    status.success(),
                    "execution_failed: native lambda.x failed in {}",
                    dir.display()
                );
            }
        }
        let native = native_tables(&dir, smearings, &direct)?;
        for (row, (integrated, omega, tc)) in data.rows.iter_mut().zip(native) {
            row.spectral_lambda = integrated;
            row.omega_log_k = omega;
            row.tc_k.insert(mu.to_string(), tc);
        }
        let files = ["lambda.in", "lambda.out", "lambda.dat", "alpha2F.dat"]
            .into_iter()
            .map(|name| Ok((name, store::hash_file(&dir.join(name))?)))
            .collect::<Result<BTreeMap<_, _>>>()?;
        store::write(
            &receipt,
            &serde_json::json!({"key":key,"mu_star":mu,"program":store::hash_file(&p.path)?,"files":files}),
        )?;
    }
    let root = crate::foundation::stage_results::root(cfg).join(cfg.phonon_stage());
    fs::create_dir_all(&root)?;
    store::write(&root.join("qe-epc.plot.json"), &data)?;
    store::write(
        &Step::Phonon.directory(cfg).join("tc/completed.json"),
        &serde_json::json!({"key":request_key(cfg,&c)?}),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tc_config_roundtrip_keeps_mu_out_of_phonon_identity() {
        let cfg: Config = toml::from_str(include_str!("../../tests/fixtures/input.toml")).unwrap();
        assert_eq!(
            Settings::from_config(&cfg).unwrap().mu_star,
            vec![0.1, 0.13, 0.16]
        );
        let mut value = serde_json::to_value(&cfg).unwrap();
        let stage = cfg.phonon_stage();
        value["stages"][&stage]["tc"] = serde_json::json!({"mu_star":[0.1,0.2]});
        let changed: Config = serde_json::from_value(value).unwrap();
        changed.validate().unwrap();
        let copy: Config = toml::from_str(&changed.to_stage_toml().unwrap()).unwrap();
        assert_eq!(
            Settings::from_config(&copy).unwrap().mu_star,
            vec![0.1, 0.2]
        );
        let a = crate::foundation::stages::parameters(&cfg, Step::Phonon).unwrap();
        let b = crate::foundation::stages::parameters(&copy, Step::Phonon).unwrap();
        assert_eq!(a, b);
        for bad in [
            serde_json::json!({"mu_star":[]}),
            serde_json::json!({"mu_star":[0.1,0.1]}),
            serde_json::json!({"mu_star":[-0.1]}),
            serde_json::json!({"mu_star":[0.1],"grid":[2,2,2]}),
        ] {
            assert!(Settings::decode(&bad).is_err());
        }
    }
    #[test]
    fn native_alpha_records_accept_fortran_line_wrapping_and_reject_truncation() {
        let root = std::env::temp_dir().join(format!("lambda-records-{}", store::token()));
        fs::create_dir_all(&root).unwrap();
        let smearings = (1..=11).map(|i| i as f64 * 0.02).collect::<Vec<_>>();
        fs::write(
            root.join("lambda.dat"),
            format!(
                "# native table fixture\n{}",
                smearings
                    .iter()
                    .map(|s| format!("{s:.3} 1.0 1.0 100.0 1.0\n"))
                    .collect::<String>()
            ),
        )
        .unwrap();
        fs::write(
            root.join("lambda.out"),
            format!("lambda omega_log T_c\n{}", "1.0 100.0 10.0\n".repeat(11)),
        )
        .unwrap();
        // 仅验证原生记录的 I/O 形状，不作为科学谱或 Tc 参考。
        let body = (0..2000)
            .map(|i| format!("{:.4}{}\n0.10000\n", i as f64 * 0.01, " 0.10000".repeat(10)))
            .collect::<String>();
        let text = format!(
            "# E(THz) 0.020 0.040 0.060 0.080 0.100 0.120 0.140 0.160 0.180 0.200\n0.220\n{body}"
        );
        fs::write(root.join("alpha2F.dat"), &text).unwrap();
        assert_eq!(
            native_tables(&root, &smearings, &[1.; 11]).unwrap(),
            vec![(1., 100., 10.); 11]
        );
        fs::write(
            root.join("alpha2F.dat"),
            text.lines()
                .take(text.lines().count() - 1)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
        assert!(native_tables(&root, &smearings, &[1.; 11]).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
