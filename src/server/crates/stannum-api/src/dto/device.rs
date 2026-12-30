use serde::Serialize;

pub use stannum_domain::DeviceBinding;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnbindResultDto {
    pub unbind_remaining: u32,
    pub unbind_quota: u32,
}
