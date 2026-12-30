use super::env::{parse_linux_proc_status_privileges, parse_windows_whoami_elevated};
use super::firewall::{
    evaluate_linux_firewall, evaluate_windows_firewall, parse_firewalld_ports,
    parse_iptables_nat_masquerade, parse_iptables_version, parse_reg_dword, parse_ufw_status,
    parse_windows_firewall_rules, parse_windows_sc_state, BinaryStatus, LinuxFirewallProbe,
    ServiceState, WindowsFirewallProbe,
};
use super::platform::{
    classify_linux_platform, parse_os_release, parse_redhat_release, parse_windows_platform,
    LinuxDistroFamily, OsFamily, PackageManager, SupportTier,
};
use super::sysctl::{
    evaluate_linux_sysctl, evaluate_windows_sysctl, LinuxSysctlProbe, WindowsSysctlProbe,
};
use super::{init, CheckStatus, InitOptions};

fn sample_opts(tun_enabled: bool) -> InitOptions {
    InitOptions {
        env_name: "production".to_string(),
        listen_addr: "0.0.0.0:4433".parse().unwrap(),
        enable_quic: true,
        enable_tls_tcp: true,
        tun_enabled,
        tun_name: "stannum0".to_string(),
        subnet_cidr: "10.10.0.0/16".to_string(),
        strict: false,
    }
}

#[test]
fn detects_centos_7_8_stream_9_10_and_rocky_9() {
    let c7_os = "NAME=\"CentOS Linux\"\nVERSION=\"7 (Core)\"\nID=\"centos\"\nVERSION_ID=\"7\"\nPRETTY_NAME=\"CentOS Linux 7 (Core)\"\n";
    let p7 = classify_linux_platform(Some(c7_os), None, Some("3.10.0".into()), "x86_64");
    assert_eq!(p7.distro_family, Some(LinuxDistroFamily::CentOs));
    assert_eq!(p7.major_version, Some(7));
    assert_eq!(p7.package_manager, PackageManager::Yum);
    assert_eq!(p7.support_tier, SupportTier::Supported);

    let p7_fallback = classify_linux_platform(
        None,
        Some("CentOS Linux release 7.9.2009 (Core)"),
        None,
        "x86_64",
    );
    assert_eq!(p7_fallback.distro_id, "centos");
    assert_eq!(p7_fallback.major_version, Some(7));
    assert_eq!(p7_fallback.minor_version, Some(9));
    assert_eq!(p7_fallback.package_manager, PackageManager::Yum);

    let c8 = "ID=\"centos\"\nVERSION_ID=\"8\"\nPRETTY_NAME=\"CentOS Stream 8\"\n";
    let p8 = classify_linux_platform(Some(c8), None, None, "x86_64");
    assert_eq!(p8.distro_family, Some(LinuxDistroFamily::CentOs));
    assert_eq!(p8.major_version, Some(8));
    assert_eq!(p8.package_manager, PackageManager::Dnf);
    assert_eq!(p8.support_tier, SupportTier::Supported);

    for ver in ["9", "10"] {
        let osr = format!("ID=\"centos\"\nVERSION_ID=\"{ver}\"\nPRETTY_NAME=\"CentOS Stream {ver}\"\n");
        let p = classify_linux_platform(Some(&osr), None, None, "x86_64");
        assert_eq!(p.distro_family, Some(LinuxDistroFamily::CentOs));
        assert_eq!(p.major_version, Some(ver.parse().unwrap()));
        assert_eq!(p.package_manager, PackageManager::Dnf);
        assert_eq!(p.support_tier, SupportTier::Supported);
    }

    let (rid, rver, _) = parse_redhat_release("Rocky Linux release 9.4 (Blue Onyx)").unwrap();
    assert_eq!(rid, "rocky");
    assert_eq!(rver, "9.4");
    let rocky = classify_linux_platform(
        Some("ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"\nVERSION_ID=\"9.4\"\nPRETTY_NAME=\"Rocky Linux 9.4\"\n"),
        None,
        None,
        "x86_64",
    );
    assert_eq!(rocky.distro_family, Some(LinuxDistroFamily::RhelLike));
    assert_eq!(rocky.package_manager, PackageManager::Dnf);
    assert_eq!(rocky.support_tier, SupportTier::Supported);
}

#[test]
fn detects_ubuntu_18_04_through_26_04_matrix() {
    for (ver, expected_major) in [
        ("18.04", 18),
        ("20.04", 20),
        ("22.04", 22),
        ("24.04", 24),
        ("25.04", 25),
        ("26.04", 26),
    ] {
        let osr = format!(
            "NAME=\"Ubuntu\"\nID=ubuntu\nVERSION_ID=\"{ver}\"\nPRETTY_NAME=\"Ubuntu {ver} LTS\"\n"
        );
        let p = classify_linux_platform(Some(&osr), None, None, "x86_64");
        assert_eq!(p.distro_family, Some(LinuxDistroFamily::Ubuntu));
        assert_eq!(p.major_version, Some(expected_major));
        assert_eq!(p.package_manager, PackageManager::Apt);
        assert_eq!(p.support_tier, SupportTier::Supported);
    }

    let p16 = classify_linux_platform(
        Some("ID=ubuntu\nVERSION_ID=\"16.04\"\nPRETTY_NAME=\"Ubuntu 16.04 LTS\""),
        None,
        None,
        "x86_64",
    );
    assert_eq!(p16.support_tier, SupportTier::LegacyWarning);

    let p28 = classify_linux_platform(
        Some("ID=ubuntu\nVERSION_ID=\"28.04\"\nPRETTY_NAME=\"Ubuntu 28.04\""),
        None,
        None,
        "x86_64",
    );
    assert_eq!(p28.support_tier, SupportTier::BestEffort);

    let parsed = parse_os_release("# comment\nID=\"ubuntu\"\nPRETTY_NAME=\"Ubuntu \\\"Test\\\"\"\n");
    assert_eq!(parsed.get("ID").map(String::as_str), Some("ubuntu"));
    assert_eq!(
        parsed.get("PRETTY_NAME").map(String::as_str),
        Some("Ubuntu \"Test\"")
    );
}

#[test]
fn detects_windows_10_11_and_server_editions() {
    let w10 = parse_windows_platform(
        Some("Windows 10 Pro"),
        Some("19045"),
        Some("22H2"),
        Some("Client"),
        None,
        "x86_64",
    );
    assert_eq!(w10.os_family, OsFamily::Windows);
    assert!(w10.pretty_name.starts_with("Windows 10 Pro"));
    assert_eq!(w10.major_version, Some(10));
    assert_eq!(w10.support_tier, SupportTier::Supported);

    // Registry quirk: Windows 11 still reports ProductName = "Windows 10 Pro".
    let w11 = parse_windows_platform(
        Some("Windows 10 Pro"),
        Some("26300"),
        Some("26H2"),
        Some("Client"),
        None,
        "x86_64",
    );
    assert!(w11.pretty_name.starts_with("Windows 11 Pro"));
    assert_eq!(w11.major_version, Some(11));
    assert_eq!(w11.support_tier, SupportTier::Supported);

    for (build, expected) in [
        ("17763", "Windows Server 2019"),
        ("20348", "Windows Server 2022"),
        ("26100", "Windows Server 2025"),
    ] {
        let ws = parse_windows_platform(
            Some("Windows Server Datacenter"),
            Some(build),
            Some("24H2"),
            Some("Server"),
            None,
            "x86_64",
        );
        assert_eq!(ws.distro_id, "windows-server");
        assert!(ws.pretty_name.starts_with(expected));
        assert_eq!(ws.support_tier, SupportTier::Supported);
    }
}

#[test]
fn parses_linux_firewall_outputs() {
    let (v_nft, b_nft) = parse_iptables_version("iptables v1.8.10 (nf_tables)\n");
    assert!(v_nft.contains("1.8.10"));
    assert_eq!(b_nft, "nf_tables");

    let (_, b_leg) = parse_iptables_version("iptables v1.4.21\n");
    assert_eq!(b_leg, "legacy");

    assert!(parse_iptables_nat_masquerade(
        "-P POSTROUTING ACCEPT\n-A POSTROUTING -s 10.10.0.0/16 -o eth0 -j MASQUERADE\n",
        "10.10.0.0/16"
    ));
    assert!(!parse_iptables_nat_masquerade("-P POSTROUTING ACCEPT\n", "10.10.0.0/16"));

    assert_eq!(parse_firewalld_ports("4433/tcp 4000-4500/udp", 4433), (true, true));
    assert_eq!(parse_firewalld_ports("80/tcp 443/tcp", 4433), (false, false));

    let (st, tcp, udp) = parse_ufw_status(
        "Status: active\n4433/udp ALLOW Anywhere\n22/tcp ALLOW Anywhere\n",
        4433,
    );
    assert_eq!(st, ServiceState::Active);
    assert_eq!(tcp, Some(false));
    assert_eq!(udp, Some(true));
}

#[test]
fn evaluates_linux_firewall_scenarios() {
    let c7 = classify_linux_platform(
        Some("ID=\"centos\"\nVERSION_ID=\"7\"\nPRETTY_NAME=\"CentOS Linux 7\""),
        None,
        None,
        "x86_64",
    );
    let r1 = evaluate_linux_firewall(
        &c7,
        &sample_opts(true),
        LinuxFirewallProbe {
            firewalld_path: Some("/usr/sbin/firewalld".into()),
            firewall_cmd_path: Some("/usr/bin/firewall-cmd".into()),
            firewalld_version: Some("0.6.3".into()),
            firewalld_service: ServiceState::Active,
            firewalld_ports_output: Some("22/tcp".into()),
            firewalld_masquerade: Some(false),
            iptables_path: Some("/usr/sbin/iptables".into()),
            iptables_version_output: Some("iptables v1.4.21".into()),
            iptables_nat_output: Some("-P POSTROUTING ACCEPT\n".into()),
            ..Default::default()
        },
    );
    assert_eq!(r1.overall, CheckStatus::Warn);
    assert_eq!(r1.tcp_port_allowed, Some(false));
    assert_eq!(r1.udp_port_allowed, Some(false));
    assert_eq!(r1.nat_masquerade_detected, Some(false));

    // CentOS Stream 9 with nftables only (no iptables)
    let c9 = classify_linux_platform(
        Some("ID=\"centos\"\nVERSION_ID=\"9\"\nPRETTY_NAME=\"CentOS Stream 9\""),
        None,
        None,
        "x86_64",
    );
    let r2 = evaluate_linux_firewall(
        &c9,
        &sample_opts(true),
        LinuxFirewallProbe {
            nft_path: Some("/usr/sbin/nft".into()),
            nft_version_output: Some("nftables v1.0.9".into()),
            ..Default::default()
        },
    );
    assert_eq!(r2.overall, CheckStatus::Warn);
    assert_eq!(
        r2.iptables.as_ref().unwrap().binary_status,
        BinaryStatus::NotInstalled
    );

    // Ubuntu 24.04 with ufw and firewalld both active -> conflict warning
    let u24 = classify_linux_platform(
        Some("ID=ubuntu\nVERSION_ID=\"24.04\"\nPRETTY_NAME=\"Ubuntu 24.04 LTS\""),
        None,
        None,
        "x86_64",
    );
    let r3 = evaluate_linux_firewall(
        &u24,
        &sample_opts(false),
        LinuxFirewallProbe {
            firewalld_path: Some("/usr/sbin/firewalld".into()),
            firewalld_service: ServiceState::Active,
            iptables_path: Some("/usr/sbin/iptables".into()),
            iptables_version_output: Some("iptables v1.8.10 (nf_tables)".into()),
            ufw_path: Some("/usr/sbin/ufw".into()),
            ufw_status_output: Some("Status: active\n4433 ALLOW Anywhere\n".into()),
            ..Default::default()
        },
    );
    assert!(r3.items.iter().any(|i| i.name == "conflict"));

    // No firewall tooling at all -> Error when tun_enabled=true, Warn when false
    let r_err = evaluate_linux_firewall(&u24, &sample_opts(true), LinuxFirewallProbe::default());
    assert_eq!(r_err.overall, CheckStatus::Error);
    let r_warn = evaluate_linux_firewall(&u24, &sample_opts(false), LinuxFirewallProbe::default());
    assert_eq!(r_warn.overall, CheckStatus::Warn);
}

#[test]
fn evaluates_linux_sysctl_scenarios() {
    let u26 = classify_linux_platform(
        Some("ID=ubuntu\nVERSION_ID=\"26.04\"\nPRETTY_NAME=\"Ubuntu 26.04 LTS\""),
        None,
        None,
        "x86_64",
    );
    let bad = evaluate_linux_sysctl(
        &u26,
        &sample_opts(true),
        LinuxSysctlProbe {
            ip_forward: Some("0".into()),
            conf_all_forwarding: Some("0".into()),
            rmem_max: Some("212992".into()),
            wmem_max: Some("212992".into()),
            rp_filter: Some("1".into()),
        },
    );
    assert_eq!(bad.overall, CheckStatus::Error);
    assert_eq!(bad.ip_forward_enabled, Some(false));
    let fwd_item = bad.items.iter().find(|i| i.name == "net.ipv4.ip_forward").unwrap();
    assert!(fwd_item.remediation.as_deref().unwrap().contains("/etc/sysctl.d/"));

    let warn_only = evaluate_linux_sysctl(
        &u26,
        &sample_opts(false),
        LinuxSysctlProbe {
            ip_forward: Some("0".into()),
            rmem_max: Some("7500000".into()),
            wmem_max: Some("7500000".into()),
            ..Default::default()
        },
    );
    assert_eq!(warn_only.overall, CheckStatus::Warn);

    let ok = evaluate_linux_sysctl(
        &u26,
        &sample_opts(true),
        LinuxSysctlProbe {
            ip_forward: Some("1".into()),
            conf_all_forwarding: Some("1".into()),
            rmem_max: Some("7500000".into()),
            wmem_max: Some("7500000".into()),
            rp_filter: Some("2".into()),
        },
    );
    assert_eq!(ok.overall, CheckStatus::Ok);
    assert_eq!(ok.ip_forward_enabled, Some(true));
}

#[test]
fn parses_privileges_and_windows_probes() {
    assert_eq!(
        parse_linux_proc_status_privileges("Uid:\t0\t0\t0\t0\nCapEff:\t000001ffffffffff\n"),
        (true, true, true)
    );
    assert_eq!(
        parse_linux_proc_status_privileges("Uid:\t1000\t1000\t1000\t1000\nCapEff:\t0000000000001400\n"),
        (false, true, true)
    );
    assert_eq!(
        parse_linux_proc_status_privileges("Uid:\t1000\t1000\t1000\t1000\nCapEff:\t0000000000000000\n"),
        (false, false, false)
    );

    assert_eq!(parse_reg_dword("    EnableFirewall    REG_DWORD    0x1\r\n"), Some(1));
    assert_eq!(parse_reg_dword("    IPEnableRouter    REG_DWORD    0x0\r\n"), Some(0));

    assert_eq!(
        parse_windows_sc_state("        STATE              : 4  RUNNING\r\n", Some(0)),
        ServiceState::Active
    );
    assert_eq!(
        parse_windows_sc_state("        STATE              : 1  STOPPED\r\n", Some(0)),
        ServiceState::Inactive
    );
    assert_eq!(parse_windows_sc_state("ERROR 1060", Some(1060)), ServiceState::NotInstalled);

    assert!(parse_windows_whoami_elevated("Mandatory Label\\High Mandatory Level S-1-16-12288"));
    assert!(!parse_windows_whoami_elevated("Mandatory Label\\Medium Mandatory Level S-1-16-8192"));

    let rules = "\
    R1    REG_SZ    v2.33|Action=Allow|Active=TRUE|Dir=In|Protocol=6|LPort=4433|Name=Stannum TCP|\r\n\
    R2    REG_SZ    v2.33|Action=Allow|Active=TRUE|Dir=In|Protocol=17|LPort=4430-4440|App=C:\\Program Files\\Stannum\\stannum-api.exe|\r\n\
    R3    REG_SZ    v2.33|Action=Allow|Active=TRUE|Dir=In|Protocol=17|LPort=4433|App=C:\\Other\\other.exe|\r\n";
    assert_eq!(parse_windows_firewall_rules(rules, 4433), (true, true));
    let unrelated = "R3    REG_SZ    v2.33|Action=Allow|Active=TRUE|Dir=In|Protocol=17|LPort=4433|App=C:\\Other\\other.exe|\r\n";
    assert_eq!(parse_windows_firewall_rules(unrelated, 4433), (false, false));

    let win_fw = evaluate_windows_firewall(
        &sample_opts(true),
        WindowsFirewallProbe {
            mpssvc_state: ServiceState::Active,
            domain_profile_enabled: Some(true),
            private_profile_enabled: Some(true),
            public_profile_enabled: Some(false),
            firewall_rules_output: Some(unrelated.to_string()),
        },
    );
    assert_eq!(win_fw.overall, CheckStatus::Warn);
    assert_eq!(win_fw.tcp_port_allowed, Some(false));
    assert_eq!(win_fw.udp_port_allowed, Some(false));

    let win_sys = evaluate_windows_sysctl(
        &sample_opts(true),
        WindowsSysctlProbe {
            ip_enable_router: Some(0),
            remote_access_state: ServiceState::Inactive,
            winnat_state: ServiceState::Inactive,
            shared_access_state: ServiceState::Inactive,
        },
    );
    assert_eq!(win_sys.overall, CheckStatus::Error);
    assert_eq!(win_sys.ip_forward_enabled, Some(false));
}

#[test]
fn live_host_init_smoke_test() {
    let report = init(&sample_opts(false)).expect("non-strict init must succeed");
    assert!(!report.platform.pretty_name.is_empty());
    let text = report.format_human();
    assert!(text.contains("Stannum Server Init Check"));
    assert!(text.contains("Platform:"));
}
