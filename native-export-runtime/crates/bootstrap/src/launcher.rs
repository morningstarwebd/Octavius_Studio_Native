use anyhow::{Context, Result};
use rand::Rng;
use std::fs;
use std::process::Command;

use crate::config::{BootstrapConfig, ServiceInfo};
use crate::health;

pub fn run() -> Result<()> {
    let config = BootstrapConfig::detect();

    if !config.runtime_binary.exists() {
        anyhow::bail!("Runtime not installed. Run 'trimora-bootstrap install' first.");
    }

    // Check if already running
    if let Ok(info) = read_service_json(&config) {
        if is_process_alive(info.pid) {
            println!("Runtime already running (PID: {})", info.pid);
            return Ok(());
        }
        // Stale service.json, remove it
        let _ = fs::remove_file(&config.service_json);
    }

    // Generate session token
    let token = generate_token();
    let port = find_available_port();

    println!("Starting Trimora Native Runtime...");
    println!("Port: {}", port);

    // Start runtime process
    let mut cmd = Command::new(&config.runtime_binary);
    cmd.arg("--port").arg(port.to_string());
    cmd.arg("--token").arg(&token);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }

    let mut child = cmd.spawn().context("Failed to start runtime")?;

    println!("Runtime started (PID: {})", child.id());
    println!("Token: {}", token);

    // Wait for WebSocket to be ready
    println!("Waiting for runtime to be ready...");
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(500));
        if health::check_connection(port) {
            println!("Runtime is ready!");
            println!(
                "Connect your browser to: http://localhost:3000/export?runtime_token={}",
                token
            );
            return Ok(());
        }
    }

    anyhow::bail!("Runtime failed to start within 15 seconds");
}

pub fn stop() -> Result<()> {
    let config = BootstrapConfig::detect();
    if let Ok(info) = read_service_json(&config) {
        if is_process_alive(info.pid) {
            println!("Stopping runtime (PID: {})", info.pid);
            #[cfg(unix)]
            unsafe {
                libc::kill(info.pid as i32, libc::SIGTERM);
            }
            #[cfg(windows)]
            {
                let _ = Command::new("taskkill")
                    .args(["/PID", &info.pid.to_string(), "/F"])
                    .output();
            }
            let _ = fs::remove_file(&config.service_json);
            println!("Runtime stopped.");
        } else {
            println!("Runtime not running.");
            let _ = fs::remove_file(&config.service_json);
        }
    } else {
        println!("No runtime found.");
    }
    Ok(())
}

fn generate_token() -> String {
    let mut rng = rand::thread_rng();
    let bytes: [u8; 32] = rng.gen();
    hex::encode(bytes)
}

fn find_available_port() -> u16 {
    use std::net::TcpListener;
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn read_service_json(config: &BootstrapConfig) -> Result<ServiceInfo> {
    let data = fs::read_to_string(&config.service_json)
        .context("Failed to read service.json")?;
    let info: ServiceInfo =
        serde_json::from_str(&data).context("Failed to parse service.json")?;
    Ok(info)
}

fn is_process_alive(pid: u32) -> bool {
    #[cfg(unix)]
    unsafe {
        libc::kill(pid as i32, 0) == 0
    }
    #[cfg(windows)]
    {
        Command::new("tasklist")
            .args(["/FI", &format!("PID eq {}", pid), "/NH"])
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout).contains(&pid.to_string())
            })
            .unwrap_or(false)
    }
}
