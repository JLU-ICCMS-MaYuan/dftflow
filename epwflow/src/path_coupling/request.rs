//! 可选阶段的配置边界；不向历史八阶段注入新参数或默认配对。
use super::STAGE;
use crate::foundation::{config::Config, native_config::Document};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BandPair {
    pub qe: [usize; 2],
    pub epw: [usize; 2],
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    #[serde(default)]
    pub k: [f64; 3],
    pub epw_points_per_edge: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qe_points_per_edge: Option<usize>,
    pub nesting_points_per_edge: usize,
    pub fermi_source: String,
    pub band_pairs: Vec<BandPair>,
    pub mode_pairs: Vec<[usize; 2]>,
}

pub(crate) fn take_public(d: &mut Document) -> Result<Option<Value>> {
    let Some(stage) = d.stages.remove(STAGE) else {
        ensure!(
            !d.workflow.contains_key(STAGE),
            "configuration: workflow.{STAGE} requires stages.{STAGE}"
        );
        return Ok(None);
    };
    let settings = stage
        .as_object()
        .context("configuration: stage 9 requires native call tables")?;
    ensure!(
        settings.keys().all(|k| ["epw_g", "qe_g", "nesting"].contains(&k.as_str()))
            && ["epw_g", "nesting"]
                .iter()
                .all(|k| settings.contains_key(*k)),
        "configuration: stages.{STAGE} requires epw_g and nesting; qe_g is optional; other calls are unsupported"
    );
    let workflow = d.workflow.remove(STAGE).context(
        "configuration: workflow.9.epw-path-coupling required; select physical objects explicitly",
    )?;
    let _: Request = serde_json::from_value(workflow.clone())?;
    let mut internal = json!({"workflow": workflow});
    internal["workflow"]["derived"] = json!({});
    for (name, program, section) in [
        ("epw_g", "epw", "INPUTEPW"),
        ("qe_g", "ph", "INPUTPH"),
        ("nesting", "epw", "INPUTEPW"),
    ] {
        let Some(settings) = settings.get(name) else {
            continue;
        };
        let mut call = settings
            .as_object()
            .context("configuration: stage 9 native call must be a flat table")?
            .clone();
        // 与现有配置保持同一网格数组写法；内部仍消费原生 nkf1/2/3。
        if let Some(grid) = call.remove("nkf") {
            let grid: [u32; 3] = serde_json::from_value(grid)?;
            for (i, n) in grid.into_iter().enumerate() {
                ensure!(
                    call.insert(format!("nkf{}", i + 1), json!(n)).is_none(),
                    "configuration: duplicate stage 9 nkf grid"
                );
            }
        }
        internal[name] = json!({program: {section: call}});
    }
    Ok(Some(internal))
}

pub(crate) fn restore_public(d: &mut Document, stage: Value) -> Result<()> {
    let mut public = json!({});
    for (name, program, section) in [
        ("epw_g", "epw", "INPUTEPW"),
        ("qe_g", "ph", "INPUTPH"),
        ("nesting", "epw", "INPUTEPW"),
    ] {
        if stage.get(name).is_none() {
            continue;
        }
        public[name] = stage[name][program][section].clone();
    }
    let mut workflow = stage["workflow"].clone();
    workflow
        .as_object_mut()
        .context("configuration: stage 9 workflow missing")?
        .remove("derived");
    d.stages.insert(STAGE.into(), public);
    d.workflow.insert(STAGE.into(), workflow);
    Ok(())
}

pub fn load(cfg: &Config) -> Result<Request> {
    let stage: Value = cfg
        .native_value(&[STAGE])
        .context("configuration: optional stage 9 is not configured")?;
    let qe_selected = stage.get("qe_g").is_some();
    let mut workflow = stage["workflow"].clone();
    workflow
        .as_object_mut()
        .context("configuration: stage 9 workflow missing")?
        .remove("derived");
    let r: Request =
        serde_json::from_value(workflow).context("configuration: invalid stage 9 workflow")?;
    ensure!(
        r.k.iter().all(|v| v.is_finite()) && cfg.kpath.is_some(),
        "configuration: stage 9 requires finite crystal k and kpath"
    );
    ensure!(
        [r.epw_points_per_edge, r.nesting_points_per_edge]
            .iter()
            .all(|n| *n > 0 && *n <= 100000),
        "configuration: stage 9 points_per_edge must be in 1..100000"
    );
    ensure!(
        (!qe_selected || r.qe_points_per_edge.is_some())
            && r.qe_points_per_edge.is_none_or(|n| n > 0 && n <= 100000),
        "configuration: stage 9 qe_points_per_edge must be in 1..100000 when qe_g is configured"
    );
    ensure!(
        ["f2", "coarse", "scf", "explicit"].contains(&r.fermi_source.as_str()),
        "configuration: stage 9 fermi_source must be f2, coarse, scf or explicit"
    );
    ensure!(
        !r.band_pairs.is_empty() && !r.mode_pairs.is_empty(),
        "configuration: stage 9 requires explicit band_pairs and mode_pairs"
    );
    let mut qe = BTreeSet::new();
    let mut epw = BTreeSet::new();
    for pair in &r.band_pairs {
        ensure!(
            pair.qe.iter().all(|n| *n > 0)
                && pair
                    .epw
                    .iter()
                    .all(|n| *n > 0 && *n <= cfg.wannier.num_wann as usize)
                && qe.insert(pair.qe)
                && epw.insert(pair.epw),
            "configuration: stage 9 band_pairs contain invalid or ambiguous objects"
        );
    }
    let mut qm = BTreeSet::new();
    let mut em = BTreeSet::new();
    for pair in &r.mode_pairs {
        ensure!(
            pair.iter().all(|n| *n > 0) && qm.insert(pair[0]) && em.insert(pair[1]),
            "configuration: stage 9 mode_pairs contain invalid or ambiguous objects"
        );
    }
    for (name, program, section) in [
        ("epw_g", "epw", "INPUTEPW"),
        ("qe_g", "ph", "INPUTPH"),
        ("nesting", "epw", "INPUTEPW"),
    ] {
        if name == "qe_g" && !qe_selected {
            continue;
        }
        let call = &stage[name][program];
        crate::foundation::native_config::validate_node(
            call,
            &format!("stages.{STAGE}.{name}.{program}"),
        )?;
        let fields = call[section]
            .as_object()
            .context("configuration: stage 9 native table missing")?;
        let required: &[&str] = if name == "qe_g" {
            &["tr2_ph"]
        } else if name == "nesting" {
            &["fsthick", "degaussw", "nkf1", "nkf2", "nkf3"]
        } else {
            &["fsthick"]
        };
        for key in required {
            ensure!(
                fields
                    .get(*key)
                    .and_then(Value::as_f64)
                    .is_some_and(|v| v.is_finite() && v > 0.),
                "configuration: stages.{STAGE}.{name}.{key} must be positive"
            );
        }
        // 限定本次诊断可变参数；其他模型参数仍由唯一粗模型所有。
        for key in fields.keys() {
            let allowed = if name == "qe_g" {
                [
                    "prefix",
                    "tr2_ph",
                    "alpha_mix",
                    "nmix_ph",
                    "niter_ph",
                    "epsil",
                    "verbosity",
                ]
                .contains(&key.as_str())
            } else {
                [
                    "use_ws",
                    "prefix",
                    "nbndsub",
                    "fsthick",
                    "degaussw",
                    "ngaussw",
                    "eps_acoustic",
                    "etf_mem",
                    "iverbosity",
                    "fermi_energy",
                ]
                .contains(&key.as_str())
                    || (name == "nesting" && ["nkf1", "nkf2", "nkf3"].contains(&key.as_str()))
            };
            ensure!(allowed, "configuration: stages.{STAGE}.{name}.{key} is not a stage 9 task parameter; model and execution controls are owned by their source or the stage contract");
        }
        if let Some(prefix) = fields.get("prefix") {
            ensure!(
                prefix.as_str() == Some(&cfg.qe.prefix),
                "input_conflict: stage 9 prefix differs from the model"
            );
        }
        if name != "qe_g" {
            if let Some(nbnd) = fields.get("nbndsub") {
                ensure!(
                    nbnd.as_u64() == Some(cfg.wannier.num_wann as u64),
                    "input_conflict: stage 9 nbndsub differs from the model"
                );
            }
            if r.fermi_source == "explicit" {
                ensure!(fields.get("fermi_energy").and_then(Value::as_f64).is_some_and(f64::is_finite), "configuration: explicit stage 9 fermi_source requires fermi_energy in both EPW calls");
            } else {
                ensure!(
                    !fields.contains_key("fermi_energy"),
                    "configuration: stage 9 fermi_energy conflicts with fermi_source"
                );
            }
        }
    }
    let n: [u64; 3] = std::array::from_fn(|i| {
        stage["nesting"]["epw"]["INPUTEPW"][format!("nkf{}", i + 1)]
            .as_u64()
            .unwrap_or(0)
    });
    ensure!(
        n.iter().all(|v| *v > 0 && *v <= i32::MAX as u64)
            && n.iter()
                .try_fold(1u64, |a, b| a.checked_mul(*b))
                .is_some_and(|n| n > 1),
        "configuration: stage 9 nesting requires an independent dense integer nkf grid"
    );
    Ok(r)
}

/// 调用段是唯一开关；不从历史结果或 QE 采样字段推断是否启用。
pub fn qe_enabled(cfg: &Config) -> bool {
    cfg.native_value::<Value>(&[STAGE])
        .is_ok_and(|stage| stage.get("qe_g").is_some())
}

pub fn branches(cfg: &Config) -> impl Iterator<Item = &'static str> {
    let qe = qe_enabled(cfg);
    super::BRANCHES
        .into_iter()
        .filter(move |role| *role != "qe-g" || qe)
}
