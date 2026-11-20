//! F5 交付模块族（spec 0014，FR-001~FR-010）。
pub mod acceptance;
pub mod cli;
pub mod collect;
pub mod compare;
pub mod decay;
pub mod comparison;
pub mod comparison_plot;
pub mod native;
pub mod native_plot;
pub mod plot;
pub(crate) mod publication;
pub mod regression;
pub mod report_store;
pub mod scheduler;

/// 只识别仍属于编号工作区的第 8 步根结果，不改变可移动旧交付包的读取。
pub(crate) fn numbered_superconductivity_work(results: &std::path::Path) -> Option<&std::path::Path> {
    if results.file_name()? != "8.epw-superconductivity" {
        return None;
    }
    let parent = results.parent()?;
    if parent.file_name()? != "results" {
        return None;
    }
    let work = parent.parent()?;
    crate::foundation::layout::enabled(work).then_some(work)
}

fn method_plot_count(results: &std::path::Path) -> anyhow::Result<usize> {
    if !results.is_dir() {
        return Ok(0);
    }
    let mut count = 0;
    let is_method = |path: &std::path::Path| path.strip_prefix(results)
        .is_ok_and(crate::superconductivity::plot::method_relative);
    let mut methods = Vec::new();
    for parameter in std::fs::read_dir(results)? {
        let parameter = parameter?;
        if !parameter.file_type()?.is_dir() {
            continue;
        }
        if is_method(&parameter.path()) {
            methods.push(parameter.path());
            continue;
        }
        for method in std::fs::read_dir(parameter.path())? {
            let method = method?;
            if method.file_type()?.is_dir() && is_method(&method.path()) {
                methods.push(method.path());
            }
        }
    }
    for method in methods {
        for figure in std::fs::read_dir(method)? {
            let figure = figure?;
            if figure.file_type()?.is_file()
                && figure.path().extension().is_some_and(|ext| matches!(ext.to_str(), Some("svg" | "png" | "pdf")))
            {
                count += 1;
            }
        }
    }
    Ok(count)
}

/// 统一收集入口；比较诊断和原生求解共享结果根目录，各自保留版本清单。
pub fn collect_results(
    work: &std::path::Path,
    output: Option<&std::path::Path>,
) -> anyhow::Result<std::path::PathBuf> {
    if output.is_none() && crate::foundation::layout::enabled(work) {
        let root=work.join("results");
        crate::foundation::stage_results::check(&root)?;
        return Ok(root);
    }
    let result = output
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate::foundation::layout::path(work,"results"));
    if crate::foundation::layout::enabled(work) {
        return native::collect(work,Some(&result));
    }
    let mut found = false;
    if crate::foundation::layout::path(&work, "superconductivity/manifest.json").exists() {
        if crate::foundation::layout::enabled(work) {return native::collect(work,Some(&result));}
        native::collect(work, Some(&result))?;
        found = true;
    }
    if crate::foundation::layout::path(&work, "interpolation/comparison/manifest.json").exists()
        && (!crate::foundation::layout::enabled(work) || !found) {
        comparison::collect(work, Some(&result))?;
        found = true;
    }
    anyhow::ensure!(found, "data_invalid: No native or comparative results to collect");
    Ok(result)
}

pub fn plot_results(
    results: &std::path::Path,
    output: Option<&std::path::Path>,
    formats: &[String],
) -> anyhow::Result<std::path::PathBuf> {
    if let Some(work) = numbered_superconductivity_work(results) {
        anyhow::ensure!(output.is_none(), "input_conflict: numbered superconductivity redraw keeps its method directories; --output is unsupported");
        anyhow::ensure!(!formats.is_empty(), "data_invalid: empty plot formats");
        let formats = formats.iter().map(|format| match format.as_str() {
            "png" => Ok(qf_config::PlotFormat::Png),
            "svg" => Ok(qf_config::PlotFormat::Svg),
            "pdf" => Ok(qf_config::PlotFormat::Pdf),
            _ => anyhow::bail!("data_invalid: Format only for png,svg,pdf"),
        }).collect::<anyhow::Result<Vec<_>>>()?;
        let report = crate::superconductivity::plot::plot_existing(work, results.parent().unwrap(), &formats)?;
        println!("superconductivity_plots: {}", report.files.len());
        println!("plot_warnings: {}", report.warnings.len());
        return Ok(results.into());
    }
    if results.join("native.plot.json").is_file() { return native_plot::plot(results,output,formats); }
    // Issue #72 B04: 识别能带范围图结果包
    let has_method_results = numbered_superconductivity_work(&results.join("8.epw-superconductivity"))
        .is_some_and(|work| work.join("8.epw-superconductivity").is_dir());
    if has_method_results || results.join("index.json").exists() || crate::qe_data::save::files(results)?.iter().any(|f| {
        let path = f.relative_path.to_string_lossy();
        path.ends_with(".plot.json") || path.ends_with("-band-ranges.json")
    }) {
        let target=if let Some(output)=output {
            anyhow::ensure!(!output.exists(),"input_conflict: Repaint output already exists");
            crate::qe_data::save::copy_tree(results,output)?;
            output
        } else {results};
        return crate::foundation::stage_results::redraw(target);
    }
    let mut found = false;
    let target = output
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| results.join("figures"));
    if results.join("manifest.json").exists() {
        native_plot::plot(results, Some(&target), formats)?;
        found = true;
    }
    if results.join("comparison/manifest.json").exists() {
        comparison_plot::plot(results, Some(&target), formats)?;
        found = true;
    }
    anyhow::ensure!(found, "data_invalid: No Plotable Results Package");
    Ok(target)
}

pub fn check_results(results: &std::path::Path) -> anyhow::Result<serde_json::Value> {
    if let Some(work) = numbered_superconductivity_work(results) {
        let doc = crate::foundation::readable_state::read(work, crate::foundation::stages::Step::Superconductivity)?;
        let scientific = doc.get("Stage", "Scientific status").unwrap_or("not validated");
        // 这里只报告已有科学状态；图片数量和绘图状态不替代科学核验。
        return Ok(serde_json::json!({
            "schema_version": 1,
            "operation_status": "ok",
            "scientific_status": scientific,
            "native_complete": scientific == "completed",
            "workflow_complete": scientific == "completed",
            "plotting_status": doc.get("Automatic plotting", "Status").unwrap_or("not started"),
            "method_plot_files": method_plot_count(results)?,
        }));
    }
    if results.join("native.plot.json").is_file() {
        let mut report=native::check(results)?;
        let figures=native_plot::check(results)?;
        report["workflow_complete"]=(report["native_complete"]==true && figures).into();return Ok(report);
    }

    // Issue #72 B04: check_results 也要识别能带范围图
    if results.join("index.json").exists() || crate::qe_data::save::files(results)?.iter().any(|f| {
        let path = f.relative_path.to_string_lossy();
        path.ends_with(".plot.json") || path.ends_with("-band-ranges.json")
    }) {
        let index=crate::foundation::stage_results::check(results)?;
        return Ok(serde_json::json!({"schema_version":1,"operation_status":"ok","stage_results_verified":true,"entries":index.entries,"workflow_complete":false}));
    }
    let mut report =
        serde_json::json!({"schema_version":1,"operation_status":"ok","workflow_complete":false});
    let mut found = false;
    if results.join("manifest.json").exists() {
        report = native::check(results)?;
        let figures = native_plot::check(results)?;
        report["native_figures_verified"] = figures.into();
        report["workflow_complete"] = (report["native_complete"] == true && figures).into();
        found = true;
    }
    if results.join("comparison/manifest.json").exists() {
        let data = comparison::load(&results.join("comparison"))?;
        let summary = comparison::summary(&data);
        report["comparison_complete"] = summary["comparison_complete"].clone();
        report["differences"] = summary["differences"].clone();
        report["figures_verified"] = comparison_plot::check_figures(results)?.into();
        if report["figures_verified"] != true {
            report["workflow_complete"] = false.into();
        }
        found = true;
    }
    anyhow::ensure!(found, "data_invalid: The result package is missing");
    Ok(report)
}

pub fn finalize(work: &std::path::Path) -> anyhow::Result<std::path::PathBuf> {
    finalize_to(work, None)
}

pub fn finalize_to(
    work: &std::path::Path,
    output: Option<&std::path::Path>,
) -> anyhow::Result<std::path::PathBuf> {
    let results = collect_results(work, output)?;
    plot_results(&results, None, &["png".into(), "svg".into(), "pdf".into()])?;
    anyhow::ensure!(
        check_results(&results)?["workflow_complete"] == true,
        "partial: native delivery or plots are incomplete"
    );
    Ok(results)
}
