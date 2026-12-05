use anyhow::Result;
pub use noryx_ui::window::*;
pub fn asset_report() -> Result<serde_json::Value> {
    let report = serde_json::json!({"product":"NORYX | Uptime Tools", "version":env!("CARGO_PKG_VERSION"),
        "platform":std::env::consts::OS, "dev_build":crate::build_info::DEV_BUILD, "preview_tools":cfg!(feature="diagnostics"),
        "embedded_attributions":crate::licensing::SUMMARY.contains("MIT License"), "license_texts":"release-asset", "license_url":crate::licensing::download_url()});
    #[cfg(target_os = "linux")]
    let report = {
        let mut report = report;
        report["launcher_environment_restored"] =
            crate::platform::launcher::environment_restored().into();
        report
    };
    Ok(report)
}
