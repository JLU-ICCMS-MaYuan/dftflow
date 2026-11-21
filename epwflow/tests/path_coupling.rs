//! 第九步配置与原生格式契约，所有数据均为隔离协议样本。
use epwflow::{
    foundation::{
        config::Config,
        stages::{self, Step},
        store,
    },
    path_coupling::{collect, parse, request},
};
use serde_json::json;
use std::fs;
const END: &str = "Total program execution\nEPW : 1s CPU 2s WALL\n";
fn cfg() -> Config {
    toml::from_str(include_str!("fixtures/input.toml")).unwrap()
}
fn with_path() -> Config {
    let mut value = serde_json::to_value(cfg()).unwrap();
    value["kpath"] = json!("KPATH.in");
    value["stages"]["9.epw-path-coupling"] = json!({"epw_g":{"fsthick":40.0},"qe_g":{"tr2_ph":1e-12},"nesting":{"fsthick":0.5,"degaussw":0.05,"nkf":[4,4,4]}});
    value["workflow"]["9.epw-path-coupling"] = json!({"epw_points_per_edge":4,"qe_points_per_edge":2,"nesting_points_per_edge":8,"fermi_source":"coarse","band_pairs":[{"qe":[1,1],"epw":[1,1]}],"mode_pairs":[[1,1]]});
    serde_json::from_value(value).unwrap()
}

#[test]
fn review_0078_approved_f2_source_and_native_degenerate_representative() {
    let mut v = serde_json::to_value(with_path()).unwrap();
    v["workflow"]["9.epw-path-coupling"]["fermi_source"] = json!("f2");
    let cfg: Config = serde_json::from_value(v).unwrap();
    cfg.validate().unwrap();
}

#[test]
fn review_0078_complete_native_average_allows_one_plot_representative() {
    let request = request::load(&with_path()).unwrap();
    let text = table(NEW, false, 2, 2).replace("0.4", "0.2");
    let data = parse::matrix(&text, true, &[[0.; 3]], [0.; 3], 2, 2).unwrap();
    // 原生完整表已经对两个电子简并空间平均，选择代表曲线不截断原生空间。
    collect::validate_objects(&request, "epw-g", &data).unwrap();
}

#[test]
fn review_0078_explicit_native_window_is_complete_within_model() {
    let text = table(NEW, false, 2, 2)
        .lines()
        .map(|line| {
            let mut values = line
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            if values.len() == 10 && values[0].parse::<usize>().is_ok() {
                for value in &mut values[..2] {
                    *value = (value.parse::<usize>().unwrap() + 1).to_string();
                }
                values.join(" ")
            } else {
                line.into()
            }
        })
        .collect::<Vec<String>>()
        .join("\n");
    let text = text.replace(
        "Electron-phonon vertex",
        "ibndmin = 2 ebndmin = 0.2 eV\nibndmax = 3 ebndmax = 0.4 eV\nElectron-phonon vertex",
    );
    let data = parse::matrix(&text, true, &[[0.; 3]], [0.; 3], 5, 2).unwrap();
    assert_eq!(data.band_window, [2, 3]);
    assert_eq!(data.points[0].rows.len(), 8);
    assert!(parse::matrix(
        &text.replace("ibndmax = 3", "ibndmax = 1"),
        true,
        &[[0.; 3]],
        [0.; 3],
        5,
        2
    )
    .is_err());
}

#[test]
fn review_0078_extra_unrequested_matrix_table_is_rejected() {
    let text = table(NEW, false, 1, 1) + "\nik = 2 coord.: 0.1 0 0\n" + NEW + "\n";
    assert!(parse::matrix(&text, true, &[[0.; 3]], [0.; 3], 1, 1).is_err());
}

#[test]
fn review_0078_later_q_cannot_change_the_fixed_initial_k() {
    let first = table(NEW, false, 1, 1);
    let second = first
        .lines()
        .skip(1)
        .collect::<Vec<_>>()
        .join("\n")
        .replace(END.trim(), "")
        .replace("iq = 1 coord.: 0 0 0", "iq = 2 coord.: 0.5 0 0")
        .replace("ik = 1 coord.: 0 0 0", "ik = 1 coord.: 0.1 0 0");
    let joined = first.replace(END, &(second + "\n" + END));
    for epw in [true, false] {
        let log = if epw {
            joined.clone()
        } else {
            joined.replace("Program EPW v.6.1", "Program PHONON v.7.6")
        };
        assert!(parse::matrix(&log, epw, &[[0.; 3], [0.5, 0., 0.]], [0.; 3], 1, 1).is_err());
    }
}
fn table(header: &str, spin: bool, bands: usize, modes: usize) -> String {
    let mut text=format!("Program EPW v.6.1 starts\nElectron-phonon vertex |g| (meV)\niq = 1 coord.: 0 0 0\nik = 1 coord.: 0 0 0\n{header}\n----------------\n");
    for i in 1..=bands {
        for j in 1..=bands {
            for mode in 1..=modes {
                text.push_str(&format!(
                    "{i} {j} {}{mode} {} {} {} 2.5{}\n",
                    if spin { "1 " } else { "" },
                    i as f64 * 0.2,
                    j as f64 * 0.2,
                    mode as f64 * 3.,
                    if header.contains("g_sym") {
                        " 9 8 7"
                    } else {
                        ""
                    }
                ));
            }
        }
    }
    text.push_str("----------------\n");
    text.push_str(END);
    text
}
const OLD: &str = "ibnd jbnd imode enk[eV] enk+q[eV] omega(q)[meV] |g|[meV]";
const NEW: &str =
    "ibnd jbnd imode enk[eV] enk+q[eV] omega(q)[meV] |g_sym|[meV] |g|[meV] Re(g)[meV] Im(g)[meV]";
const SPIN:&str="ibnd jbnd ispn imode enk[eV] enk+q[eV] omega(q)[meV] |g_sym|[meV] |g|[meV] Re(g)[meV] Im(g)[meV]";

#[test]
fn literal_native_matrix_ignores_unused_energy_frequency_and_complex_columns() {
    for (header, spin) in [(OLD, false), (NEW, false), (SPIN, true)] {
        let text = table(header, spin, 2, 3)
            .lines()
            .map(|line| {
                let mut columns = line
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                if columns.first().is_some_and(|v| v.parse::<usize>().is_ok()) {
                    let shift = usize::from(spin);
                    for column in [3 + shift, 4 + shift, 5 + shift] {
                        columns[column] = "not-read".into();
                    }
                    for column in &mut columns[7 + shift..] {
                        *column = "unused".into();
                    }
                    columns.join(" ")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let text = if spin {
            text.replace("Program EPW v.6.1", "Program PHONON v.7.6")
        } else {
            text
        };
        let data = parse::matrix(&text, !spin, &[[0.; 3]], [0.; 3], 2, 3).unwrap();
        assert_eq!(data.points[0].rows.len(), 12);
        assert!(data.points[0].rows.iter().all(|r| r.g_sym_mev == 2.5));
    }
}

#[test]
fn literal_native_matrix_accepts_adjacent_printed_energies_without_reconstructing_groups() {
    let request = request::load(&with_path()).unwrap();
    let text = table(NEW, false, 2, 2).replace("0.4", "0.2001");
    let data = parse::matrix(&text, true, &[[0.; 3]], [0.; 3], 2, 2).unwrap();
    collect::validate_objects(&request, "epw-g", &data).unwrap();
}

#[test]
fn optional_configuration_roundtrips_and_keeps_legacy_keys_and_default_target() {
    let mut old = cfg();
    old.kpath = Some("KPATH.in".into());
    let new = with_path();
    new.validate().unwrap();
    assert!(!epwflow::path_coupling::configured(&old));
    assert!(epwflow::path_coupling::configured(&new));
    for step in Step::ALL.into_iter().filter(|s| *s != Step::PathCoupling) {
        assert_eq!(
            stages::scientific_key(&old, step).unwrap(),
            stages::scientific_key(&new, step).unwrap()
        );
    }
    for grouped in [false, true] {
        let raw = if grouped {
            new.to_stage_toml().unwrap()
        } else {
            toml::to_string_pretty(&new).unwrap()
        };
        let roundtrip: Config = toml::from_str(&raw).unwrap();
        roundtrip.validate().unwrap();
        assert_eq!(
            new.stage_document().unwrap(),
            roundtrip.stage_document().unwrap()
        );
    }
    assert_eq!(request::load(&new).unwrap().k, [0.; 3]);
    assert!(!Step::PathCoupling.closure().contains(&Step::Fine));
    assert!(!Step::PathCoupling
        .closure()
        .contains(&Step::Superconductivity));
    assert_eq!(
        stages::execution_steps(&new, Step::PathCoupling),
        vec![Step::PathCoupling]
    );
    let root = std::env::temp_dir().join(format!("coarse-controls-{}", store::token()));
    fs::create_dir_all(&root).unwrap();
    let mut render = new.clone();
    render.programs.epw.path = root.join("native-io-stub");
    fs::write(&render.programs.epw.path, "DFTFLOW_EPW_INTERPOLATE=1").unwrap();
    let input = epwflow::interpolation::epw_config::EpwConfig::from_config(&render)
        .unwrap()
        .coarse_model_input("./out", "./save")
        .unwrap();
    let mut old_render = old.clone();
    old_render.programs.epw.path = render.programs.epw.path.clone();
    let old_input = epwflow::interpolation::epw_config::EpwConfig::from_config(&old_render)
        .unwrap()
        .coarse_model_input("./out", "./save")
        .unwrap();
    assert_eq!(
        input, old_input,
        "Adding optional stage 9 must preserve the existing coarse-model input"
    );
    assert!(!input.contains("prtgkk = .true."));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_objects_grids_fermi_and_unknown_settings_are_strict() {
    for (path, value) in [
        (
            vec!["workflow", "9.epw-path-coupling", "band_pairs"],
            json!([]),
        ),
        (
            vec!["workflow", "9.epw-path-coupling", "mode_pairs"],
            json!([[1, 1], [2, 1]]),
        ),
        (
            vec!["workflow", "9.epw-path-coupling", "fermi_source"],
            json!("guess"),
        ),
        (
            vec!["workflow", "9.epw-path-coupling", "qe_points_per_edge"],
            json!(0),
        ),
        (
            vec!["stages", "9.epw-path-coupling", "nesting", "nkf1"],
            json!(0),
        ),
        (
            vec!["stages", "9.epw-path-coupling", "epw_g", "nkf1"],
            json!(2),
        ),
        (
            vec!["stages", "9.epw-path-coupling", "qe_g", "nonsense"],
            json!(true),
        ),
        (
            vec!["stages", "9.epw-path-coupling", "qe_g", "amass"],
            json!([99.]),
        ),
        (
            vec!["stages", "9.epw-path-coupling", "qe_g", "prefix"],
            json!("another-model"),
        ),
    ] {
        let mut v = serde_json::to_value(with_path()).unwrap();
        let mut node = &mut v;
        for key in &path[..path.len() - 1] {
            node = &mut node[*key];
        }
        node[path[path.len() - 1]] = value;
        match serde_json::from_value::<Config>(v) {
            Ok(c) => assert!(c.validate().is_err(), "{path:?}"),
            Err(_) => (),
        }
    }
}

#[test]
fn matrix_headers_select_only_the_native_symmetrized_value() {
    for header in [OLD, NEW] {
        let data =
            parse::matrix(&table(header, false, 2, 3), true, &[[0.; 3]], [0.; 3], 2, 3).unwrap();
        assert_eq!(data.points[0].rows.len(), 12);
        assert_eq!(data.points[0].rows[0].g_sym_mev, 2.5);
        let row = serde_json::to_value(&data.points[0].rows[0]).unwrap();
        assert_eq!(row.as_object().unwrap().len(), 5);
        assert!(row.get("enk_ev").is_none() && row.get("omega_mev").is_none());
    }
    let text = table(SPIN, true, 2, 3).replace("Program EPW v.6.1", "Program PHONON v.7.6");
    let data = parse::matrix(&text, false, &[[0.; 3]], [0.; 3], 2, 3).unwrap();
    assert_eq!(data.points[0].rows[0].spin, 1);
    assert_eq!(data.points[0].rows[0].g_sym_mev, 2.5);
}

#[test]
fn matrix_refuses_truncation_missing_or_duplicate_objects_coordinates_and_nan() {
    let original = table(NEW, false, 2, 3);
    for text in [
        original.replace("1 1 1 0.2 0.2 3 2.5 9 8 7\n", ""),
        original.replace("1 1 2 0.2 0.2 6", "1 1 1 0.2 0.2 3"),
        original.replace("iq = 1 coord.: 0 0 0", "iq = 1 coord.: 0.1 0 0"),
        original.replace("ik = 1 coord.: 0 0 0", "ik = 1 coord.: 0.1 0 0"),
        original.replace("2.5 9", "NaN 9"),
        original.replace("|g_sym|[meV]", "unknown[eV]"),
        original
            .split("----------------\nTotal")
            .next()
            .unwrap()
            .to_owned(),
    ] {
        assert!(
            parse::matrix(&text, true, &[[0.; 3]], [0.; 3], 2, 3).is_err(),
            "accepted malformed native matrix: {text}"
        );
    }
    assert!(parse::matrix(&original, true, &[[0.; 3], [0.5, 0., 0.]], [0.; 3], 2, 3).is_err());
    assert!(
        parse::matrix(&original, true, &[[0.; 3]], [0.; 3], 3, 3).is_err(),
        "A window excluding part of the model must fail"
    );
}

#[test]
fn explicit_objects_are_required_without_reconstructing_degenerate_groups() {
    let request = request::load(&with_path()).unwrap();
    let data = parse::matrix(
        &table(NEW, false, 2, 2).replace("0.4", "0.2"),
        true,
        &[[0.; 3]],
        [0.; 3],
        2,
        2,
    )
    .unwrap();
    collect::validate_objects(&request, "epw-g", &data).unwrap();
    let mut different = data.clone();
    different.points[0]
        .rows
        .iter_mut()
        .find(|r| r.ibnd == 2 && r.jbnd == 2 && r.mode == 1)
        .unwrap()
        .g_sym_mev += 1.;
    // 不按能量重建组，不以不同对象的原生 g 值否决所选曲线。
    collect::validate_objects(&request, "epw-g", &different).unwrap();
    let mut missing = data;
    missing.points[0]
        .rows
        .retain(|r| !(r.ibnd == 1 && r.jbnd == 1 && r.mode == 1));
    assert!(collect::validate_objects(&request, "epw-g", &missing).is_err());
    for omega in ["-0.01", "0", "0.00001", "3"] {
        let text =
            table(NEW, false, 1, 1).replace("0.2 0.2 3 2.5", &format!("0.2 0.2 {omega} 0.0"));
        let data = parse::matrix(&text, true, &[[0.; 3]], [0.; 3], 1, 1).unwrap();
        assert_eq!(data.points[0].rows[0].g_sym_mev, 0.);
        collect::validate_objects(&request, "epw-g", &data).unwrap();
    }
}

#[test]
fn nesting_preserves_raw_label_and_rejects_missing_duplicate_or_nonfinite_points() {
    let text=format!("Program EPW v.6.1 starts\niq = 1 coord.: 0 0 0 wt: 1\nNesting function (q)= 0.123456E+02 [Adimensional]\n{END}");
    let data = parse::nesting(&text, &[[0.; 3]]).unwrap();
    assert_eq!(data.points[0].value, 12.3456);
    assert_eq!(data.native_label, "[Adimensional]");
    assert!(data.convention.contains("no DFTFlow normalization"));
    for damaged in [
        text.replace("0.123456E+02", "NaN"),
        text.replace("0 0 0 wt:", "0.5 0 0 wt:"),
        text.replace("[Adimensional]", ""),
        text.replace(END, ""),
    ] {
        assert!(parse::nesting(&damaged, &[[0.; 3]]).is_err());
    }
    assert!(parse::nesting(&text, &[[0.; 3], [0.5, 0., 0.]]).is_err());
    assert!(parse::nesting(
        &text.replace(
            END,
            &format!("Nesting function (q)= 1 [Adimensional]\n{END}")
        ),
        &[[0.; 3]]
    )
    .is_err());
    let zero = table(NEW, false, 2, 2).replace("3 2.5", "-0.1 0.0");
    let invalid = parse::matrix(&zero, true, &[[0.; 3]], [0.; 3], 2, 2).unwrap();
    assert!(invalid.points[0]
        .rows
        .iter()
        .filter(|r| r.mode == 1)
        .all(|r| r.g_sym_mev == 0.));
}

#[test]
fn legacy_workspace_initialization_keeps_eight_logs_without_stage9() {
    let mut cfg = cfg();
    let root = std::env::temp_dir().join(format!("optional-path-{}", store::token()));
    cfg.work_dir = root.clone();
    epwflow::foundation::readable_state::initialize(&cfg).unwrap();
    assert_eq!(fs::read_dir(root.join("epw-state")).unwrap().count(), 8);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn native_sampling_keeps_nonorthogonal_metric_and_disconnected_segments() {
    let root = std::env::temp_dir().join(format!("coupling-metric-{}", store::token()));
    fs::create_dir_all(&root).unwrap();
    let mut cfg = with_path();
    cfg.work_dir = root.clone();
    cfg.kpath = Some(root.join("KPATH.in"));
    fs::write(
        cfg.kpath.as_ref().unwrap(),
        "0 0 0 G\n1 1 0 M\n1 1 0 M\n1 1 1 A\n0 0 1 L\n0 1 1 H\n",
    )
    .unwrap();
    epwflow::foundation::readable_state::initialize(&cfg).unwrap();
    let model = Step::Coarse.directory(&cfg);
    fs::create_dir_all(&model).unwrap();
    fs::write(
        model.join("crystal.fmt"),
        "2 6 2 0\n1 0 0 0 1 0 0 0 1\n1 0 0 0.5 1 0 0 0 2\n",
    )
    .unwrap();
    let (epw, ticks) = epwflow::path_coupling::inputs::sampling(&cfg, "epw-g").unwrap();
    let (qe, _) = epwflow::path_coupling::inputs::sampling(&cfg, "qe-g").unwrap();
    assert_eq!(epw.len(), 14);
    assert_eq!(qe.len(), 8);
    assert!((epw[4].distance - 3.25f64.sqrt()).abs() < 1e-12);
    assert!((qe[2].distance - epw[4].distance).abs() < 1e-12);
    assert_eq!(
        ticks.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(),
        ["G", "M", "A", "L", "H"]
    );
    assert!(epw.windows(2).any(|w| w[0].segment_id != w[1].segment_id));
    fs::remove_dir_all(root).unwrap();
}
