pub const LABELS: [&str; 96] = [
    "listen_ipv4",
    "control",
    "username",
    "password",
    "cat_port",
    "baud_rate",
    "rx_audio",
    "tx_audio",
    "spectrum",
    "logging",
    "off",
    "ft_710_internal_spectrum",
    "login_tx_events",
    "debug",
    "refresh",
    "save_start",
    "quit",
    "settings",
    "stopped",
    "waiting",
    "connected",
    "tx_request",
    "users",
    "check_ipv4_and_baud_rate",
    "select",
    "start",
    "simulation",
    "press_enter_to_exit",
    "server_failed",
    "stop_tx_before_applying_settings",
    "network",
    "radio",
    "starting",
    "add",
    "remove",
    "audio",
    "update_password",
    "username_4_32_valid_characters",
    "password_10_32_valid_characters",
    "add_a_valid_user",
    "four_different_ports_49990_50009",
    "apply",
    "all_interfaces",
    "user_exists",
    "select_a_user",
    "spectrum_alt",
    "connect_your_radio",
    "network_interfaces",
    "create_your_login",
    "next",
    "back",
    "create_start",
    "port_settings",
    "this_pc_only",
    "4_32_characters",
    "10_32_characters",
    "manage_accounts",
    "add_account",
    "cancel",
    "new_password",
    "delete_account",
    "unsaved",
    "save_restart",
    "keep_at_least_one_account",
    "confirm_deletion",
    "manual_ip",
    "select_interfaces",
    "interface_unavailable",
    "select_an_interface",
    "bg6hfd_external_acc_adapter",
    "scope_port",
    "select_a_separate_spectrum_port",
    "test_devices",
    "testing",
    "ready",
    "timed_out",
    "disconnect_clients_before_testing",
    "no_valid_spectrum_frame",
    "no_audio_callback",
    "device_missing",
    "select_a_device_first",
    "back_alt",
    "waiting_for_device_release",
    "start_in_tray_at_login",
    "save_only",
    "saved",
    "confirm_password",
    "passwords_differ",
    "enter_keeps_current_values",
    "on",
    "configure_with_yaesuserver_cli_overrides",
    "pipe_the_password_through_stdin",
    "comma_separated_numbers",
    "configuration",
    "invalid_selection",
    "service_running",
];
use std::{collections::HashMap, fs, path::Path, sync::OnceLock};
type Dict = HashMap<String, String>;
fn tags(locale: &str) -> Vec<String> {
    let name = locale
        .split(['.', '@'])
        .next()
        .unwrap_or("")
        .replace('_', "-")
        .to_ascii_lowercase();
    let mut parts = name.split('-');
    let lang = parts.next().unwrap_or("");
    let mut list = vec!["en".to_string()];
    if !lang.bytes().all(|c| c.is_ascii_alphabetic()) || lang.len() < 2 {
        return list;
    }
    let mut script = None;
    let mut region = None;
    for part in parts {
        if !part.bytes().all(|c| c.is_ascii_alphanumeric()) || part.len() == 1 {
            break;
        }
        if part.len() == 4 {
            script = Some(format!("{}{}", part[..1].to_uppercase(), &part[1..]))
        }
        if part.len() == 2 || part.len() == 3 {
            region = Some(part.to_uppercase())
        }
    }
    if lang == "zh" && script.is_none() {
        script = Some(
            if matches!(region.as_deref(), Some("HK" | "TW" | "MO")) {
                "Hant"
            } else {
                "Hans"
            }
            .into(),
        )
    }
    let mut base = lang.to_string();
    if lang != "zh" && lang != "en" {
        list.push(base.clone())
    }
    if let Some(script) = script {
        base.push_str(&format!("-{script}"));
        list.push(base.clone())
    }
    if let Some(region) = region {
        list.push(format!("{base}-{region}"))
    }
    list
}
pub fn preferred() -> String {
    sys_locale::get_locale().unwrap_or_default()
}
fn load(dir: &Path, locale: &str) -> Vec<String> {
    let mut dict: Dict = serde_json::from_str(include_str!("../locales/en.json")).unwrap();
    for key in tags(locale) {
        if let Ok(data) = fs::read(dir.join(format!("{key}.json"))) {
            if let Ok(file) = serde_json::from_slice::<Dict>(&data) {
                dict.extend(file.into_iter().filter(|(_, v)| !v.trim().is_empty()));
            }
        }
    }
    LABELS.iter().map(|k| dict[*k].clone()).collect()
}
pub fn tr(i: usize) -> &'static str {
    static TEXT: OnceLock<Vec<String>> = OnceLock::new();
    &TEXT.get_or_init(|| {
        load(
            &std::env::current_exe().unwrap().with_file_name("locales"),
            &preferred(),
        )
    })[i]
}
#[test]
fn fallback() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    for l in ["zh_TW.UTF-8", "zh-HK", "zh-MO", "zh-Hant-CN"] {
        assert_eq!(load(&dir, l)[84], "僅儲存")
    }
    assert_eq!(load(&dir, "xx-YY")[84], "Save only");
    assert_eq!(load(&dir, "zh-Hans-CN")[84], "仅保存");
    assert_eq!(load(&dir, "ja_JP")[84], "保存のみ");
}
