//! 细网格原生费米面开关的配置与实际输入生成。
use epwflow::{
    foundation::{config::Config, native_config::FINE},
    interpolation::epw_config::{EpwConfig, NativeStage},
};
use serde_json::{json, Value};

fn document() -> Value {
    let cfg: Config = toml::from_str(include_str!("fixtures/input.toml")).unwrap();
    let mut value = serde_json::to_value(cfg).unwrap();
    value["stages"][FINE]
        .as_object_mut()
        .unwrap()
        .remove("fermi_plot");
    value["stages"]["7.epw-fine-extra"] = value["stages"][FINE].clone();
    value["stages"]["7.epw-fine-extra"]["degaussq"] = json!(2.0);
    value
}

fn assert_input(cfg: &Config, width: f64, expected: &str) {
    let epw = EpwConfig::from_config(cfg)
        .unwrap()
        .with_species(&["Mg".into(), "B".into()])
        .unwrap();
    let text = epw.epw_fine_input("./out", width).unwrap();
    let fields: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("fermi_plot"))
        .collect();
    assert_eq!(fields, [expected], "{text}");
    let coarse = epw
        .native_input(NativeStage::ReuseWannier, "./out", "./save", width)
        .unwrap();
    assert!(!coarse.contains("fermi_plot"));
}

#[test]
fn defaults_to_fermi_surface_output_for_each_fine_grid_call() {
    let cfg: Config = serde_json::from_value(document()).unwrap();
    for cfg in [
        cfg.clone(),
        toml::from_str(&cfg.to_stage_toml().unwrap()).unwrap(),
    ] {
        assert_input(
            &cfg,
            cfg.interpolation.phonon_smearings_mev[0],
            "fermi_plot = .true.",
        );
        assert_input(&cfg, 2.0, "fermi_plot = .true.");
    }
}

#[test]
fn secondary_width_inherits_or_overrides_the_primary_setting() {
    let mut value = document();
    value["stages"][FINE]["fermi_plot"] = json!(false);
    let cfg: Config = serde_json::from_value(value.clone()).unwrap();
    assert_input(
        &cfg,
        cfg.interpolation.phonon_smearings_mev[0],
        "fermi_plot = .false.",
    );
    assert_input(&cfg, 2.0, "fermi_plot = .false.");
    value["stages"]["7.epw-fine-extra"]["fermi_plot"] = json!(true);
    let cfg: Config = serde_json::from_value(value).unwrap();
    assert_input(&cfg, 2.0, "fermi_plot = .true.");
}

#[test]
fn fermi_plot_rejects_invalid_type_and_wrong_stage() {
    for (stage, setting) in [(FINE, json!("true")), ("6.epw-coarse", json!(true))] {
        let mut value = document();
        value["stages"][stage]["fermi_plot"] = setting;
        let error = serde_json::from_value::<Config>(value)
            .unwrap_err()
            .to_string();
        assert!(error.contains(&format!("{stage}.fermi_plot")), "{error}");
    }
}
