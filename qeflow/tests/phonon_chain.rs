//! 跨进程测试真实 CLI、脚本及提交协议；外部 QE/Slurm 使用本地替身。
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
struct Work(PathBuf);
impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn setup(mode: &str) -> Work {
    let dir = std::env::temp_dir().join(format!(
        "chain-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("bin")).unwrap();
    fs::create_dir_all(dir.join("pp")).unwrap();
    fs::write(dir.join("pp/Si.UPF"), "pseudo").unwrap();
    fs::write(
        dir.join("POSCAR"),
        "Si\n1\n3 0 0\n0 3 0\n0 0 3\nSi\n1\nDirect\n0 0 0\n",
    )
    .unwrap();
    fs::create_dir_all(dir.join("calc")).unwrap();
    fs::write(dir.join("calc/KPATH.in"), "0 0 0 G\n0.5 0 0 X\n").unwrap();
    let helper = r#"#!/usr/bin/env python3
import json,os,sys,re
from pathlib import Path
root=Path(os.environ['CHAIN_TESTROOT']);name=Path(sys.argv[0]).name
calls=root/'calls';calls.open('a').write(name+' '+str(Path.cwd())+' '+' '.join(sys.argv[1:])+'\n')
if name=='sbatch':
 n=int((root/'counter').read_text())+1 if (root/'counter').exists() else 101
 (root/'counter').write_text(str(n))
 if os.environ.get('FAIL_SUBMIT')==str(n): sys.exit(2)
 if os.environ.get('BAD_ID'): print('not a job');sys.exit(0)
 jobs=json.loads((root/'states').read_text()) if (root/'states').exists() else {}
 jobs[str(n)]='PENDING';(root/'states').write_text(json.dumps(jobs));print(n);sys.exit(0)
if name in ('squeue','sacct'):
 if os.environ.get('FAIL_QUERY'): sys.exit(2)
 jobs=json.loads((root/'states').read_text());j=sys.argv[sys.argv.index('-j')+1]
 print(jobs.get(j,'COMPLETED'));sys.exit(0)
s=sys.stdin.read()
if name in ('pw.x','ph.x'):
 match=re.search(r"outdir\s*=\s*['\"]([^'\"]+)['\"]",s)
 assert match, 'missing outdir in QE input'
 save_root=Path(match.group(1))
if name=='pw.x':
 p=save_root/'Si.save';p.mkdir(parents=True,exist_ok=True)
 (p/'data-file-schema.xml').write_text('<root><b1>1 0.577350269 0</b1><b2>0 1.154700538 0</b2><b3>0 0 1</b3><rotation>1 0 0 0 1 0 0 0 1</rotation></root>')
 (p/'charge-density.dat').write_text('density');(p/'wfc1.dat').write_text('wavefunction')
 print('convergence has been achieved\nJOB DONE.');sys.exit(0)
if name=='ph.x':
 assert (save_root/'Si.save/wfc1.dat').is_file(), 'missing SCF wavefunction'
 if 'only_init = .true.' in s:
  Path('Si.dyn0').write_text('2 2 1\n2\n0 0 0\n0.5 0.2886751345 0\n')
 else:
  if os.environ.get('FAIL_Q')==Path.cwd().name: print('error in routine mock');sys.exit(2)
  idx=int(re.search(r'start_q\s*=\s*(\d+)',s).group(1)) if 'start_q' in s else 1
  cart='0 0 0' if Path.cwd().name=='q0001' else '0.5 0.2886751345 0'
  dest=Path('Si.dyn'+str(idx)) if 'ldisp = .true.' in s else Path('Si.dyn')
  dest.write_text('q = ( '+cart+' )\nfreq ( 1) = 1 [THz] = 33 [cm-1]\n')
  p=save_root/'_ph0/Si.phsave';p.mkdir(parents=True,exist_ok=True);(p/('patterns.'+str(idx)+'.xml')).write_text('patterns')
 print('JOB DONE.');sys.exit(0)
if name=='q2r.x':Path('Si.fc').write_text('forceconstants')
if name=='matdyn.x':
 if 'fldos' in s:Path('Si.phdos.dat').write_text('0 0.1 0.1\n1 0.2 0.2\n2 0.1 0.1\n')
 else:Path('Si.phband.freq').write_text('&plot nbnd=3, nks=3 /\n0 0 0\n0 1 2\n0.25 0 0\n0.5 1.5 2.5\n0.5 0 0\n1 2 3\n')
print('JOB DONE.')
"#;
    for name in [
        "pw.x", "ph.x", "q2r.x", "matdyn.x", "sbatch", "squeue", "sacct",
    ] {
        let p = dir.join("bin").join(name);
        fs::write(&p, helper).unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::write(dir.join("input.toml"),format!("pp_dir='{}'\n[qe]\nexecutable_path='{}'\nlattice_mode='cell_parameters'\n[qe_phonon]\nwork_dir='{}'\nprefix='Si'\n[qe_phonon.scf]\noutdir='./out'\nkpoints=[2,2,1]\necutwfc=40\n[qe_phonon.ph]\nqpoints=[2,2,1]\n[qe_phonon.phband]\nkpath_points=2\n[qe_phonon.phdos]\nqpoints=[2,2,2]\n",dir.join("pp").display(),dir.join("bin").display(),dir.join("calc").display())).unwrap();
    fs::write(dir.join("mode"), mode).unwrap();
    Work(dir)
}
fn command(w: &Work) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_qeflow"));
    c.env("CHAIN_TESTROOT", &w.0)
        .env(
            "PATH",
            format!(
                "{}:{}",
                w.0.join("bin").display(),
                std::env::var("PATH").unwrap()
            ),
        )
        .env_remove("SLURM_JOB_ID")
        .current_dir("/");
    c
}
fn cli(w: &Work, more: &[&str], env: &[(&str, &str)]) -> Output {
    let mode = fs::read_to_string(w.0.join("mode")).unwrap();
    let mut c = command(w);
    c.args([
        format!("qe-phonon-split-{mode}"),
        "-c".into(),
        w.0.join("input.toml").to_string_lossy().into_owned(),
        "-i".into(),
        w.0.join("POSCAR").to_string_lossy().into_owned(),
    ])
    .args(more);
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}
fn ok(o: Output) {
    assert!(
        o.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}
fn pre(w: &Work, env: &[(&str, &str)]) -> Output {
    let mut c = command(w);
    c.args([
        "qe-phonon-chain-stage",
        "-c",
        w.0.join("input.toml").to_str().unwrap(),
        "-i",
        w.0.join("POSCAR").to_str().unwrap(),
        "--mode",
        &fs::read_to_string(w.0.join("mode")).unwrap(),
        "--stage",
        "pre",
    ])
    .env("SLURM_JOB_ID", "101");
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}
#[test]
fn single_submission_fanout_dependencies_and_duplicate_guard() {
    let w = setup("index");
    ok(cli(&w, &["-s"], &[]));
    ok(pre(&w, &[]));
    ok(cli(&w, &["-s"], &[]));
    let calls = fs::read_to_string(w.0.join("calls")).unwrap();
    assert_eq!(calls.lines().filter(|l| l.starts_with("pw.x")).count(), 1);
    assert_eq!(calls.lines().filter(|l| l.starts_with("sbatch")).count(), 4);
    assert!(calls.contains("--dependency=afterok:101:102:103"));
    let left = w.0.join("calc/q0001/out/Si.save/wfc1.dat");
    fs::write(&left, "changed").unwrap();
    assert_eq!(
        fs::read_to_string(w.0.join("calc/q0002/out/Si.save/wfc1.dat")).unwrap(),
        "wavefunction"
    );
    assert!(!w.0.join("calc/q0001/scf.in").exists());
    assert!(fs::read_to_string(w.0.join("calc/q0002/split_ph.in"))
        .unwrap()
        .contains("start_q = 2"));
}
#[test]
fn local_coords_finishes_and_uses_cartesian_q() {
    let w = setup("coords");
    ok(cli(&w, &["-r"], &[]));
    let ph = fs::read_to_string(w.0.join("calc/q0002/split_ph.in")).unwrap();
    assert!(ph.contains("2.886751345000000E-1") || ph.contains("2.886751345000000e-1"));
    assert!(w.0.join("calc/chain_complete.json").exists());
    assert!(w.0.join("calc/phband/phonon_band.svg").exists());
    let before = fs::read_to_string(w.0.join("calls")).unwrap();
    ok(cli(&w, &["-r"], &[]));
    assert_eq!(before, fs::read_to_string(w.0.join("calls")).unwrap());
}
#[test]
fn failed_q_blocks_all_postprocessing() {
    let w = setup("index");
    assert!(!cli(&w, &["-r"], &[("FAIL_Q", "q0002")]).status.success());
    let calls = fs::read_to_string(w.0.join("calls")).unwrap();
    assert!(!calls.lines().any(|l| l.starts_with("q2r.x")));
    assert!(!w.0.join("calc/chain_complete.json").exists());
    ok(cli(&w, &["-r"], &[]));
    assert_eq!(
        fs::read_to_string(w.0.join("calls"))
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("pw.x"))
            .count(),
        1
    );
}
#[test]
fn partial_submit_is_recorded_and_invalid_id_is_rejected() {
    let w = setup("coords");
    ok(cli(&w, &["-s"], &[]));
    assert!(!pre(&w, &[("FAIL_SUBMIT", "103")]).status.success());
    let j: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(w.0.join("calc/chain_jobs.json")).unwrap())
            .unwrap();
    assert_eq!(j["q:q0001"], "102");
    assert!(j.get("post").is_none());
    assert!(!cli(&w, &["-s"], &[("FAIL_QUERY", "1")]).status.success());
    fs::write(w.0.join("states"), r#"{"101":"FAILED","102":"CANCELLED"}"#).unwrap();
    ok(cli(&w, &["-s"], &[]));
    ok(pre(&w, &[]));
    let j: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(w.0.join("calc/chain_jobs.json")).unwrap())
            .unwrap();
    assert!(j.get("post").is_some());
    assert_eq!(
        fs::read_to_string(w.0.join("calls"))
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("pw.x"))
            .count(),
        1
    );
    let w2 = setup("index");
    assert!(!cli(&w2, &["-s"], &[("BAD_ID", "1")]).status.success());
}

#[test]
fn changed_inputs_reject_stale_results_and_old_scf_dirs_are_recognized() {
    let w = setup("index");
    ok(cli(&w, &[], &[]));
    let path = w.0.join("input.toml");
    let old = fs::read_to_string(&path).unwrap();
    fs::write(&path, old.replace("ecutwfc=40", "ecutwfc=50")).unwrap();
    assert!(!cli(&w, &["-s"], &[]).status.success());
    let legacy = w.0.join("legacy");
    fs::create_dir_all(legacy.join("01")).unwrap();
    fs::write(
        legacy.join("q_index_map.json"),
        r#"{"qpoints":[{"directory":"01","index":1}]}"#,
    )
    .unwrap();
    fs::write(legacy.join("01/scf.out"), "JOB DONE.").unwrap();
    fs::write(legacy.join("01/split_ph.out"), "JOB DONE.").unwrap();
    let state = qf_state::refresh_split_task_status(&legacy).unwrap();
    assert_eq!(state["01"], qf_state::TaskState::Finished);
}

#[test]
fn default_tmp_runs_both_modes_and_standalone_merge() {
    for mode in ["index", "coords"] {
        let w = setup(mode);
        let path = w.0.join("input.toml");
        let config = fs::read_to_string(&path).unwrap().replace("outdir='./out'\n", "");
        fs::write(&path, config).unwrap();
        ok(cli(&w, &["-r"], &[]));
        for input in ["scf.in", "ph_init.in", "q0001/split_ph.in", "q0002/split_ph.in"] {
            assert!(fs::read_to_string(w.0.join("calc").join(input)).unwrap()
                .contains("outdir = './tmp'"), "{mode}: {input}");
        }
        for dir in ["tmp", "q0001/tmp", "q0002/tmp"] {
            assert!(w.0.join("calc").join(dir).join("Si.save/wfc1.dat").exists());
        }
        assert!(!w.0.join("calc/out").exists());
        assert!(w.0.join("calc/chain_complete.json").exists());
        let calls = fs::read_to_string(w.0.join("calls")).unwrap();
        assert_eq!(calls.lines().filter(|l| l.starts_with("pw.x")).count(), 1);
        let phsave = w.0.join("calc/tmp/_ph0/Si.phsave");
        for i in [1, 2] {
            assert!(phsave.join(format!("patterns.{i}.xml")).exists());
        }
        // Exercise the public merge CLI's own default-path resolution.
        fs::remove_dir_all(&phsave).unwrap();
        ok(command(&w).args(["qe-merge", "-c"]).arg(&path).output().unwrap());
        for i in [1, 2] {
            assert!(phsave.join(format!("patterns.{i}.xml")).exists());
        }
    }
}

#[test]
fn both_split_modes_report_concise_preparation_submission_and_failure() {
    for mode in ["index", "coords"] {
        let w = setup(mode);
        let prepared = cli(&w, &[], &[]);
        assert!(prepared.status.success());
        let text = String::from_utf8(prepared.stdout).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.starts_with("phonon process input and script prepared:"));
        let failed = cli(&w, &["-s"], &[("FAIL_SUBMIT", "101")]);
        assert!(!failed.status.success());
        assert!(failed.stdout.is_empty());
        assert!(!failed.stderr.is_empty());
        let submitted = cli(&w, &["-s"], &[]);
        assert!(submitted.status.success(), "{}", String::from_utf8_lossy(&submitted.stderr));
        assert_eq!(String::from_utf8(submitted.stdout).unwrap(), "Pre-commissioned 102;Follow-up calculations and drawings will automatically be arranged\n");
    }
}

#[test]
fn submitted_scripts_use_frozen_config_and_original_structure_after_external_edits() {
    for mode in ["index", "coords"] {
        let w=setup(mode);
        ok(cli(&w,&["-s"],&[]));
        let snapshot=w.0.join("calc/input-init.toml");
        let frozen=fs::read_to_string(&snapshot).unwrap();
        assert_eq!(fs::read(w.0.join("POSCAR")).unwrap(),fs::read(w.0.join("calc/POSCAR-init")).unwrap());
        fs::write(w.0.join("input.toml"),"[qe_phonon]\nwork_dir='unrelated'\n").unwrap();
        fs::write(w.0.join("POSCAR"),"invalid external structure").unwrap();
        let script=w.0.join("calc/submit_pre_and_split_stage.sh");
        assert!(fs::read_to_string(&script).unwrap().contains("input-init.toml"));
        ok(command(&w).arg("--help").output().unwrap());
        ok(Command::new("bash").arg(&script).env("CHAIN_TESTROOT",&w.0).env("SLURM_JOB_ID","101").env("PATH",format!("{}:{}",w.0.join("bin").display(),std::env::var("PATH").unwrap())).output().unwrap());
        let mut children = Vec::new();
        for q in ["q0001","q0002"] {
            let script=w.0.join(format!("calc/{q}/run_split.sh"));
            children.push(Command::new("bash").arg(script).env("CHAIN_TESTROOT",&w.0).env("PATH",format!("{}:{}",w.0.join("bin").display(),std::env::var("PATH").unwrap())).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap());
        }
        for child in children { ok(child.wait_with_output().unwrap()); }
        ok(Command::new("bash").arg(w.0.join("calc/submit_merge_and_process_phonon.sh")).env("CHAIN_TESTROOT",&w.0).env("PATH",format!("{}:{}",w.0.join("bin").display(),std::env::var("PATH").unwrap())).output().unwrap());
        assert!(w.0.join("calc/chain_complete.json").exists());
        assert_eq!(fs::read_to_string(&snapshot).unwrap(),frozen);
        fs::remove_file(w.0.join("input.toml")).unwrap();
        fs::write(w.0.join("calc/POSCAR"),"tampered internal structure").unwrap();
        ok(command(&w).args([format!("qe-phonon-split-{mode}"),"-c".into(),snapshot.to_string_lossy().into_owned(),"-r".into()]).output().unwrap());
        assert_eq!(fs::read(w.0.join("calc/POSCAR")).unwrap(),fs::read(w.0.join("calc/POSCAR-init")).unwrap());
        let wrong_mode=if mode=="coords" {"index"} else {"coords"};
        let wrong=command(&w).args(["qe-phonon-chain-stage","-c",snapshot.to_str().unwrap(),"--mode",wrong_mode,"--stage","post"]).output().unwrap();
        assert!(!wrong.status.success());
        assert!(String::from_utf8_lossy(&wrong.stderr).contains("Quick-separated splits are different from the current pattern"));
        fs::write(&snapshot,frozen.replace("ecutwfc = 40","ecutwfc = 90")).unwrap();
        let bad=command(&w).args(["qe-phonon-chain-stage","-c",snapshot.to_str().unwrap(),"--mode",mode,"--stage","post"]).output().unwrap();
        assert!(!bad.status.success());
        assert!(String::from_utf8_lossy(&bad.stderr).contains("Input snapshot changed"));
    }
}


#[test]
fn legacy_layout_blocks_preparation_but_state_discovery_reads_both_names() {
    for mode in ["index", "coords"] {
        let w = setup(mode);
        fs::create_dir_all(w.0.join("calc/01")).unwrap();
        fs::write(w.0.join("calc/01/sentinel"), "keep").unwrap();
        let out = cli(&w, &["-r"], &[]);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("normalize split-q"));
        assert!(!w.0.join("calc/q0001").exists());
        assert!(!w.0.join("calc/chain_inputs.json").exists());
        assert_eq!(fs::read_to_string(w.0.join("calc/01/sentinel")).unwrap(), "keep");
        // No map: discovery must recognize both historical and new real directories.
        for name in ["01", "q0002"] {
            fs::create_dir_all(w.0.join("calc").join(name)).unwrap();
            fs::write(w.0.join("calc").join(name).join("split_ph.out"), "JOB DONE.").unwrap();
        }
        let states = qf_state::refresh_split_task_status(&w.0.join("calc")).unwrap();
        assert!(states.contains_key("01"));
        assert!(states.contains_key("q0002"));
    }
}
