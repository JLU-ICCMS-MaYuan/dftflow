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
    let science = ["1.qe-scf/scf.out", "2.qe-nscf/nscf.out", "5.epw-wannier/scf.wout"]
        .map(|name| store::Identity::capture(&cfg.work_dir.join(name)).unwrap());
    for (bin, stage, folder, image) in stages {
        let image = cfg.work_dir.join("results").join(folder).join(image);
        let previous = fs::metadata(&image).unwrap().modified().unwrap();
        success(c.numbered_cli(bin, &["--stage", stage, "--plot"], None, stage));
        assert!(fs::metadata(&image).unwrap().modified().unwrap() > previous,
            "{stage}: explicit redraw must replace even a current image");
        assert_eq!(&fs::read(&image).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
    }
    assert_eq!(before, (c.calls(), c.post_calls(), fs::read(c.root.join("submissions")).unwrap()));
    for id in science { id.verify().unwrap(); }
}

#[test]
fn plot_cli_fine_and_superconductivity_use_only_existing_stage_data() {
    let c = Case::numbered();
    c.numbered_change(|cfg| cfg.plot.formats = vec!["svg".into()]);
    let cfg = config::Config::load(&c.root.join("input.toml")).unwrap();
    epwflow::foundation::layout::initialize(&cfg).unwrap();
    let fine = epwflow::interpolation::fine::directory(&cfg).unwrap();
    let gap = cfg.work_dir.join("8.epw-superconductivity/01.grid/iso-mu0.1-Tc10-20");
    for dir in [&fine, &gap] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("Test.a2f"), "0 0 0\n10 0.5 0.2\n20 1 0.9\n30 0 1\n").unwrap();
    }
    let omega = std::f64::consts::PI * 8.617333262e-5 * 10.;
    fs::write(gap.join("Test.imag_iso_010.00"), format!("{omega} 2 0.01\n{} 2 0.005\n", 3. * omega)).unwrap();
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
