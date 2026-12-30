use serde::Deserialize;

pub use stannum_domain::ReleaseCheckInfo;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckQuery {
    #[serde(default)]
    pub version: String,
}
