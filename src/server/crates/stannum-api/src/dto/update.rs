use serde::Deserialize;
pub use stannum_domain::ReleaseCheckInfo;
pub use stannum_protocol::{ForceUpdateReason, UpdateCheckResponse};

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckQuery {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub protocol_version: Option<u8>,
}

pub fn update_check_from(info: ReleaseCheckInfo) -> UpdateCheckResponse {
    UpdateCheckResponse {
        has_update: info.has_update,
        current_version: info.current_version,
        latest_version: info.latest_version,
        min_client_version: info.min_client_version,
        protocol_version: info.protocol_version,
        force_update: info.force_update,
        force_update_reason: info
            .force_update_reason
            .as_deref()
            .and_then(ForceUpdateReason::from_code),
        message: info.message,
    }
}
