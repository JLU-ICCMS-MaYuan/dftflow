//! EPW 必开参数的配置与原生输入契约；不启动科学程序。
use epwflow::{
    foundation::{
        config::Config,
        native_config::{self, COARSE, FINE, SUPER, WANNIER},
        stages::{self, Step},
    },
    interpolation::epw_config::{EpwConfig, NativeStage},
    path_coupling::STAGE,
};
use serde_json::{json, Value};

fn config() -> Config {
    toml::from_str(include_str!("fixtures/input.toml")).unwrap()
}
fn input_with_subtasks() -> Value {
    let mut v = serde_json::to_value(config()).unwrap();
    v["stages"]["7.epw-fine-extra"] = v["stages"][FINE].clone();
    v["stages"]["7.epw-fine-extra"]["degaussq"] = json!(2.0);
    v["stages"][STAGE] =
        json!({"epw_g":{"fsthick":100.0},"nesting":{"fsthick":1.0,"degaussw":0.05,"nkf":[2,2,2]}});
    v["workflow"][STAGE] = json!({"epw_points_per_edge":3,"nesting_points_per_edge":4,"fermi_source":"coarse","band_pairs":[{"qe":[1,1],"epw":[1,1]}],"mode_pairs":[[1,1]]});
    // 模拟原有配置：所有调用均未填写新字段。
    fn remove(v: &mut Value) {
        if let Some(object) = v.as_object_mut() {
            object.remove("use_ws");
            for value in object.values_mut() {
                remove(value);
            }
        }
    }
    remove(&mut v);
    v
}
fn tasks() -> Vec<Vec<&'static str>> {
    vec![
        vec![WANNIER, "epw"],
        vec![COARSE, "epw"],
        vec![COARSE, "comparison", "epw"],
        vec![FINE, "epw"],
        vec![FINE, "spectra", "extra", "epw"],
        vec![SUPER, "iso", "epw"],
        vec![SUPER, "aniso", "epw"],
        vec![STAGE, "epw_g", "epw"],
        vec![STAGE, "nesting", "epw"],
    ]
}
fn enabled(text: &str) {
    let assignments = regex::Regex::new(r"(?im)^\s*use_ws\s*=\s*(\S+)").unwrap();
    let values = assignments
        .captures_iter(text)
        .map(|c| c[1].to_owned())
        .collect::<Vec<_>>();
    assert_eq!(values, [".true."], "{text}");
}

#[test]
fn missing_default_and_roundtrips_cover_all_epw_calls_and_subtasks() {
    let cfg: Config = serde_json::from_value(input_with_subtasks()).unwrap();
    let grouped = cfg.to_stage_toml().unwrap();
    for restored in [
        cfg.clone(),
        toml::from_str(&toml::to_string_pretty(&cfg).unwrap()).unwrap(),
        toml::from_str(&grouped).unwrap(),
    ] {
        for task in tasks() {
            let mut parameter = task.clone();
            parameter.extend(["INPUTEPW", "use_ws"]);
            assert!(restored.native_value::<bool>(&parameter).unwrap());
            enabled(&restored.apply_native(&task, "&inputepw\n/\n").unwrap());
        }
    }
    let qe = cfg
        .apply_native(&["1.qe-scf", "pw"], "&CONTROL\n/\n")
        .unwrap();
    assert!(!qe.contains("use_ws"));
}

#[test]
fn explicit_true_has_same_scientific_parameters_as_omission() {
    let cfg: Config = serde_json::from_value(input_with_subtasks()).unwrap();
    let mut explicit = cfg.clone();
    for task in tasks() {
        let mut path = task;
        path.extend(["INPUTEPW", "use_ws"]);
        explicit.set_native(&path, json!(true)).unwrap();
    }
    for step in Step::ALL {
        assert_eq!(
            stages::parameters(&cfg, step).unwrap(),
            stages::parameters(&explicit, step).unwrap()
        );
    }
}

#[test]
fn false_and_wrong_types_are_rejected_with_public_configuration_location() {
    let template = input_with_subtasks();
    for name in [
        WANNIER,
        COARSE,
        "6.epw-comparison",
        FINE,
        "7.epw-fine-extra",
        "8.epw-iso",
        "8.epw-aniso",
    ] {
        for value in [json!(false), json!("true"), json!(1)] {
            let mut v = template.clone();
            v["stages"][name]["use_ws"] = value;
            let error = serde_json::from_value::<Config>(v).unwrap_err().to_string();
            assert!(
                error.contains(&format!("{name}.use_ws")) && error.contains("must be true"),
                "{error}"
            );
        }
    }
    for role in ["epw_g", "nesting"] {
        let mut v = template.clone();
        v["stages"][STAGE][role]["use_ws"] = json!(false);
        let error = serde_json::from_value::<Config>(v).unwrap_err().to_string();
        assert!(
            error.contains(role) && error.contains("use_ws must be true"),
            "{error}"
        );
    }
    let cfg: Config = serde_json::from_value(template).unwrap();
    let mut grouped: toml::Value = toml::from_str(&cfg.to_stage_toml().unwrap()).unwrap();
    grouped["stages"][COARSE]["use_ws"] = toml::Value::Boolean(false);
    let error = toml::from_str::<Config>(&toml::to_string(&grouped).unwrap())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("6.epw-coarse.use_ws") && error.contains("must be true"),
        "{error}"
    );
}

#[test]
fn native_edits_cannot_disable_or_remove_the_effective_default() {
    let mut cfg = config();
    let parameter = [COARSE, "epw", "INPUTEPW", "use_ws"];
    let before = cfg.stage_document().unwrap();
    assert!(cfg.set_native(&parameter, json!(false)).is_err());
    assert_eq!(cfg.stage_document().unwrap(), before);
    cfg.set_native(&parameter, Value::Null).unwrap();
    assert!(cfg.native_value::<bool>(&parameter).unwrap());
}

#[test]
fn production_model_comparison_and_fine_generators_keep_the_parameter() {
    let cfg = config();
    let epw = EpwConfig::from_config(&cfg)
        .unwrap()
        .with_species(&["Mg".into(), "B".into()])
        .unwrap();
    for stage in [
        NativeStage::ReuseWannier,
        NativeStage::Comparison,
        NativeStage::FineMatrices,
    ] {
        enabled(
            &epw.native_input(
                stage,
                "./out",
                "./save",
                cfg.interpolation.phonon_smearings_mev[0],
            )
            .unwrap(),
        );
    }
}

#[test]
fn direct_apply_cannot_emit_a_disabled_input_even_without_normalization() {
    let v = json!({COARSE:{"workflow":{"derived":{}},"epw":{"INPUTEPW":{}}}});
    enabled(
        &native_config::apply(&v, &[COARSE, "epw"], "&inputepw\n use_ws = .false.\n/\n").unwrap(),
    );
    let mut v = v;
    v[COARSE]["epw"]["INPUTEPW"]["use_ws"] = json!(false);
    assert!(native_config::apply(&v, &[COARSE, "epw"], "&inputepw\n/\n").is_err());
}
