//! 第 4 步已保存原生后处理表的离线绘图。
use super::tc::Data;
use anyhow::{ensure, Result};
use plotters::{coord::Shift, prelude::*};
use std::{fs, path::Path};

fn lines<DB: DrawingBackend>(area: &DrawingArea<DB, Shift>, data: &Data, kind: usize) -> Result<()>
where
    DB::ErrorType: 'static,
{
    let sigma = data.rows.iter().map(|r| r.smearing_ry).collect::<Vec<_>>();
    let mut series = vec![];
    let (title, label) = match kind {
        0 => {
            series.push((
                "Direct sum".to_string(),
                data.rows.iter().map(|r| r.lambda).collect::<Vec<_>>(),
            ));
            ("Native QE coupling", "lambda")
        }
        1 => {
            series.push((
                "omega_log".to_string(),
                data.rows.iter().map(|r| r.omega_log_k).collect::<Vec<_>>(),
            ));
            ("Native logarithmic frequency", "omega_log (K)")
        }
        _ => {
            for mu in &data.mu_star {
                let key = mu.to_string();
                series.push((
                    format!("mu* = {mu}"),
                    data.rows.iter().map(|r| r.tc_k[&key]).collect::<Vec<_>>(),
                ));
            }
            ("Native lambda.x Tc estimates", "Tc (K)")
        }
    };
    let xmin = sigma[0];
    let xmax = *sigma.last().unwrap();
    let dx = (xmax - xmin).max(xmin * 0.1).max(0.001) * 0.08;
    let ymax = series
        .iter()
        .flat_map(|(_, y)| y)
        .copied()
        .fold(0., f64::max)
        .max(1e-5)
        * 1.15;
    let mut chart = ChartBuilder::on(area)
        .caption(title, ("sans-serif", 22))
        .margin(15)
        .x_label_area_size(40)
        .y_label_area_size(70)
        .build_cartesian_2d((xmin - dx)..(xmax + dx), 0f64..ymax)?;
    chart
        .configure_mesh()
        .light_line_style(TRANSPARENT)
        .x_desc("Electronic smearing (Ry)")
        .y_desc(label)
        .draw()?;
    for (i, (name, values)) in series.into_iter().enumerate() {
        let color = Palette99::pick(i);
        chart
            .draw_series(LineSeries::new(
                sigma.iter().copied().zip(values.iter().copied()),
                color.stroke_width(2),
            ))?
            .label(name)
            .legend(move |(x, y)| {
                PathElement::new(
                    vec![(x, y), (x + 22, y)],
                    Palette99::pick(i).stroke_width(2),
                )
            });
        chart.draw_series(
            sigma
                .iter()
                .copied()
                .zip(values)
                .map(|p| Circle::new(p, 3, Palette99::pick(i).filled())),
        )?;
    }
    chart
        .configure_series_labels()
        .background_style(WHITE.mix(0.9))
        .border_style(BLACK)
        .draw()?;
    Ok(())
}
fn stacked<DB: DrawingBackend>(
    area: &DrawingArea<DB, Shift>,
    data: &Data,
    percent: bool,
) -> Result<()>
where
    DB::ErrorType: 'static,
{
    let max = if percent {
        100.
    } else {
        data.rows.iter().map(|r| r.lambda).fold(0., f64::max) * 1.18
    };
    let mut chart = ChartBuilder::on(area)
        .caption(
            if percent {
                "Element vibration contributions (%)"
            } else {
                "Element vibration contributions to lambda"
            },
            ("sans-serif", 22),
        )
        .margin(15)
        .x_label_area_size(50)
        .y_label_area_size(70)
        .build_cartesian_2d(0f64..data.rows.len() as f64, 0f64..max)?;
    chart
        .configure_mesh()
        .light_line_style(TRANSPARENT)
        .disable_x_mesh()
        .x_labels(data.rows.len())
        .x_label_formatter(&|x| {
            let i = (*x).floor() as usize;
            if i < data.rows.len() {
                format!("{:.3}", data.rows[i].smearing_ry)
            } else {
                String::new()
            }
        })
        .x_desc("Electronic smearing (Ry); all computed values")
        .y_desc(if percent {
            "Contribution (%)"
        } else {
            "lambda"
        })
        .draw()?;
    let elements = data.rows[0].elements.keys().collect::<Vec<_>>();
    for (i, element) in elements.iter().enumerate() {
        let mut bars = vec![];
        for (s, row) in data.rows.iter().enumerate() {
            let value = if percent {
                &row.fractions
            } else {
                &row.elements
            };
            let scale = if percent { 100. } else { 1. };
            let low: f64 = elements[..i].iter().map(|e| value[*e] * scale).sum();
            let high = low + value[*element] * scale;
            bars.push(Rectangle::new(
                [(s as f64 + 0.15, low), (s as f64 + 0.85, high)],
                Palette99::pick(i).filled(),
            ));
        }
        chart
            .draw_series(bars)?
            .label((*element).clone())
            .legend(move |(x, y)| {
                Rectangle::new([(x, y - 5), (x + 18, y + 5)], Palette99::pick(i).filled())
            });
    }
    chart
        .configure_series_labels()
        .background_style(WHITE.mix(0.9))
        .border_style(BLACK)
        .draw()?;
    Ok(())
}
fn render<DB: DrawingBackend>(
    area: DrawingArea<DB, Shift>,
    data: &Data,
    elements: bool,
) -> Result<()>
where
    DB::ErrorType: 'static,
{
    area.fill(&WHITE)?;
    if elements {
        let panels = area.split_evenly((2, 1));
        stacked(&panels[0], data, false)?;
        stacked(&panels[1], data, true)?;
    } else {
        for (i, panel) in area.split_evenly((3, 1)).iter().enumerate() {
            lines(panel, data, i)?;
        }
    }
    area.present()?;
    Ok(())
}
pub fn redraw(path: &Path, formats: &[String]) -> Result<()> {
    let data: Data = crate::foundation::store::read(path)?;
    ensure!(
        data.schema_version == 1
            && !data.rows.is_empty()
            && data
                .rows
                .windows(2)
                .all(|r| r[0].smearing_ry < r[1].smearing_ry),
        "data_invalid: invalid saved QE EPC plot data"
    );
    for row in &data.rows {
        ensure!(
            row.lambda.is_finite()
                && row.lambda > 0.
                && row.omega_log_k.is_finite()
                && row.omega_log_k > 0.
                && row.elements.values().all(|v| v.is_finite() && *v >= 0.)
                && (row.elements.values().sum::<f64>() - row.lambda).abs() < 1e-8
                && (row.fractions.values().sum::<f64>() - 1.).abs() < 1e-8
                && data.mu_star.iter().all(|mu| row
                    .tc_k
                    .get(&mu.to_string())
                    .is_some_and(|x| x.is_finite() && *x >= 0.)),
            "data_invalid: inconsistent saved QE EPC data"
        );
    }
    let dir = path.parent().unwrap();
    for (name, elements) in [("tc-vs-smearing", false), ("lambda-by-element", true)] {
        let size = if elements { (1100, 1000) } else { (1100, 1300) };
        for format in formats {
            match format.as_str() {
                "png" => render(
                    BitMapBackend::new(&dir.join(format!("{name}.png")), size).into_drawing_area(),
                    &data,
                    elements,
                )?,
                "svg" => render(
                    SVGBackend::new(&dir.join(format!("{name}.svg")), size).into_drawing_area(),
                    &data,
                    elements,
                )?,
                "pdf" => {
                    let mut svg = String::new();
                    render(
                        SVGBackend::with_string(&mut svg, size).into_drawing_area(),
                        &data,
                        elements,
                    )?;
                    qf_plot::svg_to_pdf(&svg, &dir.join(format!("{name}.pdf")))?;
                }
                _ => anyhow::bail!("configuration: unsupported QE EPC plot format {format}"),
            }
        }
    }
    let elements = data.rows[0].elements.keys().collect::<Vec<_>>();
    let mus = data
        .mu_star
        .iter()
        .map(|mu| mu.to_string())
        .collect::<Vec<_>>();
    let mut csv = format!(
        "smearing_Ry,lambda_direct,lambda_spectral,omega_log_K,{},{}\n",
        elements
            .iter()
            .flat_map(|e| [format!("lambda_{e}"), format!("fraction_{e}")])
            .collect::<Vec<_>>()
            .join(","),
        mus.iter()
            .map(|m| format!("Tc_mu{m}_K"))
            .collect::<Vec<_>>()
            .join(",")
    );
    for r in &data.rows {
        csv.push_str(&format!(
            "{},{},{},{},{},{}\n",
            r.smearing_ry,
            r.lambda,
            r.spectral_lambda,
            r.omega_log_k,
            elements
                .iter()
                .flat_map(|e| [r.elements[*e].to_string(), r.fractions[*e].to_string()])
                .collect::<Vec<_>>()
                .join(","),
            mus.iter()
                .map(|m| r.tc_k[m].to_string())
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    fs::write(dir.join("qe-epc.csv"), csv)?;
    Ok(())
}
