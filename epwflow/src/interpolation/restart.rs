//! EPW 5.9 的粗网格重启角色；按目标源码 io.f90 的记录布局核验。
use crate::foundation::store;
use anyhow::{ensure, Context, Result};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

pub const FORMAT: &str = "epw5.9-coarse-le-c16";

fn numbers(text: &str) -> Result<Vec<f64>> {
    text.replace(['(', ')', ','], " ")
        .split_whitespace()
        .map(|s| {
            let n: f64 = s.replace(['d', 'D'], "e").parse()?;
            ensure!(n.is_finite(), "data_invalid: coarse grid data is not finite");
            Ok(n)
        })
        .collect()
}

/// EPW 主程序即使 epwread=true 也先调用 loadbm；必须交付原 .ukk 能带流形。
pub fn manifold_mapping(path: &Path) -> Result<(usize, Vec<usize>)> {
    let mut rows = BufReader::new(fs::File::open(path)?).lines();
    let first = rows.next().context("data_invalid: Missing ukk Header")??;
    let header = first.split_whitespace().map(str::parse::<usize>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    ensure!(header.len() == 2 && header[0] > 0, "data_invalid: ukk Header Invalid");
    let kept = rows.take(header[0]).map(|line| Ok(line?.trim().parse::<usize>()?))
        .collect::<Result<Vec<_>>>()?;
    ensure!(kept.len() == header[0], "data_invalid: ukk Band Mapping Missing");
    Ok((header[1], kept))
}

pub fn files(
    dir: &Path,
    out: &Path,
    prefix: &str,
    nwann: usize,
    modes: usize,
) -> Result<Vec<(String, PathBuf)>> {
    let (_, kept) = manifold_mapping(&dir.join(format!("{prefix}.ukk")))?;
    ensure!(kept.len() >= nwann && kept[0] > 0 && kept.windows(2).all(|w| w[0] < w[1]),
        "data_invalid: ukk band mapping is incompatible with the coarse grid");
    let mut lines = BufReader::new(fs::File::open(dir.join("epwdata.fmt"))?).lines();
    let ef = numbers(&lines.next().context("data_invalid: Missing coarse grid Fermi level")??)?;
    ensure!(ef.len() == 1, "data_invalid: coarse grid Fermi dimension error");
    let header = lines.next().context("data_invalid: Missing coarse grid dimensions")??
        .split_whitespace().map(str::parse::<usize>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    ensure!(
        header.len() == 5 && header.iter().all(|n| *n > 0)
            && header[0] == nwann && header[2] == modes,
        "input_conflict: coarse Grid Wannier /Mode dimensions do not match"
    );
    let crystal = BufReader::new(fs::File::open(dir.join("crystal.fmt"))?);
    let dims = crystal.lines().take(2).map(|s| Ok(s?.trim().parse::<usize>()?))
        .collect::<Result<Vec<_>>>()?;
    ensure!(dims == [modes / 3, modes], "data_invalid: crystal.fmt Atoms/Models do not match");
    let matrix = out.join(format!("{prefix}.epmatwp"));
    let mut result = vec![("coarse_epmatwp".into(), matrix),
        ("coarse_ukk".into(), dir.join(format!("{prefix}.ukk")))];
    for name in [
        "epwdata.fmt",
        "crystal.fmt",
        "wigner.fmt",
        "vmedata.fmt",
        "dmedata.fmt",
    ] {
        // EPW 6.1 重启会读取 WS 数据；已有文件须与模型一起交付，旧版缺省仍保留。
        if dir.join(name).is_file() || matches!(name,"epwdata.fmt"|"crystal.fmt") {
            result.push((format!("coarse_{}", name.trim_end_matches(".fmt")),dir.join(name)));
        }
    }
    Ok(result)
}

/// 每个展宽交接同一模型，独立保留运行目录。
pub fn stage(
    dir: &Path,
    out: &Path,
    prefix: &str,
    nwann: usize,
    modes: usize,
    target: &Path,
) -> Result<()> {
    let sources = files(dir, out, prefix, nwann, modes)?;
    ensure!(
        crate::foundation::native_jobs::empty_execution_directory(target)?,
        "input_conflict: A fine grid target exists. Stay on site"
    );
    if target.ancestors().any(crate::foundation::layout::enabled) {
        fs::create_dir_all(target.join("out"))?;
        let paths=sources.iter().map(|(_,p)|p.clone()).collect::<Vec<_>>();
        for (_,src) in sources {
            let dst=if src.parent()==Some(out) {target.join("out").join(src.file_name().unwrap())}else{target.join(src.file_name().unwrap())};
            crate::foundation::reuse_files::link(&src,&dst)?;
        }
        let root=target.ancestors().find(|p|crate::foundation::layout::enabled(p)).unwrap();
        crate::foundation::reuse_files::report(root,paths);
        return Ok(());
    }
    fs::create_dir_all(target.join("out"))?;
    for (_, src) in sources {
        let identity = store::Identity::capture(&src)?;
        let dst = if src.parent() == Some(out) {
            target.join("out").join(src.file_name().unwrap())
        } else {
            target.join(src.file_name().unwrap())
        };
        if target.ancestors().any(crate::foundation::layout::enabled) {crate::foundation::workspace_data::link(&src,&dst)?;}
        else {fs::copy(&src,&dst)?;}
        if !qf_io::epw_payload::unchecked(&src) {
            identity.verify()?;
            ensure!(store::hash_file(&dst)? == identity.sha256,
                "input_conflict: coarse Grid Copy Identity Change");
        }
    }
    Ok(())
}
