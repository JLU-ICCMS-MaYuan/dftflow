//! 第 7 步只读本组完整原生频率；不调用 EPW、QE 或 matdyn。
use super::{comparison, differences::MEV_CM1, native, native_matrices};
use crate::foundation::{config::Config, readable_state as log, stages::Step, store};
use anyhow::{ensure, Context, Result};
use plotters::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
struct Figure {
    kind: String,
    qmesh: [u32; 3],
    sigma_cm1: f64,
    qe: Vec<(f64, f64)>,
    epw: Vec<(f64, f64)>,
}

pub fn density(frequencies_mev: &[Vec<f64>], sigma: f64) -> Result<Vec<(f64, f64)>> {
    ensure!(
        !frequencies_mev.is_empty(),
        "data_invalid: empty fine phonon frequency mesh"
    );
    let states = frequencies_mev
        .iter()
        .map(|row| row.iter().map(|w| w * MEV_CM1).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    ensure!(
        sigma.is_finite() && sigma > 0. && states.iter().all(|v| !v.is_empty()),
        "configuration: invalid phonon DOS width or modes"
    );
    let min = states
        .iter()
        .flatten()
        .copied()
        .fold(f64::INFINITY, f64::min)
        - 8. * sigma;
    let max = states
        .iter()
        .flatten()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
        + 8. * sigma;
    // 保证小展宽也有足够的采样，不改变原生频率或按曲线积分缩放。
    let count = (((max - min) / sigma * 12.).ceil() as usize)
        .max(500)
        .min(100_000);
    let axis = (0..=count)
        .map(|i| min + (max - min) * i as f64 / count as f64)
        .collect::<Vec<_>>();
    let dos = comparison::gaussian_dos(
        &axis,
        &states,
        &vec![1. / states.len() as f64; states.len()],
        sigma,
    )?;
    Ok(axis.into_iter().zip(dos).collect())
}

fn saved_input(dir: &Path) -> Result<(String, [u32; 3])> {
    let text = fs::read_to_string(dir.join("epw_fine.in"))?;
    let value = |name: &str| -> Result<String> {
        let re = regex::Regex::new(&format!(r"(?im)^\s*{}\s*=\s*([^!\n]+)", name))?;
        let rows = re
            .captures_iter(&text)
            .map(|c| c[1].trim().trim_end_matches(',').trim().to_owned())
            .collect::<Vec<_>>();
        ensure!(
            rows.len() == 1,
            "data_invalid: saved fine input requires one {name}"
        );
        Ok(rows[0].clone())
    };
    let prefix = value("prefix")?.trim_matches('\'').to_owned();
    ensure!(
        !prefix.is_empty()
            && Path::new(&prefix).file_name().and_then(|p| p.to_str()) == Some(prefix.as_str()),
        "data_invalid: invalid fine prefix"
    );
    let grid = [
        value("nqf1")?.parse()?,
        value("nqf2")?.parse()?,
        value("nqf3")?.parse()?,
    ];
    ensure!(
        grid.iter().all(|n| *n > 0),
        "data_invalid: invalid saved fine q mesh"
    );
    Ok((prefix, grid))
}

fn qe_path(cfg: &Config, prefix: &str) -> PathBuf {
    Step::Phonon
        .directory(cfg)
        .join(format!("{prefix}.phdos.dat"))
}

fn read_qe(path: &Path) -> Result<Vec<(f64, f64)>> {
    let mut rows = vec![];
    for line in fs::read_to_string(path)?.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(['#', '!']) {
            continue;
        }
        let v = line
            .split_whitespace()
            .map(|s| s.replace(['D', 'd'], "e").parse::<f64>())
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ensure!(
            v.len() >= 2 && v[..2].iter().all(|x| x.is_finite()) && v[1] >= 0.,
            "data_invalid: invalid QE phonon DOS row"
        );
        rows.push((v[0], v[1]));
    }
    ensure!(
        rows.len() > 1 && rows.windows(2).all(|r| r[0].0 < r[1].0),
        "data_invalid: QE phonon DOS axis must increase"
    );
    Ok(rows)
}

fn draw(data: &Figure, svg: &mut String) -> Result<()> {
    let min = data
        .qe
        .iter()
        .chain(&data.epw)
        .map(|p| p.0)
        .fold(f64::INFINITY, f64::min);
    let max = data
        .qe
        .iter()
        .chain(&data.epw)
        .map(|p| p.0)
        .fold(f64::NEG_INFINITY, f64::max);
    let ymax = data
        .qe
        .iter()
        .chain(&data.epw)
        .map(|p| p.1)
        .fold(0., f64::max)
        * 1.08;
    ensure!(
        min < max && ymax > 0.,
        "data_invalid: empty phonon DOS plot"
    );
    let area = SVGBackend::with_string(svg, (1200, 800)).into_drawing_area();
    area.fill(&WHITE)?;
    let mut chart = ChartBuilder::on(&area)
        .caption("QE / EPW phonon DOS", ("sans-serif", 28))
        .margin(25)
        .margin_bottom(50)
        .x_label_area_size(55)
        .y_label_area_size(75)
        .build_cartesian_2d(min..max, 0.0..ymax)?;
    chart
        .configure_mesh()
        .x_desc("Frequency (cm^-1)")
        .y_desc("DOS (states/cm^-1/cell)")
        .max_light_lines(0)
        .draw()?;
    chart
        .draw_series(LineSeries::new(data.qe.clone(), BLACK.stroke_width(2)))?
        .label("QE")
        .legend(|(x, y)| PathElement::new([(x, y), (x + 30, y)], BLACK.stroke_width(2)));
    chart
        .draw_series(DashedLineSeries::new(
            data.epw.clone(),
            8,
            5,
            RGBColor(0, 102, 204).stroke_width(2),
        ))?
        .label("EPW")
        .legend(|(x, y)| {
            PathElement::new([(x, y), (x + 30, y)], RGBColor(0, 102, 204).stroke_width(2))
        });
    chart
        .configure_series_labels()
        .background_style(WHITE.mix(0.9))
        .border_style(BLACK)
        .draw()?;
    area.draw(&Text::new(format!("EPW q mesh {:?}; Gaussian sigma={} cm^-1; signed frequencies retained; independent QE sampling",data.qmesh,data.sigma_cm1),(95,775),("sans-serif",15).into_font()))?;
    area.present()?;
    Ok(())
}

pub fn plot_group(cfg: &Config, dir: &Path) -> Result<Vec<PathBuf>> {
    let (prefix, grid) = saved_input(dir)?;
    native::checked_log(
        &fs::read_to_string(crate::foundation::scientific_logs::output(dir, "epw_fine"))?,
        0,
    )?;
    let crystal = fs::read_to_string(dir.join("crystal.fmt"))?;
    let nat = crystal
        .split_whitespace()
        .next()
        .context("data_invalid: empty fine crystal")?
        .parse::<usize>()?;
    ensure!(nat > 0, "data_invalid: fine crystal has no atoms");
    let mesh = native_matrices::frequency_mesh(
        &fs::read(dir.join("out").join(format!("{prefix}.ephmat/freq")))?,
        grid,
        nat.checked_mul(3)
            .context("data_invalid: fine crystal mode count overflow")?,
    )?;
    let sigma = cfg.comparison.clone().unwrap_or_default().phonon_sigma_cm1;
    let data = Figure {
        kind: "PhononDos".into(),
        qmesh: grid,
        sigma_cm1: sigma,
        qe: read_qe(&qe_path(cfg, &prefix))?,
        epw: density(&mesh.frequencies_mev, sigma)?,
    };
    let stage = Step::Fine.directory(cfg);
    let output = crate::foundation::stage_results::root(cfg)
        .join("7.epw-fine")
        .join(dir.strip_prefix(&stage)?);
    fs::create_dir_all(&output)?;
    let mut text=format!("# frequency[cm^-1] DOS[states/(cm^-1)/cell]\n# qmesh={grid:?}; Gaussian exp(-(dw/sigma)^2)/(sigma*sqrt(pi)); sigma={sigma} cm^-1; signed frequencies retained\n");
    for (w, d) in &data.epw {
        text.push_str(&format!("{w:.16e} {d:.16e}\n"));
    }
    store::atomic_bytes(&output.join("epw_phdos.dat"), text.as_bytes())?;
    store::write(&output.join("phonon-dos.plot.json"), &data)?;
    let formats = cfg.plot.formats()?;
    let files = qf_plot::save_plot(
        output
            .join("phonon-dos")
            .to_str()
            .context("plot_failed: non UTF8 output")?,
        &formats,
        |svg| draw(&data, svg),
    )?;
    let mut unique = vec![];
    for format in formats {
        if !unique.contains(&format) {
            unique.push(format);
        }
    }
    ensure!(
        files.len() == unique.len(),
        "plot_failed: some phonon DOS formats failed"
    );
    Ok(files.into_iter().map(PathBuf::from).collect())
}

fn section(dir: &Path) -> String {
    format!(
        "Automatic phonon DOS · {}",
        dir.file_name().unwrap().to_string_lossy()
    )
}

/// 已保存图包仅消费自包含曲线；不访问计算目录。
pub fn redraw_saved(path: &Path, formats: &[qf_config::PlotFormat]) -> Result<()> {
    let data: Figure = store::read(path)?;
    ensure!(
        data.kind == "PhononDos"
            && data.qe.len() > 1
            && data.epw.len() > 1
            && data
                .qe
                .iter()
                .chain(&data.epw)
                .all(|(w, d)| w.is_finite() && d.is_finite() && *d >= 0.)
            && data.qe.windows(2).all(|r| r[0].0 < r[1].0)
            && data.epw.windows(2).all(|r| r[0].0 < r[1].0),
        "data_invalid: invalid saved phonon DOS figure"
    );
    let filename = path
        .file_name()
        .and_then(|p| p.to_str())
        .context("plot_failed: non UTF8 figure path")?;
    let stem = filename
        .strip_suffix(".plot.json")
        .context("plot_failed: invalid phonon DOS figure name")?;
    let base = path.with_file_name(stem);
    let files = qf_plot::save_plot(
        base.to_str().context("plot_failed: non UTF8 figure path")?,
        formats,
        |svg| draw(&data, svg),
    )?;
    let mut unique = vec![];
    for format in formats {
        if !unique.contains(format) {
            unique.push(*format);
        }
    }
    ensure!(
        files.len() == unique.len(),
        "plot_failed: some phonon DOS formats failed"
    );
    Ok(())
}

/// 仅自动处理本次科学请求；成功及失败均不在后续普通推进中隐式重试。
pub fn auto_plot(cfg: &Config) -> Result<()> {
    if crate::superconductivity::plot::skipped() {
        return Ok(());
    }
    let dir = super::fine::directory(cfg)?;
    let section = section(&dir);
    let batch = log::read(&cfg.work_dir, Step::Fine)?
        .get("Stage", "Batch")
        .unwrap_or("existing")
        .to_owned();
    let previous = log::read(&cfg.work_dir, Step::Fine)?;
    if previous.get(&section, "Batch") == Some(batch.as_str()) {
        if previous.get(&section, "Status") == Some("failed") {
            anyhow::bail!(
                "plot_failed: {}; automatic retry disabled; use --plot",
                previous
                    .get(&section, "Reason")
                    .unwrap_or("phonon DOS failed")
            );
        }
        if previous.get(&section, "Status") == Some("completed") {
            return Ok(());
        }
    }
    let result = plot_group(cfg, &dir).context("plot_failed: fine phonon DOS comparison");
    log::update(&cfg.work_dir, Step::Fine, |doc| {
        doc.set(&section, "Batch", batch);
        doc.set(
            &section,
            "Status",
            if result.is_ok() {
                "completed"
            } else {
                "failed"
            },
        );
        if let Err(error) = &result {
            doc.set(&section, "Reason", format!("{error:#}"));
            doc.set("Plot failure", "Reason", format!("{error:#}"));
        } else if let Some(fields) = doc.sections.get_mut(&section) {
            fields.remove("Reason");
        }
        Ok(())
    })?;
    result.map(|_| ())
}

pub fn plot_existing(cfg: &Config) -> Result<Vec<PathBuf>> {
    let stage = Step::Fine.directory(cfg);
    let mut dirs = vec![];
    let has_native = |dir: &Path| {
        dir.join("epw_fine.in").is_file()
            || crate::foundation::scientific_logs::output(dir, "epw_fine").is_file()
            || dir.join("out").is_dir()
    };
    if has_native(&stage) {
        dirs.push(stage.clone());
    }
    for entry in fs::read_dir(&stage)? {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && entry
                .file_name()
                .to_string_lossy()
                .split_once('.')
                .is_some_and(|(n, _)| n.parse::<u64>().is_ok())
            && has_native(&entry.path())
        {
            dirs.push(entry.path());
        }
    }
    dirs.sort();
    let mut files = vec![];
    let mut errors = vec![];
    for dir in dirs {
        match plot_group(cfg, &dir) {
            Ok(paths) => {
                files.extend(paths);
                log::update(&cfg.work_dir, Step::Fine, |doc| {
                    let batch = doc.get("Stage", "Batch").unwrap_or("existing").to_owned();
                    doc.set(&section(&dir), "Batch", batch);
                    doc.set(&section(&dir), "Status", "completed");
                    if let Some(fields) = doc.sections.get_mut(&section(&dir)) {
                        fields.remove("Reason");
                    }
                    Ok(())
                })?;
            }
            Err(error) => errors.push(format!("{}: {error:#}", dir.display())),
        }
    }
    ensure!(errors.is_empty(), "plot_failed: {}", errors.join("; "));
    Ok(files)
}
