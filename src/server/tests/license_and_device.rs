mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn license_lifecycle_and_device_unbind_quota() {
    let gw = common::start_test_gateway(common::test_server_config()).await;
    let router = common::app_router(&gw);
    let super_tok = common::login_as(&router, &gw.api_enc_pubkey, "HuMoLix", "123456").await;

    // Generate 2 real licenses (1 to consume, 1 to revoke & delete)
    let (s, gen) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/admin/licenses",
        Some(&super_tok),
        Some(json!({
            "count": 2,
            "durationDays": 60,
            "quotaGb": 100
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let code_use = gen["data"][0]["code"].as_str().unwrap().to_string();
    let code_revoke = gen["data"][1]["code"].as_str().unwrap().to_string();

    // Register consumes license and immediately binds device A
    let (s, reg_body) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "username": "newbie",
            "password": "Password1",
            "activationCode": code_use,
            "deviceHash": "DEV-NEWBIE-1",
            "deviceName": "Newbie-Laptop"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(reg_body["data"]["role"], "普通用户");
    assert_eq!(reg_body["data"]["boundDeviceCount"], 1);
    assert_eq!(reg_body["data"]["maxDeviceCount"], 1);
    assert_eq!(reg_body["data"]["speedLimitMbs"], 10);

    // Ordinary user device cap (1/1): second device must be rejected on login
    let (s, cap_err) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": "newbie",
            "password": "Password1",
            "machineId": "DEV-NEWBIE-2",
            "deviceName": "Newbie-Phone"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN, "ordinary user cap should reject 2nd device: {cap_err}");

    // Promote newbie -> VIP (max 3 devices, 30 MB/s default) and login from device 2 -> allowed
    let (s, edited_vip) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::PUT,
        "/api/v1/admin/users/newbie",
        Some(&super_tok),
        Some(json!({ "role": "VIP", "daysRemaining": 60 })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(edited_vip["data"]["maxDeviceCount"], 3);
    assert_eq!(edited_vip["data"]["speedLimitMbs"], 30);

    let (s, _) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": "newbie",
            "password": "Password1",
            "machineId": "DEV-NEWBIE-2",
            "deviceName": "Newbie-Phone"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // Manual speed override > role default (override=80, then 0=Unlimited, then -1=follow role default)
    let (s, ov1) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::PUT,
        "/api/v1/admin/users/newbie",
        Some(&super_tok),
        Some(json!({ "role": "VIP", "speedLimitOverrideMbs": 80 })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(ov1["data"]["speedLimitMbs"], 80);
    assert_eq!(ov1["data"]["speedLimitOverrideMbs"], 80);

    let (s, ov0) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::PUT,
        "/api/v1/admin/users/newbie",
        Some(&super_tok),
        Some(json!({ "role": "VIP", "speedLimitOverrideMbs": 0 })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(ov0["data"]["speedLimitMbs"].is_null());

    // Admin detail view shows bound devices and redeemed licenses
    let (s, detail) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::GET,
        "/api/v1/admin/users/newbie/detail",
        Some(&super_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(detail["data"]["devices"].as_array().unwrap().len(), 2);
    assert_eq!(detail["data"]["licenses"].as_array().unwrap().len(), 1);

    // Ban device 2 -> login rejected
    let (s, _) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/admin/users/newbie/devices/DEV-NEWBIE-2/toggle-ban",
        Some(&super_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": "newbie",
            "password": "Password1",
            "machineId": "DEV-NEWBIE-2"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Lower days to 10 then revoke the 60-day license -> negative balance allowed (-50 days)
    let _ = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::PUT,
        "/api/v1/admin/users/newbie",
        Some(&super_tok),
        Some(json!({ "role": "VIP", "daysRemaining": 10 })),
    )
    .await;
    let revoke_user_lic = format!("/api/v1/admin/users/newbie/licenses/{code_use}/revoke");
    let (s, rev_res) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        &revoke_user_lic,
        Some(&super_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "revoke user license failed: {rev_res}");
    assert_eq!(rev_res["data"]["user"]["daysRemaining"], -50);
    assert_eq!(rev_res["data"]["license"]["status"], "revoked");

    // Reset duration + traffic + devices independently
    let (s, reset_res) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/admin/users/newbie/reset",
        Some(&super_tok),
        Some(json!({
            "resetTraffic": true,
            "resetDuration": true,
            "resetDevices": true
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(reset_res["data"]["daysRemaining"], 0);
    assert_eq!(reset_res["data"]["remainingBytes"], 0);
    assert_eq!(reset_res["data"]["boundDeviceCount"], 0);

    // Traffic analytics endpoint supports 1m / 24h / 1y and returns structured points + topClients
    gw.state.db.record_traffic_delta_sync(
        (stannum_domain::now_unix_secs() / 5) * 5,
        "newbie",
        "DEV-NEWBIE-1",
        2048,
        1024,
    );
    for range in ["1m", "24h", "1y"] {
        let uri = format!("/api/v1/admin/gateways/traffic?range={range}");
        let (s, analytics) = common::json_request(
            &router,
            &gw.api_enc_pubkey,
            Method::GET,
            &uri,
            Some(&super_tok),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "traffic analytics failed for {range}: {analytics}");
        assert_eq!(analytics["data"]["range"], range);
        assert!(!analytics["data"]["points"].as_array().unwrap().is_empty());
        assert_eq!(analytics["data"]["topClients"][0]["username"], "newbie");
    }

    // Revoke & delete unused license
    let revoke_path = format!("/api/v1/admin/licenses/{code_revoke}/revoke");
    let (s, _) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        &revoke_path,
        Some(&super_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let delete_path = format!("/api/v1/admin/licenses/{code_revoke}");
    let (s, _) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::DELETE,
        &delete_path,
        Some(&super_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // Regular user gets 1 unbind per month
    let demo_tok = common::login_as(&router, &gw.api_enc_pubkey, "demo", "123456").await;
    let (s, unbind) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/devices/unbind",
        Some(&demo_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(unbind["data"]["unbindRemaining"], 0);

    let (s, err_body) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/devices/unbind",
        Some(&demo_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::PAYMENT_REQUIRED);
    assert_eq!(err_body["status"], "error");
    assert_eq!(err_body["code"], 402);
    assert_eq!(err_body["errorCode"], "QUOTA_EXCEEDED");
    assert!(err_body["timestamp"].as_u64().unwrap() > 1_000_000_000_000);

    gw.shutdown().await;
}
