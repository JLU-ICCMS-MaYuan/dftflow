//! 八阶段显式重绘：无分配、无科学调用，已有图片也必须覆盖。
use super::*;

#[test]
fn plot_cli_redraws_six_stages_without_science_or_submission() {
    let c = Case::numbered();
    c.stage_setup();
    let stages = [
        (0, "scf", "1.qe-scf", "scf-band-ranges.png"),
        (0, "nscf", "2.qe-nscf", "nscf-band-ranges.png"),
        (0, "electronic", "3.qe-electronic", "electronic.png"),
        (0, "phonon", "4.qe-phonon-nosplit", "phonon.png"),
        (1, "wannier", "5.epw-wannier", "electronic.png"),
        (1, "coarse", "6.epw-coarse", "phonon.png"),
    ];
    for (_, stage, _, _) in stages {
        success(c.stage_submit(stage, false));
        success(c.stage_execute());
    }
    let before = (c.calls(), c.post_calls(), fs::read(c.root.join("submissions")).unwrap());
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    for stage in ["4.qe-phonon-nosplit","6.epw-coarse"] {
        fs::remove_file(cfg.work_dir.join("results").join(stage).join("phonon.plot.json")).unwrap();
    }
    fs::remove_file(cfg.work_dir.join("results/6.epw-coarse/decay.plot.json")).unwrap();
    let science = ["1.qe-scf/scf.out", "2.qe-nscf/nscf.out", "5.epw-wannier/scf.wout"]
        .map(|name| store::Identity::capture(&cfg.work_dir.join(name)).unwrap());
    for (bin, stage, folder, image) in stages {
        let image = cfg.work_dir.join("results").join(folder).join(image);
        let previous = fs::read_dir(image.parent().unwrap()).unwrap().map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| matches!(e.to_str(), Some("png" | "svg" | "pdf"))))
            .map(|p| {let modified=fs::metadata(&p).unwrap().modified().unwrap(); (p,modified)})
            .collect::<Vec<_>>();
        success(c.numbered_cli(bin, &["--stage", stage, "--plot"], None, stage));
        for (path, modified) in previous {
            assert!(fs::metadata(&path).unwrap().modified().unwrap() > modified,
                "{stage}: explicit redraw omitted {}",path.display());
        }
        assert_eq!(&fs::read(&image).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
    }
    assert_eq!(before, (c.calls(), c.post_calls(), fs::read(c.root.join("submissions")).unwrap()));
    for id in science { id.verify().unwrap(); }
}

#[test]
fn plot_cli_electronic_restores_all_plots_when_saved_reports_are_missing() {
    let c=Case::numbered();c.stage_setup();
    for stage in ["scf","nscf","electronic"] {
        success(c.stage_submit(stage,false));success(c.stage_execute());
    }
    let results=c.root.join("run/results/3.qe-electronic");
    for name in ["electronic","electronic-from-lowest-to-highest","electronic-band-ranges"] {
        fs::remove_file(results.join(format!("{name}.png"))).unwrap();
    }
    for name in ["electronic.plot.json","electronic-from-lowest-to-highest.plot.json","electronic-band-ranges.json"] {
        fs::remove_file(results.join(name)).unwrap();
    }
    let before=(c.calls(),c.post_calls(),fs::read(c.root.join("submissions")).unwrap());
    success(c.numbered_cli(0,&["--stage","electronic","--plot"],None,"all-electronic"));
    for name in ["electronic","electronic-from-lowest-to-highest","electronic-band-ranges"] {
        assert!(results.join(format!("{name}.png")).is_file(),"missing {name}");
    }
    assert_eq!(before,(c.calls(),c.post_calls(),fs::read(c.root.join("submissions")).unwrap()));
}

#[test]
fn plot_cli_electronic_redraws_remaining_figures_after_one_output_fails() {
    let c=Case::numbered();c.stage_setup();
    for stage in ["scf","nscf","electronic"] {
        success(c.stage_submit(stage,false));success(c.stage_execute());
    }
    let results=c.root.join("run/results/3.qe-electronic");
    fs::remove_file(results.join("electronic.png")).unwrap();
    fs::create_dir(results.join("electronic.png")).unwrap();
    fs::remove_file(results.join("electronic-from-lowest-to-highest.png")).unwrap();
    fs::remove_file(results.join("electronic-band-ranges.png")).unwrap();
    fs::remove_file(results.join("electronic-band-ranges.json")).unwrap();
    let before=(c.calls(),c.post_calls(),fs::read(c.root.join("submissions")).unwrap());
    let out=c.numbered_cli(0,&["--stage","electronic","--plot"],None,"partial-electronic");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("electronic.png"));
    for name in ["electronic-from-lowest-to-highest.png","electronic-band-ranges.png"] {
        assert!(results.join(name).is_file(),"one failure must not omit {name}");
    }
    assert_eq!(before,(c.calls(),c.post_calls(),fs::read(c.root.join("submissions")).unwrap()));
}

#[test]
fn plot_cli_electronic_rebuilds_both_windows_from_either_saved_figure() {
    let c=Case::numbered();c.stage_setup();
    for stage in ["scf","nscf","electronic"] {
        success(c.stage_submit(stage,false));success(c.stage_execute());
    }
    let results=c.root.join("run/results/3.qe-electronic");
    let before=(c.calls(),c.post_calls(),fs::read(c.root.join("submissions")).unwrap());
    for stem in ["electronic-from-lowest-to-highest","electronic"] {
        fs::remove_file(results.join(format!("{stem}.png"))).unwrap();
        fs::remove_file(results.join(format!("{stem}.plot.json"))).unwrap();
        success(c.numbered_cli(0,&["--stage","electronic","--plot"],None,"either-window"));
        assert!(results.join(format!("{stem}.png")).is_file());
        let full:Value=store::read(&results.join("electronic-from-lowest-to-highest.plot.json")).unwrap();
        assert!(full["bounds"][0].as_f64().unwrap()<full["bounds"][1].as_f64().unwrap());
    }
    assert_eq!(before,(c.calls(),c.post_calls(),fs::read(c.root.join("submissions")).unwrap()));
}

#[test]
fn plot_cli_wannier_redraws_existing_diagnostics_alongside_combined_plots() {
    let c=Case::numbered();c.stage_setup();
    for stage in ["scf","nscf","electronic","wannier"] {
        success(c.stage_submit(stage,false));success(c.stage_execute());
    }
    let cfg=config::Config::load(&c.root.join("input.toml")).unwrap();
    let log=cfg.work_dir.join("5.epw-wannier/scf.wout");
    let text=fs::read_to_string(&log).unwrap();
    fs::write(&log,format!("{text}\nCycle: 1\nSum of centres and spreads (0,0,0) 12.5\nCycle: 2\nSum of centres and spreads (0,0,0) 11.2\n")).unwrap();
    let diagnostics=epwflow::foundation::wannier_diagnostics::generate(&cfg).unwrap();
    let images=fs::read_dir(&diagnostics).unwrap().map(|e| e.unwrap().path())
        .filter(|p|p.extension().is_some_and(|e| e=="png"))
        .collect::<Vec<_>>();
    assert!(!images.is_empty());
    for image in &images {fs::remove_file(image).unwrap();}
    let before=(c.calls(),c.post_calls(),fs::read(c.root.join("submissions")).unwrap());
    success(c.numbered_cli(1,&["--stage","wannier","--plot"],None,"all-wannier"));
    for image in images {assert!(image.is_file(),"omitted {}",image.display());}
    assert_eq!(before,(c.calls(),c.post_calls(),fs::read(c.root.join("submissions")).unwrap()));
}

#[test]
fn plot_cli_fine_and_superconductivity_use_only_existing_stage_data() {
    let c = Case::numbered();
    c.numbered_change(|cfg| cfg.plot.formats = vec!["svg".into()]);
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    epwflow::foundation::layout::initialize(&cfg).unwrap();
    let fine = epwflow::interpolation::fine::directory(&cfg).unwrap();
    let gap = cfg.work_dir.join("8.epw-superconductivity/01.grid/iso-mu0.1-Tc10-20");
    let other_gap=cfg.work_dir.join("8.epw-superconductivity/02.grid/iso-mu0.2-Tc10-20");
    let other_fine=fine.with_file_name("02.k8x8x8-q4x4x4-fsthick0.4eV-degaussw0.1eV");
    for dir in [&fine, &other_fine, &gap, &other_gap] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("Test.a2f"), "0 0 0\n10 0.5 0.2\n20 1 0.9\n30 0 1\n").unwrap();
    }
    // 同一公开绘图请求覆盖当前含 DOS 尾注和旧版无 DOS 尾注的原生主谱。
    fs::write(fine.join("Test.a2f"), "w[meV] a2f and integrated 2*a2f/w for 2 smearing values\n1 0.2 0.8 0.3 0.9\n2 0.4 0.6 0.7 1.2\nIntegrated el-ph coupling\n# 0.7 1.2\nDOS (eV) 0.2\nSummed el-ph coupling 0.7\n").unwrap();
    fs::write(other_fine.join("Test.a2f"), "w[meV] a2f and integrated 2*a2f/w for 1 smearing values\n1 0.2 0.3\n2 0.4 0.7\nIntegrated el-ph coupling\n# 0.7\nSummed el-ph coupling 0.7\n").unwrap();
    let omega = std::f64::consts::PI * 8.617333262e-5 * 10.;
    fs::write(gap.join("Test.imag_iso_010.00"), format!("{omega} 2 0.01\n{} 2 0.005\n", 3. * omega)).unwrap();
    fs::copy(gap.join("Test.imag_iso_010.00"),other_gap.join("Test.imag_iso_010.00")).unwrap();
    let before = (c.calls(), c.post_calls());
    let fine_output = cfg.work_dir.join("results/7.epw-fine")
        .join(fine.file_name().unwrap()).join("coupling_strength.svg");
    let gap_output = cfg.work_dir.join("results/8.epw-superconductivity/01.grid/iso-mu0.1-Tc10-20/iso_gap_vs_T.svg");
    for (stage, output) in [("fine", &fine_output), ("superconductivity", &gap_output)] {
        success(c.numbered_cli(2, &["--stage", stage, "--plot"], None, stage));
        assert!(fs::read_to_string(output).unwrap().contains("<svg"));
        fs::write(output, "replace this existing image").unwrap();
        success(c.numbered_cli(2, &["--stage", stage, "--plot"], None, stage));
        assert!(fs::read_to_string(output).unwrap().contains("<svg"));
    }
    assert!(cfg.work_dir.join("results/7.epw-fine").join(other_fine.file_name().unwrap())
        .join("coupling_strength.svg").is_file(),"every fine parameter group must be redrawn");
    assert!(cfg.work_dir.join("results/8.epw-superconductivity/02.grid/iso-mu0.2-Tc10-20/iso_gap_vs_T.svg")
        .is_file(),"every superconductivity parameter group must be redrawn");
    assert_eq!(before, (c.calls(), c.post_calls()));
    assert!(!c.root.join("submissions").exists());
}

#[test]
fn plot_cli_missing_data_and_execution_flags_never_start_work() {
    let c = Case::numbered();
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    epwflow::foundation::layout::initialize(&cfg).unwrap();
    for (bin, stage) in [(0,"scf"),(0,"nscf"),(0,"electronic"),(0,"phonon"),
        (1,"wannier"),(1,"coarse"),(2,"fine"),(2,"superconductivity")] {
        let out = c.numbered_cli(bin, &["--stage",stage,"--plot"], None, "missing");
        assert!(!out.status.success(), "{stage}: missing data must be reported");
        assert!(!String::from_utf8_lossy(&out.stderr).contains("use epw_wannier --plot"),
            "{stage}: stage must support --plot: {}", String::from_utf8_lossy(&out.stderr));
        for flag in ["-s", "-r", "--resume"] {
            let out = c.numbered_cli(bin, &["--stage",stage,"--plot",flag], None, "conflict");
            assert!(!out.status.success());
            assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be used"));
        }
    }
    assert_eq!(c.calls(), (String::new(), String::new(), String::new()));
    assert!(c.post_calls().is_empty());
    assert!(!c.root.join("submissions").exists());
}
