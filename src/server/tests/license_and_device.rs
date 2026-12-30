mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;
use stannum_infra::ServerConfig;

#[tokio::test]
async fn license_lifecycle_and_device_unbind_quota() {
    let gw = common::start_test_gateway(ServerConfig::default()).await;
    let router = common::app_router(&gw);
    let super_tok = common::login_as(&router, "HuMoLix", "123456").await;

    // Generate 1 license
    let (s, gen) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/admin/licenses",
        Some(&super_tok),
        Some(json!({
            "count": 1,
            "durationDays": 60,
            "quotaGb": 100,
            "speedLimitEnabled": true,
            "speedLimitMbps": 80
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let code = gen["data"][0]["code"].as_str().unwrap().to_string();

    // Register consumes license
    let (s, _) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "username": "newbie",
            "password": "Password1",
            "activationCode": code
        })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);

    // Revoke & delete unused license
    let (s, _) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/admin/licenses/KEY-7A2E-91BC-4F0D/revoke",
        Some(&super_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = common::json_request(
        &router,
        Method::DELETE,
        "/api/v1/admin/licenses/KEY-7A2E-91BC-4F0D",
        Some(&super_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // Regular user gets 1 unbind per month
    let demo_tok = common::login_as(&router, "demo", "123456").await;
    let (s, unbind) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/devices/unbind",
        Some(&demo_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(unbind["data"]["unbindRemaining"], 0);

    let (s, _) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/devices/unbind",
        Some(&demo_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::PAYMENT_REQUIRED);

    gw.shutdown().await;
}
