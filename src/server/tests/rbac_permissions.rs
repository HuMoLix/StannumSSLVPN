mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn rbac_enforces_hierarchy_single_super_and_audit_redaction() {
    let gw = common::start_test_gateway(common::test_server_config()).await;
    let router = common::app_router(&gw);

    // Regular user forbidden on admin endpoints
    let demo_tok = common::login_as(&router, &gw.api_enc_pubkey, "demo", "123456").await;
    let (s, err_body) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::GET,
        "/api/v1/admin/users",
        Some(&demo_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(err_body["status"], "error");
    assert_eq!(err_body["code"], 403);
    assert_eq!(err_body["errorCode"], "FORBIDDEN");

    let super_tok = common::login_as(&router, &gw.api_enc_pubkey, "HuMoLix", "123456").await;
    let admin_tok = common::login_as(&router, &gw.api_enc_pubkey, "admin", "123456").await;

    // Normal admin cannot promote to admin or demote super admin
    let (s, _) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::PUT,
        "/api/v1/admin/users/demo",
        Some(&admin_tok),
        Some(json!({ "role": "管理员" })),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Single super admin cannot be demoted
    let (s, _) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::PUT,
        "/api/v1/admin/users/HuMoLix",
        Some(&super_tok),
        Some(json!({ "role": "管理员", "daysRemaining": 30 })),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Super admin password reset never leaks plaintext into audit logs
    let secret = "SuperSecretPwd99";
    let (s, _) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::PUT,
        "/api/v1/admin/users/demo",
        Some(&super_tok),
        Some(json!({
            "role": "VIP",
            "daysRemaining": 90,
            "newPassword": secret
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    let (s, logs) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::GET,
        "/api/v1/admin/audit-logs",
        Some(&super_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(!logs.to_string().contains(secret));

    gw.shutdown().await;
}
