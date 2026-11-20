//! 首正 Matsubara 频率处按实际 k 索引展示能隙；不是高对称路径。
use super::PlotTask;
use anyhow::Result;
use plotters::style::{Color, Palette, Palette99};
use qf_plot::superconductivity::{Curve, Mark, Panel};
use std::collections::BTreeMap;

pub fn plot_gap_aniso_k(task: &PlotTask) -> Result<Option<Vec<Panel>>> {
    let points = super::gap_states::aniso_points(task);
    if points.is_empty() {
        return Ok(None);
    }
    let mut panel = Panel::new(
        format!(
            "{}; lowest positive Matsubara gap",
            super::parameter_title(&task.work_dir)
        ),
        "Original k-point index (not a symmetry path)",
        "Δ_nk(iω₀) (meV)",
    );
    panel.size = (1200, 800);
    panel.mesh = true;
    panel.legend_right = true;
    let mut color = 0;
    for point in points {
        let mut bands: BTreeMap<usize, Vec<(f64, f64)>> = BTreeMap::new();
        for (state, delta) in point.gap.states.iter().zip(&point.gap.delta_mev) {
            bands
                .entry(state.band)
                .or_default()
                .push((state.kpoint as f64, *delta));
        }
        for (band, mut values) in bands {
            values.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut curve = Curve::new(
                values,
                Palette99::pick(color).to_rgba(),
                Mark::Scatter,
                format!(
                    "{} K, band {band}",
                    point.gap.temperature_centikelvin as f64 / 100.
                ),
            );
            curve.radius = 3;
            panel.curves.push(curve);
            color += 1;
        }
    }
    Ok(Some(vec![panel]))
}
