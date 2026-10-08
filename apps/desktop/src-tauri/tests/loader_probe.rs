// Loader probe: force the linker to keep the whole library's browser module
// in the binary, so this test binary's dependency graph matches the unit-test
// harness's. If this binary cannot START, the failure is in the lib's static
// dependency graph; if it starts, the failure is harness-specific.
#[test]
fn library_links_and_loads() {
    let live = octavius_tauri_shell::browser::host::BrowserHost::new();
    assert!(!octavius_tauri_shell::browser::host::BrowserHost::is_live(&live));
    assert_eq!(octavius_tauri_shell::browser::chromium_host::runtime_version().ok(), Some("chromium-cdp".to_string()));
}
