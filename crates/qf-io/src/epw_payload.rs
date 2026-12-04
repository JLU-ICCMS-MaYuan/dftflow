//! 原生程序交接的中间载荷。只根据路径识别，不访问文件。
use std::path::Path;

pub fn unchecked(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let indexed = |rest: &str| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit());
    let dvscf = name
        .rsplit_once(".dvscf")
        .map(|(_, rest)| rest)
        .or_else(|| name.strip_prefix("dvscf"));
    if dvscf.is_some_and(|rest| rest.is_empty() || indexed(rest) || rest.strip_prefix("_q").is_some_and(indexed)) {
        return true;
    }
    if matches!(path.extension().and_then(|ext| ext.to_str()), Some("epmatwp" | "mmn" | "bvec" | "amn" | "chk" | "ukk"))
        || matches!(name, "epwdata.fmt" | "vmedata.fmt" | "dmedata.fmt" | "wigner.fmt" | "selecq.fmt")
    {
        return true;
    }
    let in_matrix = path.parent().and_then(Path::extension).is_some_and(|ext| ext == "ephmat");
    if in_matrix {
        return matches!(name, "ikmap" | "npool")
            || name.strip_prefix("ephmat").is_some_and(indexed)
            || name.strip_prefix("restart_").and_then(|rest| rest.strip_suffix(".fmt")).is_some_and(indexed);
    }
    name == "restart.fmt" && path.ancestors().any(|p| {
        p.file_name().is_some_and(|n| n == "fine" || n == "7.epw-fine")
    })
}
