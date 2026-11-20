//! 第九步：固定电子 k 的直接/插值矩阵元与独立密 k 嵌套。
pub mod collect;
pub mod inputs;
pub mod parse;
pub mod plot;
pub mod request;
pub(crate) mod scheduler;

pub const STAGE: &str = "9.epw-path-coupling";
pub const BRANCHES: [&str; 3] = ["epw-g", "qe-g", "epw-nesting"];

pub fn configured(cfg: &crate::foundation::config::Config) -> bool {
    cfg.native_value::<serde_json::Value>(&[STAGE]).is_ok()
}
