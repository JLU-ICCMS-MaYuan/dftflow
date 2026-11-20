//! 轻量独立重绘；所有坐标来自实际原生采样，不插值、不重采样。
use super::{
    collect::{self, Bundle},
    request,
};
use crate::foundation::{config::Config, readable_state as log, stages::Step, store};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Curve {
    name: String,
    dashed: bool,
    color: String,
    points: Vec<[f64; 2]>,
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Figure {
    title: String,
    ylabel: String,
    curves: Vec<Curve>,
    labels: Vec<(f64, String)>,
    note: String,
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn labels(bundle: &Bundle) -> Vec<(f64, String)> {
    bundle
        .ticks
        .iter()
        .map(|t| {
            (
                t.distance,
                if ["G", "GAMMA", "Gamma"].contains(&t.label.as_str()) {
                    "Γ".into()
                } else {
                    t.label.clone()
                },
            )
        })
        .collect()
}
fn nesting(cfg: &Config) -> Result<Figure> {
    let bundle = collect::load_bundle(cfg, "epw-nesting")?;
    let data = bundle
        .nesting
        .as_ref()
        .context("data_invalid: nesting plot data missing")?;
    let mut curves = vec![];
    for segment in bundle
        .path
        .iter()
        .map(|p| p.segment_id)
        .collect::<std::collections::BTreeSet<_>>()
    {
        curves.push(Curve {
            name: "EPW nesting".into(),
            dashed: false,
            color: "#0066cc".into(),
            points: bundle
                .path
                .iter()
                .zip(&data.points)
                .filter(|(p, _)| p.segment_id == segment)
                .map(|(p, v)| [p.distance, v.value])
                .collect(),
        });
    }
    Ok(Figure {
        title: "EPW Fermi-surface nesting along q path".into(),
        ylabel: "Nesting (raw EPW value)".into(),
        curves,
        labels: labels(&bundle),
        note: format!(
            "Raw native label {}; no normalization. nkf={}x{}x{}; sigma={} eV; Ef={:.6} eV ({})",
            data.native_label,
            bundle.native_parameters["epw"]["INPUTEPW"]["nkf1"],
            bundle.native_parameters["epw"]["INPUTEPW"]["nkf2"],
            bundle.native_parameters["epw"]["INPUTEPW"]["nkf3"],
            bundle.native_parameters["epw"]["INPUTEPW"]["degaussw"],
            bundle.fermi_ev.unwrap_or_default(),
            bundle.request.fermi_source
        ),
    })
}
fn matrix(cfg: &Config) -> Result<Figure> {
    let qe = collect::load_bundle(cfg, "qe-g")?;
    let epw = collect::load_bundle(cfg, "epw-g")?;
    ensure!(
        qe.model_batch == epw.model_batch && qe.request.k == epw.request.k
            && qe.request.band_pairs == epw.request.band_pairs
            && qe.request.mode_pairs == epw.request.mode_pairs
            && qe.ticks.len() == epw.ticks.len()
            && qe.ticks.iter().zip(&epw.ticks).all(|(a,b)|a.label==b.label && (a.distance-b.distance).abs() <= 1e-10 * a.distance.abs().max(1.)),
        "input_conflict: stage 9 matrix plot bundles describe different model batches, physical objects or paths"
    );
    ensure!(
        qe.reciprocal
            .iter()
            .flatten()
            .zip(epw.reciprocal.iter().flatten())
            .all(|(a, b)| (a - b).abs() < 1e-7),
        "input_conflict: stage 9 matrix bundles use different reciprocal lattices"
    );
    compare_common_subspaces(&qe, &epw)?;
    let mut curves = vec![];
    let colors = [
        "#222222", "#0066cc", "#d55e00", "#009966", "#cc4477", "#997700",
    ];
    // QE 全部先绘，EPW 虚线全部最后覆盖。
    for (bundle, is_qe) in [(&qe, true), (&epw, false)] {
        let data = bundle
            .matrix
            .as_ref()
            .context("data_invalid: matrix plot data missing")?;
        for (b, pair) in bundle.request.band_pairs.iter().enumerate() {
            let bands = if is_qe { pair.qe } else { pair.epw };
            for (m, mode) in bundle.request.mode_pairs.iter().enumerate() {
                let mode = mode[usize::from(!is_qe)];
                let name = format!(
                    "{} ({},{}) mode {}",
                    if is_qe { "QE" } else { "EPW" },
                    bands[0],
                    bands[1],
                    mode
                );
                let mut points = vec![];
                let mut segment = None;
                for (p, table) in bundle.path.iter().zip(&data.points) {
                    let row = table
                        .rows
                        .iter()
                        .find(|r| r.ibnd == bands[0] && r.jbnd == bands[1] && r.mode == mode)
                        .context("data_invalid: selected matrix plot object missing")?;
                    ensure!(
                        row.g_sym_mev.is_finite(),
                        "data_invalid: nonfinite matrix plot value"
                    );
                    if segment.is_some_and(|s| s != p.segment_id) || row.frequency_status != "valid"
                    {
                        if !points.is_empty() {
                            curves.push(Curve {
                                name: name.clone(),
                                dashed: !is_qe,
                                color: if is_qe {
                                    "#222222"
                                } else {
                                    colors[(b * bundle.request.mode_pairs.len() + m + 1)
                                        % colors.len()]
                                }
                                .into(),
                                points: std::mem::take(&mut points),
                            });
                        }
                    }
                    segment = Some(p.segment_id);
                    if row.frequency_status == "valid" {
                        points.push([p.distance, row.g_sym_mev]);
                    }
                }
                if !points.is_empty() {
                    curves.push(Curve {
                        name,
                        dashed: !is_qe,
                        color: if is_qe {
                            "#222222"
                        } else {
                            colors[(b * bundle.request.mode_pairs.len() + m + 1) % colors.len()]
                        }
                        .into(),
                        points,
                    });
                }
            }
        }
    }
    ensure!(
        !curves.is_empty(),
        "data_invalid: all selected matrix frequencies invalid; numeric data retained"
    );
    Ok(Figure { title:"QE / EPW electron-phonon matrix elements".into(), ylabel:"|g_sym| (meV)".into(), curves, labels:labels(&qe), note:"Independent native q sampling; invalid and near-zero frequencies break curves; explicit band/mode correspondence".into() })
}

/// 双指针只比较双方实际共有的位置，不产生任何重采样点。
fn compare_common_subspaces(qe: &Bundle, epw: &Bundle) -> Result<()> {
    let qdata = qe
        .matrix
        .as_ref()
        .context("data_invalid: missing QE matrix")?;
    let edata = epw
        .matrix
        .as_ref()
        .context("data_invalid: missing EPW matrix")?;
    let (mut i, mut j) = (0, 0);
    while i < qe.path.len() && j < epw.path.len() {
        let (a, b) = (&qe.path[i], &epw.path[j]);
        let tolerance = 1e-10 * a.distance.abs().max(b.distance.abs()).max(1.);
        if a.segment_id < b.segment_id
            || (a.segment_id == b.segment_id && a.distance < b.distance - tolerance)
        {
            i += 1;
            continue;
        }
        if b.segment_id < a.segment_id || b.distance < a.distance - tolerance {
            j += 1;
            continue;
        }
        ensure!(
            super::parse::close(&a.crystal, &b.crystal, 1e-7),
            "input_conflict: equal path positions describe different physical q points"
        );
        for pair in &qe.request.band_pairs {
            for mode in &qe.request.mode_pairs {
                let qrow = qdata.points[i]
                    .rows
                    .iter()
                    .find(|r| r.ibnd == pair.qe[0] && r.jbnd == pair.qe[1] && r.mode == mode[0])
                    .context("data_invalid: selected QE object missing")?;
                let erow = edata.points[j]
                    .rows
                    .iter()
                    .find(|r| r.ibnd == pair.epw[0] && r.jbnd == pair.epw[1] && r.mode == mode[1])
                    .context("data_invalid: selected EPW object missing")?;
                if qrow.frequency_status != "valid" || erow.frequency_status != "valid" {
                    continue;
                }
                ensure!(collect::group_signature(&qdata.points[i], pair.qe, mode[0])? == collect::group_signature(&edata.points[j], pair.epw, mode[1])?,
                    "data_invalid: QE and EPW selected degenerate subspaces have different dimensions");
            }
        }
        i += 1;
        j += 1;
    }
    Ok(())
}

fn svg(figure: &Figure) -> Result<String> {
    let xmax = figure.labels.iter().map(|p| p.0).fold(0., f64::max);
    let ymax = figure
        .curves
        .iter()
        .flat_map(|c| &c.points)
        .map(|p| p[1])
        .fold(0., f64::max)
        .max(1e-15)
        * 1.08;
    ensure!(
        xmax.is_finite() && xmax > 0. && ymax.is_finite(),
        "data_invalid: invalid stage 9 figure bounds"
    );
    let x = |v: f64| 130. + v / xmax * 780.;
    let y = |v: f64| 510. - v / ymax * 410.;
    let mut s = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1200\" height=\"650\" viewBox=\"0 0 1200 650\"><rect width=\"1200\" height=\"650\" fill=\"white\"/><g font-family=\"DejaVu Sans\" fill=\"#222\" font-size=\"14\">");
    s.push_str(&format!("<text x=\"500\" y=\"40\" text-anchor=\"middle\" font-size=\"20\">{}</text><path d=\"M130 100 V510 H910\" fill=\"none\" stroke=\"black\"/><text transform=\"translate(25 305) rotate(-90)\" text-anchor=\"middle\">{}</text>",escape(&figure.title),escape(&figure.ylabel)));
    for n in 0..=5 {
        let value = ymax * n as f64 / 5.;
        s.push_str(&format!(
            "<text x=\"120\" y=\"{}\" text-anchor=\"end\">{:.4e}</text>",
            y(value) + 5.,
            value
        ));
    }
    for (distance, label) in &figure.labels {
        s.push_str(&format!("<path d=\"M{0:.5} 100 V510\" stroke=\"#ddd\"/><text x=\"{0:.5}\" y=\"537\" text-anchor=\"middle\">{1}</text>",x(*distance),escape(label)));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut legend = 0;
    for curve in &figure.curves {
        let points = curve
            .points
            .iter()
            .map(|p| format!("{:.5},{:.5}", x(p[0]), y(p[1])))
            .collect::<Vec<_>>()
            .join(" ");
        let dash = if curve.dashed {
            " stroke-dasharray=\"7 4\""
        } else {
            ""
        };
        s.push_str(&format!("<polyline fill=\"none\" stroke=\"{}\" stroke-width=\"1.8\"{dash} points=\"{points}\"/>",curve.color));
        if curve.points.len() == 1 {
            s.push_str(&format!(
                "<circle cx=\"{:.5}\" cy=\"{:.5}\" r=\"2.5\" fill=\"{}\"/>",
                x(curve.points[0][0]),
                y(curve.points[0][1]),
                curve.color
            ));
        }
        if seen.insert(&curve.name) {
            let ly = 110 + legend * 22;
            legend += 1;
            s.push_str(&format!("<path d=\"M930 {ly} h30\" stroke=\"{}\"{dash}/><text x=\"970\" y=\"{}\" font-size=\"11\">{}</text>",curve.color,ly+4,escape(&curve.name)));
        }
    }
    s.push_str(&format!("<text x=\"90\" y=\"580\" font-size=\"11\">{}</text><text x=\"90\" y=\"610\" font-size=\"11\">Path distances in 2π/alat; high-symmetry symbols at native segment endpoints</text></g></svg>",escape(&figure.note)));
    Ok(s)
}

fn figure(cfg: &Config, kind: &str) -> Result<Figure> {
    match kind {
        "matrix" => matrix(cfg),
        "nesting" => nesting(cfg),
        _ => anyhow::bail!("configuration: unknown path plot"),
    }
}

fn render(cfg: &Config, kind: &str, figure: &Figure) -> Result<()> {
    let output = collect::output(cfg);
    fs::create_dir_all(&output)?;
    let name = if kind == "matrix" {
        "matrix-elements"
    } else {
        "nesting"
    };
    store::write(&output.join(format!("{name}.plot.json")), figure)?;
    let svg = svg(figure)?;
    let mut failures = vec![];
    for format in cfg.plot.formats()? {
        // 逐格式保存并记录，部分失败不能丢弃成功格式或被旧图掩盖。
        let result = qf_plot::save_plot(
            output
                .join(name)
                .to_str()
                .context("configuration: plot path is not UTF-8")?,
            &[format],
            |text| {
                text.push_str(&svg);
                Ok(())
            },
        );
        log::update(&cfg.work_dir, Step::PathCoupling, |d| {
            d.set(
                &format!("Plot · {kind}"),
                &format!("{} status", format.extension()),
                if result.is_ok() {
                    "completed"
                } else {
                    "failed"
                },
            );
            Ok(())
        })?;
        if let Err(error) = result {
            failures.push(format!("{}: {error:#}", format.extension()));
        }
    }
    ensure!(
        failures.is_empty(),
        "plot_failed: stage 9 {kind}: {}; scientific data retained",
        failures.join("; ")
    );
    Ok(())
}
fn draw(cfg: &Config, kind: &str) -> Result<()> {
    draw_figure(cfg, kind, figure(cfg, kind))
}

fn draw_figure(cfg: &Config, kind: &str, figure: Result<Figure>) -> Result<()> {
    let result = figure.and_then(|figure| render(cfg, kind, &figure));
    log::update(&cfg.work_dir, Step::PathCoupling, |d| {
        d.set(
            &format!("Plot · {kind}"),
            "Status",
            if result.is_ok() {
                "completed"
            } else {
                "failed"
            },
        );
        if let Err(e) = &result {
            d.set(&format!("Plot · {kind}"), "Failure", format!("{e:#}"));
        } else if let Some(fields) = d.sections.get_mut(&format!("Plot · {kind}")) {
            fields.remove("Failure");
        }
        Ok(())
    })?;
    result
}
pub(crate) fn automatic(cfg: &Config, kind: &str) -> Result<()> {
    let doc = log::read(&cfg.work_dir, Step::PathCoupling)?;
    let current = figure(cfg, kind);
    let name = if kind == "matrix" {
        "matrix-elements"
    } else {
        "nesting"
    };
    let old = store::read::<Figure>(&collect::output(cfg).join(format!("{name}.plot.json"))).ok();
    let unchanged = current
        .as_ref()
        .ok()
        .is_some_and(|figure| Some(figure) == old.as_ref());
    let section = format!("Plot · {kind}");
    if unchanged && doc.get(&section, "Status") == Some("failed") {
        anyhow::bail!("plot_failed: stage 9 {kind}; automatic retry disabled; scientific data retained; use --stage path-coupling --plot");
    }
    let files_ready = cfg.plot.formats()?.iter().all(|format| {
        collect::output(cfg)
            .join(format!("{name}.{}", format.extension()))
            .is_file()
    });
    if unchanged && files_ready && doc.get(&section, "Status") == Some("completed") {
        return Ok(());
    }
    draw_figure(cfg, kind, current)
}
pub fn redraw(cfg: &Config) -> Result<()> {
    let mut errors = vec![];
    for kind in ["nesting", "matrix"] {
        if let Err(e) = draw(cfg, kind) {
            errors.push(format!("{kind}: {e:#}"));
        }
    }
    ensure!(
        errors.is_empty(),
        "plot_failed: stage 9 {}",
        errors.join("; ")
    );
    log::update(&cfg.work_dir, Step::PathCoupling, |d| {
        if d.get("Stage", "Scientific status") == Some("completed") {
            d.set("Stage", "Status", "completed");
            d.remove("Problem");
        }
        Ok(())
    })?;
    Ok(())
}

/// 重绘仅解析配置和结果，科学程序、结构和上游模型可以已经离线。
pub fn from_config(path: &Path) -> Result<()> {
    let mut cfg: Config = toml::from_str(&fs::read_to_string(path)?)?;
    cfg.plot.validate()?;
    request::load(&cfg)?;
    let base = crate::foundation::config_versions::base(path)?;
    cfg.work_dir = crate::foundation::paths::absolute(&base, &cfg.work_dir)?;
    cfg.outdir = crate::foundation::paths::absolute(&base, &cfg.outdir)?;
    ensure!(
        cfg.layout.as_deref() == Some("numbered"),
        "configuration: stage 9 requires numbered layout"
    );
    redraw(&cfg)
}
