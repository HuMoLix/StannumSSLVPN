use crate::models::{ChangePasswordRequest, ConnectionStatus, RegisterRequest};
use crate::state::{
    CoreState, MOCK_DEFAULT_ACCOUNT, MOCK_DEFAULT_PASSWORD, MOCK_SERVER_ADDRESS,
};

use super::{login_request, valid_login};

#[test]
fn login_validates_mock_credentials_and_terms() {
    let mut s = CoreState::default();
    let mut bad = valid_login();
    bad.agreed_terms = false;
    assert!(s.login(bad).is_err());

    let mut bad_server = valid_login();
    bad_server.server = "wrong.example.com:443".to_string();
    assert!(s.login(bad_server).is_err());

    let mut bad_pwd = valid_login();
    bad_pwd.password = "wrong".to_string();
    assert!(s.login(bad_pwd).is_err());

    let snap = s.login(valid_login()).expect("valid mock login should pass");
    assert!(snap.authenticated);
    assert_eq!(snap.connection.status, ConnectionStatus::Offline);
    assert!(snap.connection.virtual_ip.is_empty());

    let conn_snap = s.connect().expect("manual connect after login should pass");
    assert_eq!(conn_snap.connection.status, ConnectionStatus::Online);
    assert_eq!(conn_snap.connection.virtual_ip, "10.10.10.1");
}

#[test]
fn register_allows_subsequent_mock_login() {
    let mut s = CoreState::default();
    let dup = s.register(RegisterRequest {
        server: MOCK_SERVER_ADDRESS.to_string(),
        account: MOCK_DEFAULT_ACCOUNT.to_string(),
        activation_code: "KEY-2026-DEMO-0001".to_string(),
        agreed_terms: true,
    });
    assert!(dup.is_err());

    let bad_code = s.register(RegisterRequest {
        server: MOCK_SERVER_ADDRESS.to_string(),
        account: "Alice".to_string(),
        activation_code: "BAD".to_string(),
        agreed_terms: true,
    });
    assert_eq!(bad_code.unwrap_err(), "激活码不存在");

    let reg = s.register(RegisterRequest {
        server: MOCK_SERVER_ADDRESS.to_string(),
        account: "Alice".to_string(),
        activation_code: "KEY-2026-DEMO-0001".to_string(),
        agreed_terms: true,
    });
    assert!(reg.is_ok());
    assert!(s.login_prefs.saved_account.is_empty());

    let snap = s
        .login(login_request("Alice", MOCK_DEFAULT_PASSWORD))
        .expect("registered user should login");
    assert!(snap.authenticated);
    assert_eq!(snap.profile.username, "Alice");
    assert!(s.login_prefs.saved_account.is_empty());
}

#[test]
fn logs_never_record_passwords_or_keys() {
    let mut s = CoreState::default();
    let _ = s
        .register(RegisterRequest {
            server: MOCK_SERVER_ADDRESS.to_string(),
            account: "Alice".to_string(),
            activation_code: "KEY-2026-DEMO-0001".to_string(),
            agreed_terms: true,
        })
        .unwrap();
    let _ = s.login(valid_login()).unwrap();
    let joined = s.logs.iter().cloned().collect::<Vec<_>>().join("\n");
    assert!(!joined.contains(MOCK_DEFAULT_PASSWORD));
    assert!(!joined.contains("KEY-8F3A-92C1-OKXU"));
    assert!(!joined.contains("KEY-2026-DEMO-0001"));
    assert!(!joined.contains("password="));
    assert!(!joined.contains("key="));
}

#[test]
fn password_policy_enforced() {
    let mut s = CoreState::default();
    assert!(s
        .change_password(ChangePasswordRequest {
            current_password: "OldPassword1".to_string(),
            new_password: "short".to_string(),
            confirm_password: "short".to_string(),
        })
        .is_err());
    assert!(s
        .change_password(ChangePasswordRequest {
            current_password: "OldPassword1".to_string(),
            new_password: "onlyletters".to_string(),
            confirm_password: "onlyletters".to_string(),
        })
        .is_err());
    assert!(s
        .change_password(ChangePasswordRequest {
            current_password: "OldPassword1".to_string(),
            new_password: "NewPassword9".to_string(),
            confirm_password: "NewPassword9".to_string(),
        })
        .is_ok());
}

#[test]
fn server_history_tracks_successful_logins_and_supports_delete() {
    let mut s = CoreState::default();
    assert!(s.login_prefs.server_history.is_empty());

    let mut bad = valid_login();
    bad.server = "bad.example.com:443".to_string();
    assert!(s.login(bad).is_err());
    assert!(s.login_prefs.server_history.is_empty());

    let _ = s.login(valid_login()).unwrap();
    assert_eq!(s.login_prefs.server_history, vec![MOCK_SERVER_ADDRESS]);

    // Re-login does not duplicate entry
    let _ = s.login(valid_login()).unwrap();
    assert_eq!(s.login_prefs.server_history.len(), 1);

    let snap = s.remove_server_history(MOCK_SERVER_ADDRESS);
    assert!(snap.login_prefs.server_history.is_empty());
    assert!(snap.login_prefs.saved_server.is_empty());
}

#[test]
fn remember_password_persists_across_normal_logout_and_clears_when_requested() {
    let mut s = CoreState::default();
    let _ = s.login(valid_login()).unwrap();
    let after_logout = s.logout(false);
    assert!(!after_logout.authenticated);
    assert!(after_logout.login_prefs.remember_password);
    assert_eq!(after_logout.login_prefs.saved_account, MOCK_DEFAULT_ACCOUNT);
    assert_eq!(
        after_logout.login_prefs.saved_password,
        MOCK_DEFAULT_PASSWORD
    );

    let cleared = s.logout(true);
    assert!(!cleared.login_prefs.remember_password);
    assert!(!cleared.login_prefs.auto_login);
    assert!(cleared.login_prefs.saved_account.is_empty());
    assert!(cleared.login_prefs.saved_password.is_empty());

    let mut no_remember = valid_login();
    no_remember.remember_password = false;
    no_remember.auto_login = false;
    let _ = s.login(no_remember).unwrap();
    let after_logout2 = s.logout(false);
    assert!(!after_logout2.login_prefs.remember_password);
    assert!(after_logout2.login_prefs.saved_account.is_empty());
    assert!(after_logout2.login_prefs.saved_password.is_empty());
}
