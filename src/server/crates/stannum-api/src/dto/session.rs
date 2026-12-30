use serde::Serialize;

pub use stannum_domain::{SessionRecord, SessionStatus};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KickResultDto {
    pub target: String,
    pub kicked: usize,
}
