//! Plain-text diagnostics report for the save-diagnostics command.

use crate::recording::types::RecordingDiagnostics;

pub fn diagnostics_text(diagnostics: &RecordingDiagnostics) -> String {
    let mut out = String::new();
    out.push_str("Octavius screen-recording diagnostics\n");
    out.push_str(&format!("platform: {}\n", diagnostics.platform));
    out.push_str(&format!(
        "session: {}\n",
        diagnostics.session_id.as_deref().unwrap_or("none")
    ));
    out.push_str(&format!("state: {}\n", diagnostics.state));
    out.push_str(&format!(
        "error: {}\n",
        diagnostics.error.as_deref().unwrap_or("none")
    ));
    out.push_str(&format!(
        "output: {}\n",
        diagnostics.output_path.as_deref().unwrap_or("none")
    ));
    out.push_str(&format!(
        "log: {}\n",
        diagnostics.log_path.as_deref().unwrap_or("none")
    ));
    out.push_str("\nwarnings:\n");
    if diagnostics.warnings.is_empty() {
        out.push_str("  none\n");
    } else {
        for warning in &diagnostics.warnings {
            out.push_str(&format!("  - {warning}\n"));
        }
    }
    out.push_str("\nffmpeg log:\n");
    if diagnostics.log.trim().is_empty() {
        out.push_str("  (empty)\n");
    } else {
        out.push_str(&diagnostics.log);
        if !diagnostics.log.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}
