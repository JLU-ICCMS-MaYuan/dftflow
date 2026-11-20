//! 只读当前方法已解析的能隙证据；不重新核验前序科学计算。
use super::PlotTask;
use crate::superconductivity::gap::GapData;
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{collections::BTreeSet, fs, path::Path};

#[derive(Deserialize)]
struct Request {
    mode: String,
    temperature_centikelvin: i64,
    seed_mev: Option<f64>,
    mu_star: f64,
}
#[derive(Deserialize)]
struct Status {
    execution_complete: bool,
    converged: Option<bool>,
    data_status: String,
}
#[derive(Deserialize)]
struct Record {
    schema_version: u32,
    request: Request,
    status: String,
    exit_status: Option<i32>,
    gap_status: Option<Status>,
    gap: Option<GapData>,
}
pub(super) struct Point {
    pub gap: GapData,
    seed_mev: f64,
    mu_star: f64,
}
fn read(path: &Path) -> Result<Point> {
    let record: Record = serde_json::from_reader(fs::File::open(path)?)?;
    let request = record.request;
    ensure!(
        record.schema_version == 2 && request.mode == "aniso",
        "data_invalid: point record is not an anisotropic gap result"
    );
    let status = record
        .gap_status
        .context("data_invalid: gap status missing")?;
    ensure!(
        record.status == "valid"
            && record.exit_status == Some(0)
            && status.execution_complete
            && status.converged == Some(true)
            && status.data_status == "valid",
        "data_invalid: point gap is not valid and converged"
    );
    let temperature: f64 = path
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("point-"))
        .context("data_invalid: point filename missing")?
        .parse()?;
    ensure!(
        temperature.is_finite()
            && temperature > 0.
            && (temperature * 100. - request.temperature_centikelvin as f64).abs() < 1e-6,
        "data_invalid: point filename temperature conflicts with request"
    );
    let gap = record
        .gap
        .context("data_invalid: parsed gap and k/band mapping missing")?;
    ensure!(
        gap.temperature_centikelvin == request.temperature_centikelvin && !gap.states.is_empty(),
        "data_invalid: parsed gap temperature or k/band mapping conflicts with request"
    );
    gap.validate()?;
    let seed_mev = request
        .seed_mev
        .context("data_invalid: point initial gap missing")?;
    ensure!(
        seed_mev.is_finite()
            && seed_mev > 0.
            && request.mu_star.is_finite()
            && request.mu_star >= 0.,
        "data_invalid: invalid point solver parameters"
    );
    if let Some(mu) = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("aniso-mu"))
        .and_then(|s| s.split('-').next())
    {
        let mu: f64 = mu.parse()?;
        ensure!(
            (mu - request.mu_star).abs() < 1e-12,
            "data_invalid: point mu* conflicts with method directory"
        );
    }
    Ok(Point {
        gap,
        seed_mev,
        mu_star: request.mu_star,
    })
}
/// 只读当前方法的 point-T.json；不跨方法借数据，不以原生表行号伪造 k 索引。
pub(super) fn aniso_points(task: &PlotTask) -> Vec<Point> {
    if task
        .work_dir
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with("iso-"))
    {
        return Vec::new();
    }
    let mut points: Vec<Point> = Vec::new();
    let mut seen = BTreeSet::new();
    for path in &task.data.point_records {
        if let Some(point) = task.load(path, read) {
            if !seen.insert(point.gap.temperature_centikelvin) {
                task.warn(format!(
                    "{}: duplicate point temperature; skipped",
                    path.display()
                ));
                continue;
            }
            if points.first().is_some_and(|first| {
                first.seed_mev != point.seed_mev || first.mu_star != point.mu_star
            }) {
                task.warn(format!(
                    "{}: point solver parameters differ within method; skipped",
                    path.display()
                ));
                continue;
            }
            points.push(point);
        }
    }
    points.sort_by_key(|point| point.gap.temperature_centikelvin);
    if points.is_empty() && (!task.data.imag_aniso.is_empty() || !task.data.aniso_gap0.is_empty()) {
        task.warn("missing valid point-*.json gap weights and k/band mapping; anisotropic distribution and k-index plots skipped");
    }
    points
}
