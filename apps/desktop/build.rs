fn main() {
    slint_build::compile("ui/main.slint").expect("Slint compile failed");

    // Windows application manifest. Without this the process is treated as
    // System-Aware before our runtime code (Slint/winit) can call
    // SetProcessDpiAwarenessContext, which DWM bitmap-stretches the window
    // and any pre-runtime chrome renders blurry on 125–200% displays and
    // mis-positions on multi-monitor at non-unity scale. This is the
    // canonical GA fix: declare PerMonitorV2 + supported OS in the file itself.
    //
    // We only emit it on Windows MSVC — other hosts get the linker's default.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" {
        let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR");
        let manifest_path = std::path::Path::new(&out_dir).join("OctaviusStudio.exe.manifest");
        std::fs::write(&manifest_path, APP_MANIFEST).expect("write manifest");
        println!("cargo:rerun-if-changed=build.rs");
        // Absolute path so the linker response file resolves from anywhere.
        let abs = manifest_path.canonicalize().unwrap_or(manifest_path.clone());
        let input = format!("/MANIFESTINPUT:{}", abs.display());
        println!("cargo:rustc-link-arg-bin=OctaviusStudio=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bin=OctaviusStudio={input}");
    }
}

const APP_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="0.2.0.0" name="OctaviusStudio" type="win32" processorArchitecture="*"/>
  <description>Octavius Studio Native - professional video editor</description>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/>
    </application>
  </compatibility>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#;
