//! 原生各向异性能隙分布及各向同性首 Matsubara 温度曲线。
use super::{io, PlotTask};
use anyhow::Result;
use plotters::style::Color;
use qf_plot::superconductivity::{Curve, Mark, Panel, ScColors};
fn temperature_panels(task: &PlotTask, iso: bool) -> Result<Option<Vec<Panel>>> {
    if !iso {
        return aniso_distribution(task);
    }
    let mut panels = vec![];
    let mut any = false;
    {
        let dir = &task.work_dir;
        let data = &task.data;
        let mut panel = Panel::new(
            super::parameter_title(dir),
            "Temperature (K)",
            if iso { "Δ₀ (meV)" } else { "Δ_{nk} (meV)" },
        );
        panel.mesh = true;
        let mut series = vec![];
        if iso {
            for path in &data.imag_iso {
                if let Some(g) = task.load(path, io::parse_imag_iso) {
                    series.push((g.temperature_k, g.gaps_mev[0].clone()));
                }
            }
        }
        series.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, first)) = series.first() {
            let states = first.len();
            series.retain(|(t, g)| {
                if g.len() != states {
                    task.warn(format!("T={t}: state count changed; skipped temperature"));
                    false
                } else {
                    true
                }
            });
            for state in 0..states {
                let points = series.iter().map(|(t, g)| (*t, g[state])).collect();
                let mut curve = Curve::new(
                    points,
                    ScColors::DISTRIBUTION.mix(0.7),
                    if iso { Mark::Dashed } else { Mark::PointsLine },
                    "",
                );
                curve.radius = if iso { 4 } else { 3 };
                panel.curves.push(curve);
            }
            any = true;
        }
        panels.push(panel);
    }
    if !any {
        let has_candidates = if iso {
            !task.data.imag_iso.is_empty()
        } else {
            !task.data.imag_aniso.is_empty()
        };
        if has_candidates {
            task.warn(format!(
                "fig{}: available temperature files did not yield a valid series; skipped",
                if iso { 4 } else { 3 }
            ));
        }
        return Ok(None);
    }
    Ok(Some(panels))
}
/// 最低正 Matsubara 能隙的费米面加权横向分布，不连接温度或平滑。
pub fn plot_aniso_gap_vs_t(task: &PlotTask) -> Result<Option<Vec<Panel>>> {
    temperature_panels(task, false)
}
/// 各向同性首 Matsubara 能隙，以蓝色虚线和圆点绘制。
pub fn plot_iso_gap_vs_t(task: &PlotTask) -> Result<Option<Vec<Panel>>> {
    temperature_panels(task, true)
}

const GAP_BIN_MEV: f64 = 0.05;
fn aniso_distribution(task: &PlotTask) -> Result<Option<Vec<Panel>>> {
    use std::collections::BTreeMap;
    let mut rows = Vec::new();
    for point in super::gap_states::aniso_points(task) {
        let mut masses = BTreeMap::<u32, f64>::new();
        let states = &point.gap.states;
        for (state, delta) in states.iter().zip(&point.gap.delta_mev[..states.len()]) {
            if delta.abs() / GAP_BIN_MEV >= u32::MAX as f64 {
                task.warn("anisotropic gap exceeds distribution bin range; temperature skipped");
                masses.clear();
                break;
            }
            let bin = (delta.abs() / GAP_BIN_MEV).floor() as u32;
            *masses.entry(bin).or_default() += state.weight;
        }
        let total: f64 = masses.values().sum();
        if total <= 0. || !total.is_finite() {
            continue;
        }
        let bins: Vec<_> = masses
            .into_iter()
            .filter(|(_, weight)| *weight > 0.)
            .map(|(bin, weight)| ((bin as f64 + 0.5) * GAP_BIN_MEV, weight / total))
            .collect();
        rows.push((point.gap.temperature_centikelvin as f64 / 100., bins));
    }
    if rows.is_empty() {
        return Ok(None);
    }
    let width = rows
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].0)
        .fold(3., f64::min)
        * 0.75;
    let maximum = rows
        .iter()
        .flat_map(|(_, bins)| bins)
        .map(|(_, mass)| *mass)
        .fold(0., f64::max);
    let ymax = rows
        .iter()
        .flat_map(|(_, bins)| bins)
        .map(|(delta, _)| delta + GAP_BIN_MEV)
        .fold(0.5, f64::max)
        * 1.08;
    let mut panel = Panel::new(
        super::parameter_title(&task.work_dir),
        "Temperature (K)",
        "|Δ_nk(iω₀)| (meV)",
    );
    panel.mesh = true;
    panel.bounds = Some(((0., rows.last().unwrap().0 + width + 2.), (0., ymax)));
    panel.note = Some(
        "Width: normalized Fermi-surface weight; gap bin 0.05 meV; no temperature interpolation"
            .into(),
    );
    for (temperature, bins) in rows {
        let hi = bins.last().unwrap().0 + GAP_BIN_MEV / 2.;
        panel.curves.push(Curve::new(
            vec![(temperature, 0.), (temperature, hi)],
            ScColors::DISTRIBUTION.mix(0.35),
            Mark::Line,
            "",
        ));
        let points = bins
            .into_iter()
            .map(|(delta, mass)| (temperature + width * mass / maximum, delta))
            .collect();
        panel.curves.push(Curve::new(
            points,
            ScColors::DISTRIBUTION.mix(0.7),
            Mark::HorizontalBars {
                baseline: temperature,
                half_height: GAP_BIN_MEV / 2.,
            },
            "",
        ));
    }
    Ok(Some(vec![panel]))
}
