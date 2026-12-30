use crate::models::{
    AdminLicenseStatus, EditUserRequest, GenerateLicensesRequest, RegisterRequest, ROLE_ADMIN,
    ROLE_SUPER_ADMIN, ROLE_USER, ROLE_VIP,
};
use crate::state::{CoreState, MOCK_DEFAULT_PASSWORD, MOCK_SERVER_ADDRESS};

use super::{login_request, valid_login};

#[test]
fn admin_rbac_licenses_and_users_flow() {
    let mut s = CoreState::default();
    // Regular user and VIP denied admin snapshot
    let _ = s
        .login(login_request("demo", MOCK_DEFAULT_PASSWORD))
        .unwrap();
    assert!(s.admin_snapshot().is_err());

    // Banned user cannot login
    let banned_login = s.login(login_request("zhangsan", MOCK_DEFAULT_PASSWORD));
    assert!(banned_login.is_err());

    // Super admin allowed
    let _ = s.login(valid_login()).unwrap();
    let snap = s.admin_snapshot().unwrap();
    assert_eq!(snap.operator_role, ROLE_SUPER_ADMIN);
    let initial_lics = snap.licenses.len();

    // Generate 1 license with speed limit and verify register consumes it
    let after_gen = s
        .admin_generate_licenses(GenerateLicensesRequest {
            count: 1,
            duration_days: 60,
            quota_gb: 100,
            speed_limit_enabled: true,
            speed_limit_mbps: Some(80),
        })
        .unwrap();
    assert_eq!(after_gen.licenses.len(), initial_lics + 1);
    let new_code = after_gen.licenses[0].code.clone();
    assert_eq!(after_gen.licenses[0].status, AdminLicenseStatus::Unused);
    assert!(after_gen.licenses[0].speed_limit_enabled);
    assert_eq!(after_gen.licenses[0].speed_limit_mbps, Some(80));

    let _ = s
        .register(RegisterRequest {
            server: MOCK_SERVER_ADDRESS.to_string(),
            account: "bob".to_string(),
            activation_code: new_code.clone(),
            agreed_terms: true,
        })
        .unwrap();
    let after_reg = s.admin_snapshot().unwrap();
    let consumed = after_reg
        .licenses
        .iter()
        .find(|l| l.code == new_code)
        .unwrap();
    assert_eq!(consumed.status, AdminLicenseStatus::Used);
    assert_eq!(consumed.used_by.as_deref(), Some("bob"));

    // Register extra user to test max 3 admins limit
    let _ = s
        .register(RegisterRequest {
            server: MOCK_SERVER_ADDRESS.to_string(),
            account: "carol".to_string(),
            activation_code: "KEY-2026-TEST-9999".to_string(),
            agreed_terms: true,
        })
        .unwrap();

    // Revoke & delete unused license
    let rev_code = after_reg
        .licenses
        .iter()
        .find(|l| l.status == AdminLicenseStatus::Unused)
        .unwrap()
        .code
        .clone();
    let after_rev = s.admin_revoke_license(&rev_code).unwrap();
    assert_eq!(
        after_rev
            .licenses
            .iter()
            .find(|l| l.code == rev_code)
            .unwrap()
            .status,
        AdminLicenseStatus::Revoked
    );
    let after_del = s.admin_delete_license(&rev_code).unwrap();
    assert!(after_del.licenses.iter().all(|l| l.code != rev_code));

    // Single super admin enforcement
    assert!(s
        .admin_edit_user(EditUserRequest {
            username: "HuMoLix".to_string(),
            new_password: None,
            days_remaining: Some(30),
            role: ROLE_ADMIN.to_string(),
        })
        .is_err());
    assert!(s
        .admin_edit_user(EditUserRequest {
            username: "demo".to_string(),
            new_password: None,
            days_remaining: None,
            role: ROLE_SUPER_ADMIN.to_string(),
        })
        .is_err());

    // Max 3 admins enforcement (admin + demo + bob = 3 allowed; carol as 4th fails)
    let _ = s
        .admin_edit_user(EditUserRequest {
            username: "demo".to_string(),
            new_password: None,
            days_remaining: None,
            role: ROLE_ADMIN.to_string(),
        })
        .unwrap();
    let _ = s
        .admin_edit_user(EditUserRequest {
            username: "bob".to_string(),
            new_password: None,
            days_remaining: None,
            role: ROLE_ADMIN.to_string(),
        })
        .unwrap();
    assert!(s
        .admin_edit_user(EditUserRequest {
            username: "carol".to_string(),
            new_password: None,
            days_remaining: None,
            role: ROLE_ADMIN.to_string(),
        })
        .is_err());

    // Super admin can demote admin & reset password without leaking plaintext into logs/audit
    let secret_pwd = "SecretPwd99";
    let after_demote = s
        .admin_edit_user(EditUserRequest {
            username: "demo".to_string(),
            new_password: Some(secret_pwd.to_string()),
            days_remaining: Some(45),
            role: ROLE_VIP.to_string(),
        })
        .unwrap();
    let demo_item = after_demote
        .users
        .iter()
        .find(|u| u.username == "demo")
        .unwrap();
    assert_eq!(demo_item.role, ROLE_VIP);
    assert_eq!(demo_item.days_remaining, 45);
    assert_eq!(demo_item.unbind_quota, 10);
    assert!(!demo_item.unlimited);

    let logs_joined = s.logs.iter().cloned().collect::<Vec<_>>().join("\n");
    let audit_joined = s
        .admin_audit_logs
        .iter()
        .map(|a| format!("{} {} {}", a.action, a.target, a.detail))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!logs_joined.contains(secret_pwd));
    assert!(!audit_joined.contains(secret_pwd));

    // Kick & ban blocks login; unban restores login with new password
    let after_kick = s.admin_kick_user("demo").unwrap();
    assert!(
        !after_kick
            .users
            .iter()
            .find(|u| u.username == "demo")
            .unwrap()
            .online
    );
    let _ = s.admin_toggle_user_status("demo").unwrap();
    assert!(s.login(login_request("demo", secret_pwd)).is_err());

    let _ = s.login(valid_login()).unwrap();
    let _ = s.admin_toggle_user_status("demo").unwrap();
    assert!(s.login(login_request("demo", secret_pwd)).is_ok());

    // Normal admin has unlimited access, cannot operate on admin or promote to admin, can edit regular users
    let admin_snap = s
        .login(login_request("admin", MOCK_DEFAULT_PASSWORD))
        .unwrap();
    assert!(admin_snap.connection.unlimited_traffic);
    assert!(admin_snap.profile.unlimited_access);
    assert!(s.admin_snapshot().is_ok());
    assert!(s
        .admin_edit_user(EditUserRequest {
            username: "bob".to_string(),
            new_password: None,
            days_remaining: Some(10),
            role: ROLE_USER.to_string(),
        })
        .is_err());
    assert!(s
        .admin_edit_user(EditUserRequest {
            username: "carol".to_string(),
            new_password: None,
            days_remaining: None,
            role: ROLE_ADMIN.to_string(),
        })
        .is_err());
    assert!(s.admin_kick_user("bob").is_err());
    assert!(s
        .admin_edit_user(EditUserRequest {
            username: "carol".to_string(),
            new_password: None,
            days_remaining: Some(90),
            role: ROLE_VIP.to_string(),
        })
        .is_ok());
}
