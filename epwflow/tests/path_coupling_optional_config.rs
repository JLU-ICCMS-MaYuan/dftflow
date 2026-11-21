//! 第九步 QE 调用段存在性和配置往返契约。
use epwflow::{
    foundation::config::Config,
    path_coupling::{request, STAGE},
};
use serde_json::{json, Value};

fn input(qe: bool) -> Value {
    let cfg: Config = toml::from_str(include_str!("fixtures/input.toml")).unwrap();
    let mut value = serde_json::to_value(cfg).unwrap();
    value["kpath"] = json!("KPATH.in");
    value["stages"][STAGE] =
        json!({"epw_g":{"fsthick":100.0},"nesting":{"fsthick":1.0,"degaussw":0.05,"nkf":[2,2,2]}});
    value["workflow"][STAGE] = json!({"epw_points_per_edge":3,"nesting_points_per_edge":4,"fermi_source":"coarse","band_pairs":[{"qe":[1,1],"epw":[1,1]}],"mode_pairs":[[1,1]]});
    if qe {
        value["stages"][STAGE]["qe_g"] = json!({"tr2_ph":1e-12});
        value["workflow"][STAGE]["qe_points_per_edge"] = json!(2);
    }
    value
}

#[test]
fn omitted_qe_and_sampling_stay_omitted_after_roundtrip() {
    let cfg: Config = serde_json::from_value(input(false)).unwrap();
    request::load(&cfg).unwrap();
    let text = toml::to_string_pretty(&cfg).unwrap();
    assert!(
        !text.contains("qe_g") && !text.contains("qe_points_per_edge"),
        "{text}"
    );
    let restored: Config = toml::from_str(&text).unwrap();
    assert_eq!(
        request::branches(&restored).collect::<Vec<_>>(),
        ["epw-g", "epw-nesting"]
    );
}

#[test]
fn qe_sampling_alone_does_not_enable_qe() {
    let mut value = input(false);
    value["workflow"][STAGE]["qe_points_per_edge"] = json!(2);
    let cfg: Config = serde_json::from_value(value).unwrap();
    request::load(&cfg).unwrap();
    assert!(!request::qe_enabled(&cfg));
}

#[test]
fn explicit_qe_requires_sampling_and_valid_native_parameters() {
    let mut value = input(true);
    value["workflow"][STAGE]
        .as_object_mut()
        .unwrap()
        .remove("qe_points_per_edge");
    let cfg: Config = serde_json::from_value(value).unwrap();
    assert!(format!("{:#}", request::load(&cfg).unwrap_err()).contains("qe_points_per_edge"));
    let mut value = input(true);
    value["stages"][STAGE]["qe_g"] = json!({});
    let cfg: Config = serde_json::from_value(value).unwrap();
    assert!(format!("{:#}", request::load(&cfg).unwrap_err()).contains("tr2_ph"));
    let cfg: Config = serde_json::from_value(input(true)).unwrap();
    request::load(&cfg).unwrap();
    assert_eq!(
        request::branches(&cfg).collect::<Vec<_>>(),
        ["epw-g", "qe-g", "epw-nesting"]
    );
}

#[test]
fn epw_calls_remain_required_and_unknown_calls_are_rejected() {
    for name in ["epw_g", "nesting"] {
        let mut value = input(false);
        value["stages"][STAGE].as_object_mut().unwrap().remove(name);
        assert!(serde_json::from_value::<Config>(value).is_err());
    }
    let mut value = input(false);
    value["stages"][STAGE]["qe_typo"] = json!({"tr2_ph":1e-12});
    assert!(serde_json::from_value::<Config>(value).is_err());
}
