use anyhow::Result;

use crate::config::{BootstrapConfig, ServiceInfo};

pub fn run() -> Result<()> {
    let config = BootstrapConfig::detect();
    match read_service_json(&config) {
        Ok(info) => {
            if is_process_alive(info.pid) {
                if check_connection(info.port) {
                    println!(
                        "Runtime is healthy (PID: {}, Port: {})",
                        info.pid, info.port
                    );
                } else {
                    println!(
                        "Runtime process alive but not responding (PID: {})",
                        info.pid
                    );
                }
            } else {
                println!("Runtime process not running (stale PID: {})", info.pid);
            }
        }
        Err(_) => {
            println!("No runtime installed.");
        }
    }
    Ok(())
}

pub fn status() -> Result<()> {
    let config = BootstrapConfig::detect();
    match read_service_json(&config) {
        Ok(info) => {
            println!("Runtime Version: {}", info.runtime_version);
            println!("Protocol Version: {}", info.protocol_version);
            println!("PID: {}", info.pid);
            println!("Port: {}", info.port);
            println!("Running: {}", is_process_alive(info.pid));
        }
        Err(_) => {
            println!("No runtime installed.");
        }
    }
    Ok(())
}

pub fn check_connection(port: u16) -> bool {
    std::net::TcpStream::connect(format!("127.0.0.1:{}", port)).is_ok()
}

fn read_service_json(config: &BootstrapConfig) -> Result<ServiceInfo> {
    let data = std::fs::read_to_string(&config.service_json)?;
    let info: ServiceInfo = serde_json::from_str(&data)?;
    Ok(info)
}

fn is_process_alive(pid: u32) -> bool {
    #[cfg(unix)]
    unsafe {
        libc::kill(pid as i32, 0) == 0
    }
    #[cfg(windows)]
    {
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {}", pid), "/NH"])
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout).contains(&pid.to_string())
            })
            .unwrap_or(false)
    }
}
