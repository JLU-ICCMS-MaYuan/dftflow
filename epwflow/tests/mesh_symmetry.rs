//! 第 7 步矩阵元使用不可约 k 与完整 q 网格；只核对配置及生产输入。
use epwflow::{foundation::{config::Config, native_config::FINE}, interpolation::epw_config::EpwConfig};
use serde_json::{json, Value};

fn document() -> Value {
    let cfg: Config = toml::from_str(include_str!("fixtures/input.toml")).unwrap();
    let mut value = serde_json::to_value(cfg).unwrap();
    value["stages"][FINE].as_object_mut().unwrap().remove("mp_mesh_k");
    value["stages"][FINE].as_object_mut().unwrap().remove("mp_mesh_q");
    value
}

#[test]
fn fine_defaults_reduce_k_and_keep_full_q_in_actual_input_and_roundtrip() {
    let cfg: Config = serde_json::from_value(document()).unwrap();
    for cfg in [cfg.clone(), toml::from_str::<Config>(&cfg.to_stage_toml().unwrap()).unwrap()] {
        assert!(cfg.native_value::<bool>(&[FINE,"epw","INPUTEPW","mp_mesh_k"]).unwrap());
        assert!(!cfg.native_value::<bool>(&[FINE,"epw","INPUTEPW","mp_mesh_q"]).unwrap());
        let input = EpwConfig::from_config(&cfg).unwrap().epw_fine_input("out",cfg.interpolation.phonon_smearings_mev[0]).unwrap();
        assert_eq!(input.matches("mp_mesh_k = .true.").count(),1);
        assert_eq!(input.matches("mp_mesh_q = .false.").count(),1);
    }
}

#[test]
fn matrix_route_rejects_reduced_q_before_native_execution() {
    for k in [true,false] {
        let mut doc=document();doc["stages"][FINE]["mp_mesh_k"]=json!(k);doc["stages"][FINE]["mp_mesh_q"]=json!(true);
        let error=serde_json::from_value::<Config>(doc).unwrap_err().to_string();
        assert!(error.contains("mp_mesh_q") && error.contains("full q mesh"),"{error}");
    }
}

#[test]
fn explicit_full_k_is_supported_and_q_type_errors_are_clear() {
    let mut doc=document();doc["stages"][FINE]["mp_mesh_k"]=json!(false);doc["stages"][FINE]["mp_mesh_q"]=json!(false);
    let cfg:Config=serde_json::from_value(doc.clone()).unwrap();
    let input=EpwConfig::from_config(&cfg).unwrap().epw_fine_input("out",cfg.interpolation.phonon_smearings_mev[0]).unwrap();
    assert!(input.contains("mp_mesh_k = .false.") && input.contains("mp_mesh_q = .false."));
    for bad in [json!("false"),json!(1)] {
        doc["stages"][FINE]["mp_mesh_q"]=bad;
        let error=serde_json::from_value::<Config>(doc.clone()).unwrap_err().to_string();
        assert!(error.contains("mp_mesh_q") && error.contains("type error"),"{error}");
    }
}
