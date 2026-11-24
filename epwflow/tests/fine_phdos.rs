//! 完整原生频率的坐标覆盖和带符号 DOS 回归，不执行科学程序。
use epwflow::interpolation::{fine_phdos, native_matrices};

fn freq(points: &[[f64; 3]], values: &[[f64; 3]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for n in [2_i32, 2, 1, 1, 3] {
        bytes.extend(n.to_le_bytes());
    }
    for (q, modes) in points.iter().zip(values) {
        for v in q.iter().chain(modes) {
            bytes.extend(v.to_le_bytes());
        }
    }
    bytes
}

#[test]
fn signed_complete_grid_and_dos_preserve_zero_and_imaginary_modes() {
    let bytes = freq(
        &[[0.; 3], [0.5, 0., 0.]],
        &[[-0.001, 0., 0.002], [0.001, 0.002, 0.003]],
    );
    let data = native_matrices::frequency_mesh(&bytes, [2, 1, 1], 3).unwrap();
    assert!(data.frequencies_mev[0][0] < 0.);
    assert_eq!(data.frequencies_mev[0][1], 0.);
    let density = fine_phdos::density(&data.frequencies_mev, 5.).unwrap();
    let integral = density
        .windows(2)
        .map(|w| (w[1].0 - w[0].0) * (w[0].1 + w[1].1) / 2.)
        .sum::<f64>();
    assert!((integral - 3.).abs() < 1e-6, "{integral}");
    assert!(density.first().unwrap().0 < 0.);
}

#[test]
fn malformed_freq_coordinates_and_payload_are_rejected() {
    let good = freq(&[[0.; 3], [0.5, 0., 0.]], &[[0.; 3]; 2]);
    for bytes in [
        freq(&[[0.; 3]; 2], &[[0.; 3]; 2]),
        freq(&[[0.; 3], [0.2, 0., 0.]], &[[0.; 3]; 2]),
        freq(&[[0.; 3], [0.5, 0., 0.]], &[[f64::NAN; 3]; 2]),
        good[..good.len() - 1].to_vec(),
    ] {
        assert!(native_matrices::frequency_mesh(&bytes, [2, 1, 1], 3).is_err());
    }
    assert!(native_matrices::frequency_mesh(&good, [2, 1, 1], 6).is_err());
}

#[test]
fn saved_groups_use_their_own_grid_and_reject_corrupt_data_without_science() {
    use epwflow::foundation::{config::Config, layout, stages::Step};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let root = std::env::temp_dir().join(format!(
        "dftflow-fine-dos-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut cfg: Config = toml::from_str(include_str!("fixtures/input.toml")).unwrap();
    cfg.work_dir = root.clone();
    cfg.plot.formats = vec!["svg".into()];
    layout::initialize(&cfg).unwrap();
    let qe = Step::Phonon.directory(&cfg);
    fs::create_dir_all(&qe).unwrap();
    fs::write(
        qe.join("Test.phdos.dat"),
        "# QE native\n-100 0\n0 0.01\n100 0\n",
    )
    .unwrap();
    let stage = Step::Fine.directory(&cfg);
    let a = stage.join("01.first");
    let b = stage.join("02.second");
    for (dir, grid) in [(&a, [2, 1, 1]), (&b, [1, 2, 1])] {
        fs::create_dir_all(dir.join("out/Test.ephmat")).unwrap();
        fs::write(
            dir.join("epw_fine.in"),
            format!(
                "&inputepw\n prefix = 'Test'\n nqf1 = {}\n nqf2 = {}\n nqf3 = {}\n/\n",
                grid[0], grid[1], grid[2]
            ),
        )
        .unwrap();
        fs::write(dir.join("crystal.fmt"), "1\n3\n").unwrap();
        fs::write(
            dir.join("epw_fine.out"),
            "Program EPW v.6.1 starts\nTotal program execution\nEPW : 1s CPU 2s WALL\n",
        )
        .unwrap();
        let mut bytes = vec![];
        for n in [2_i32, grid[0], grid[1], grid[2], 3] {
            bytes.extend(n.to_le_bytes());
        }
        let q: [f64; 3] = if grid[0] == 2 {
            [0.5, 0., 0.]
        } else {
            [0., 0.5, 0.]
        };
        for (point, row) in [([0.; 3], [-0.001, 0., 0.002]), (q, [0.001, 0.002, 0.003])] {
            for v in point.into_iter().chain(row) {
                bytes.extend(v.to_le_bytes());
            }
        }
        fs::write(dir.join("out/Test.ephmat/freq"), bytes).unwrap();
    }
    let before = fs::read(a.join("out/Test.ephmat/freq")).unwrap();
    let outputs = fine_phdos::plot_existing(&cfg).unwrap();
    assert_eq!(outputs.len(), 2);
    for dir in [&a, &b] {
        let output = root
            .join("results/7.epw-fine")
            .join(dir.file_name().unwrap());
        assert!(output.join("phonon-dos.svg").is_file());
        assert!(fs::read_to_string(output.join("epw_phdos.dat"))
            .unwrap()
            .contains("signed frequencies retained"));
    }
    assert_eq!(before, fs::read(a.join("out/Test.ephmat/freq")).unwrap());
    let saved = root.join("standalone.plot.json");
    fs::copy(
        root.join("results/7.epw-fine/01.first/phonon-dos.plot.json"),
        &saved,
    )
    .unwrap();
    fine_phdos::redraw_saved(&saved, &[qf_config::PlotFormat::Svg]).unwrap();
    assert!(root.join("standalone.svg").is_file());
    fs::write(b.join("out/Test.ephmat/freq"), "broken").unwrap();
    assert!(fine_phdos::plot_existing(&cfg)
        .unwrap_err()
        .to_string()
        .contains("plot_failed"));
    assert_eq!(before, fs::read(a.join("out/Test.ephmat/freq")).unwrap());
    fs::remove_dir_all(root).unwrap();
}
