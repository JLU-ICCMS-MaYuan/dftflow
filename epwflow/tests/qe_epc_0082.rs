//! 真实 QE 原生文本格式与配置/独立文件 I/O 回归，不代替真实 MgB2 科学验收。
use epwflow::{
    foundation::{config::Config, store},
    qe_data::{epc, tc},
};
use std::{fs, path::PathBuf};
fn temp() -> PathBuf {
    let p = std::env::temp_dir().join(format!("qe-epc-0082-{}", store::token()));
    fs::create_dir_all(&p).unwrap();
    p
}
const AL: &str = include_str!("fixtures/qe_epc_0082/al-elph.inp_lambda.2");
#[test]
fn native_epc_format_and_bounded_failures() {
    let root = temp();
    let path = root.join("elph.inp_lambda.2");
    fs::write(&path, AL).unwrap();
    let s = epc::parse(&path).unwrap();
    assert_eq!(s.w2.len(), 3);
    assert_eq!(s.smearings.len(), 10);
    assert_eq!(s.lambda.len(), 10);
    assert!(s.lambda.iter().all(|v| v.len() == 3));
    for invalid in [
        AL.lines().take(10).collect::<Vec<_>>().join("\n"),
        AL.replacen("lambda(    1)", "lambda(    2)", 1),
        AL.replacen("    10     3", "    10   102", 1),
        AL.replacen("Gaussian Broadening:", "Invalid Broadening:", 1),
    ] {
        fs::write(&path, &invalid).unwrap();
        assert!(epc::parse(&path).is_err(), "{invalid}");
    }
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn tc_mu_roundtrip_and_validation() {
    assert_eq!(
        tc::Settings::decode(&serde_json::json!({}))
            .unwrap()
            .mu_star,
        vec![0.1, 0.13, 0.16]
    );
    let base: Config = toml::from_str(include_str!("fixtures/input.toml")).unwrap();
    assert_eq!(
        tc::Settings::from_config(&base).unwrap().mu_star,
        vec![0.1, 0.13, 0.16]
    );
    let mut value = serde_json::to_value(&base).unwrap();
    let name = base.phonon_stage();
    value["stages"][&name]["tc"] = serde_json::json!({"mu_star":[0.1,0.2]});
    let changed: Config = serde_json::from_value(value).unwrap();
    changed.validate().unwrap();
    let copy: Config = toml::from_str(&changed.to_stage_toml().unwrap()).unwrap();
    assert_eq!(
        tc::Settings::from_config(&copy).unwrap().mu_star,
        vec![0.1, 0.2]
    );
    assert_eq!(
        epwflow::foundation::stages::parameters(&base, epwflow::foundation::stages::Step::Phonon)
            .unwrap(),
        epwflow::foundation::stages::parameters(&copy, epwflow::foundation::stages::Step::Phonon)
            .unwrap()
    );
    for bad in [
        serde_json::json!({"mu_star":[]}),
        serde_json::json!({"mu_star":[0.1,0.1]}),
        serde_json::json!({"mu_star":[-0.1]}),
        serde_json::json!({"mu_star":[0.1],"grid":[2,2,2]}),
    ] {
        assert!(tc::Settings::decode(&bad).is_err());
    }
}

#[test]
fn stage_plot_attempts_saved_epc_even_when_saved_phonon_plot_fails() {
    use epwflow::qe_data::tc::{Data, Row};
    let root = temp();
    let mut cfg: Config = toml::from_str(include_str!("fixtures/input.toml")).unwrap();
    cfg.work_dir = root.join("run");
    cfg.structure = root.join("POSCAR");
    cfg.kpath = None;
    cfg.pseudos = cfg
        .pseudos
        .iter()
        .map(|(element, path)| (element.clone(), root.join(path.file_name().unwrap())))
        .collect();
    fs::write(
        &cfg.structure,
        "MgB2\n1\n1 0 0\n0 1 0\n0 0 1\nMg B\n1 2\nDirect\n0 0 0\n0.33 0.66 0.5\n0.66 0.33 0.5\n",
    )
    .unwrap();
    for path in cfg.pseudos.values() {
        fs::write(path, "fixture pseudo").unwrap();
    }
    cfg.programs.environment_script = None;
    cfg.programs.launcher.clear();
    let programs = &mut cfg.programs;
    for p in [&mut programs.pw, &mut programs.ph, &mut programs.epw] {
        p.path = "/usr/bin/false".into();
        p.args.clear();
    }
    for p in [
        &mut programs.bands,
        &mut programs.dos,
        &mut programs.projwfc,
        &mut programs.q2r,
        &mut programs.matdyn,
        &mut programs.postw90,
        &mut programs.wannier90,
        &mut programs.pw2wannier90,
        &mut programs.lambda,
    ] {
        if let Some(p) = p {
            p.path = "/usr/bin/false".into();
            p.args.clear();
        }
    }
    cfg.layout = Some("numbered".into());
    cfg.plot.formats = vec!["png".into()];
    fs::create_dir_all(cfg.work_dir.join(cfg.phonon_stage())).unwrap();
    epwflow::foundation::layout::initialize(&cfg).unwrap();
    let output = cfg.work_dir.join("results").join(cfg.phonon_stage());
    fs::create_dir_all(&output).unwrap();
    fs::write(output.join("phonon.plot.json"), "invalid saved phonon data").unwrap();
    let rows = [0.02, 0.04]
        .into_iter()
        .map(|s| Row {
            smearing_ry: s,
            lambda: 1.,
            spectral_lambda: 1.,
            omega_log_k: 100.,
            elements: [("Si".into(), 1.)].into(),
            fractions: [("Si".into(), 1.)].into(),
            tc_k: [("0.13".into(), 10.)].into(),
        })
        .collect();
    let data = Data {
        schema_version: 1,
        zero_coupling_noise: vec![],
        mu_star: vec![0.13],
        spectrum_smearing_thz: 0.1,
        spectrum_max_thz: 20.,
        rows,
    };
    store::write(&output.join("qe-epc.plot.json"), &data).unwrap();
    let config = root.join("input.toml");
    fs::write(&config, toml::to_string_pretty(&cfg).unwrap()).unwrap();
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_epw_phonon"))
        .args([
            "-c",
            config.to_str().unwrap(),
            "--stage",
            "phonon",
            "--plot",
        ])
        .output()
        .unwrap();
    assert!(
        !run.status.success(),
        "failed phonon data must still be reported"
    );
    assert!(
        output.join("tc-vs-smearing.png").is_file(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(output.join("lambda-by-element.png").is_file());
    assert!(!cfg
        .work_dir
        .join(cfg.phonon_stage())
        .join("ph.out")
        .exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn lambda_requires_explicit_path_even_when_beside_ph() {
    let root = temp();
    let mut cfg: Config = toml::from_str(include_str!("fixtures/input.toml")).unwrap();
    cfg.programs.ph.path = root.join("ph.x");
    cfg.programs.lambda = None;
    fs::write(
        root.join("lambda.x"),
        "an adjacent file is not configuration",
    )
    .unwrap();
    let error = tc::program(&cfg).unwrap_err().to_string();
    assert!(error.contains("programs.lambda_x"), "{error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[cfg(unix)]
fn lambda_postprocessing_uses_custom_path_and_only_its_own_args() {
    use epwflow::foundation::{config::Program, stages::Step};
    use std::os::unix::fs::PermissionsExt;
    let root = temp();
    let mut cfg: Config = toml::from_str(include_str!("fixtures/input.toml")).unwrap();
    cfg.work_dir = root.join("run");
    cfg.layout = Some("numbered".into());
    cfg.programs.ph.path = root.join("ph directory/ph.x");
    cfg.programs.ph.args = vec!["--ph-only".into()];
    cfg.programs.launcher = vec!["this-mpi-launcher-must-not-run".into()];
    let dir = root.join("custom lambda directory");
    fs::create_dir_all(&dir).unwrap();
    let executable = dir.join("chosen-lambda");
    let record = root.join("lambda-argv.json");
    let fixture = root.join("lambda-io.py");
    fs::write(&fixture, include_str!("fixtures/qe_lambda_io.py")).unwrap();
    fs::write(&executable, format!(
        "#!/usr/bin/python3\nimport json,pathlib,runpy,sys\nassert sys.argv[1:]==['--lambda-only','value with spaces'],sys.argv\npathlib.Path({}).write_text(json.dumps(sys.argv[1:]))\nrunpy.run_path({},run_name='__main__')\n",
        serde_json::to_string(&record).unwrap(),serde_json::to_string(&fixture).unwrap()
    )).unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    cfg.programs.lambda = Some(Program {
        path: executable.clone(),
        args: vec!["--lambda-only".into(), "value with spaces".into()],
    });
    let mut value = serde_json::to_value(&cfg).unwrap();
    value["stages"][cfg.phonon_stage()]["tc"] = serde_json::json!({"mu_star":[0.0]});
    let cfg: Config = serde_json::from_value(value).unwrap();
    let roundtrip: Config = toml::from_str(&toml::to_string_pretty(&cfg).unwrap()).unwrap();
    assert_eq!(tc::program(&roundtrip).unwrap().path, executable);
    epwflow::foundation::layout::initialize(&roundtrip).unwrap();
    let epc_dir = Step::Phonon.directory(&roundtrip).join("elph_dir");
    fs::create_dir_all(&epc_dir).unwrap();
    let input = epc_dir.join("elph.inp_lambda.1");
    fs::write(&input, AL).unwrap();
    let spectrum = epc::parse(&input).unwrap();
    let point = epc::Point {
        global_index: 1,
        local_index: 1,
        q: spectrum.q,
        weight: 1,
        mode_weights: vec![vec![1.]; spectrum.w2.len()],
        spectrum,
        elements: vec!["Al".into()],
        files: [(
            "elph.inp_lambda.1".into(),
            store::hash_file(&input).unwrap(),
        )]
        .into(),
    };
    store::write(
        &epc_dir.join("collection.json"),
        &epc::Collection {
            schema_version: 1,
            input_key: "I/O fixture, not scientific acceptance".into(),
            points: vec![point],
        },
    )
    .unwrap();
    tc::run(&roundtrip).unwrap();
    assert_eq!(
        store::read::<serde_json::Value>(&record).unwrap(),
        serde_json::json!(["--lambda-only", "value with spaces"])
    );
    let group = Step::Phonon.directory(&roundtrip).join("tc/mu0");
    for name in ["lambda.in", "lambda.out", "lambda.dat", "alpha2F.dat"] {
        assert!(group.join(name).is_file(), "{name}");
    }
    assert!(!Step::Phonon.directory(&roundtrip).join("ph.out").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[cfg(unix)]
fn native_lambda_cache_refreshes_path_args_and_input_without_ph_epc() {
    use epwflow::foundation::{config::Program, native_jobs, readable_state as logs, stages::Step};
    use std::os::unix::fs::PermissionsExt;
    struct JobEnv(Option<std::ffi::OsString>);
    impl Drop for JobEnv {
        fn drop(&mut self) {
            match &self.0 {
                Some(v) => std::env::set_var("SLURM_JOB_ID", v),
                None => std::env::remove_var("SLURM_JOB_ID"),
            }
        }
    }
    let _env = JobEnv(std::env::var_os("SLURM_JOB_ID"));
    std::env::set_var("SLURM_JOB_ID", "82");
    let root = temp();
    let mut cfg: Config = toml::from_str(include_str!("fixtures/input.toml")).unwrap();
    cfg.work_dir = root.join("run");
    cfg.layout = Some("numbered".into());
    cfg.kpath = None;
    cfg.programs.environment_script = None;
    cfg.programs.launcher = vec!["PH-or-MPI-must-not-run".into()];
    cfg.programs.ph.path = root.join("PH-must-not-run");
    let fixture = root.join("lambda-io.py");
    fs::write(&fixture, include_str!("fixtures/qe_lambda_io.py")).unwrap();
    let calls = root.join("calls.jsonl");
    let old = root.join("old-lambda");
    let new = root.join("new lambda");
    for (path, name) in [(&old, "old"), (&new, "new")] {
        fs::write(path,format!("#!/usr/bin/python3\nimport json,pathlib,runpy,sys\nwith pathlib.Path({}).open('a') as f:f.write(json.dumps([{},sys.argv[1:]])+'\\n')\nrunpy.run_path({},run_name='__main__')\n",serde_json::to_string(&calls).unwrap(),serde_json::to_string(name).unwrap(),serde_json::to_string(&fixture).unwrap())).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    cfg.programs.lambda = Some(Program {
        path: old,
        args: vec!["old arg".into()],
    });
    let mut value = serde_json::to_value(&cfg).unwrap();
    value["stages"][cfg.phonon_stage()]["tc"] = serde_json::json!({"mu_star":[0.0]});
    let mut cfg: Config = serde_json::from_value(value).unwrap();
    logs::initialize(&cfg).unwrap();
    let stage = Step::Phonon.directory(&cfg);
    let dir = stage.join("elph_dir");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("elph.inp_lambda.1");
    fs::write(&file, AL).unwrap();
    let spectrum = epc::parse(&file).unwrap();
    let mut data = epc::Collection {
        schema_version: 1,
        input_key: "fixture input 1".into(),
        points: vec![epc::Point {
            global_index: 1,
            local_index: 1,
            q: spectrum.q,
            weight: 1,
            mode_weights: vec![vec![1.]; 3],
            spectrum,
            elements: vec!["Al".into()],
            files: [("elph.inp_lambda.1".into(), store::hash_file(&file).unwrap())].into(),
        }],
    };
    store::write(&dir.join("collection.json"), &data).unwrap();
    let run = |cfg: &Config, resume| {
        native_jobs::scoped_allocated(cfg, "same-tc-generation", resume, || tc::run(cfg))
    };
    run(&cfg, true).unwrap();
    cfg.programs.lambda.as_mut().unwrap().path = new;
    run(&cfg, true).unwrap();
    cfg.programs.lambda.as_mut().unwrap().args = vec!["new arg with spaces".into()];
    run(&cfg, true).unwrap();
    data.input_key = "fixture input 2".into();
    store::write(&dir.join("collection.json"), &data).unwrap();
    run(&cfg, true).unwrap();
    run(&cfg, true).unwrap();
    let rows = fs::read_to_string(&calls)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        vec![
            serde_json::json!(["old", ["old arg"]]),
            serde_json::json!(["new", ["old arg"]]),
            serde_json::json!(["new", ["new arg with spaces"]]),
            serde_json::json!(["new", ["new arg with spaces"]])
        ]
    );
    let label = format!(
        "Task · {} / lambda",
        logs::relative(&cfg.work_dir, &stage.join("tc/mu0"))
    );
    cfg.programs.lambda.as_mut().unwrap().args = vec!["changed again".into()];
    for (status, code) in [
        ("running", "scheduler_unknown"),
        ("submission unknown", "scheduler_unknown"),
        ("failed", "execution_failed"),
    ] {
        logs::update(&cfg.work_dir, Step::Phonon, |d| {
            d.set(&label, "Status", status);
            Ok(())
        })
        .unwrap();
        let before = fs::read(stage.join("tc/mu0/lambda.in")).unwrap();
        let error = run(&cfg, false).unwrap_err().to_string();
        assert!(error.contains(code), "{error}");
        assert_eq!(
            logs::read(&cfg.work_dir, Step::Phonon)
                .unwrap()
                .get(&label, "Status"),
            Some(status)
        );
        assert_eq!(fs::read(stage.join("tc/mu0/lambda.in")).unwrap(), before);
    }
    assert!(!stage.join("ph.out").exists());
    assert!(!stage.join("epc-electrons").exists());
    fs::remove_dir_all(root).unwrap();
}
