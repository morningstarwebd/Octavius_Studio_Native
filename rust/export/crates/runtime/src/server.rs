use anyhow::Result;
use futures::{SinkExt, StreamExt};
use ner_protocol::messages::*;
use std::net::SocketAddr;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::Message;

use crate::config;
use crate::lifecycle::LifecycleManager;
use crate::session::Session;
use crate::state::SharedRuntimeState;

pub async fn run(
    port: u16,
    idle_timeout_secs: u64,
    runtime: SharedRuntimeState,
    allowed_origins: Vec<String>,
) -> Result<()> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr).await?;
    tracing::info!("WebSocket server listening on {}", addr);

    let lifecycle = std::sync::Arc::new(LifecycleManager::new(idle_timeout_secs));
    let lifecycle_clone = lifecycle.clone();

    let auth_token = config::enforce_token_policy(
        config::load_auth_token(),
        cfg!(not(debug_assertions)),
    )
    .map_err(|e| {
        tracing::error!("{e}");
        anyhow::anyhow!(e)
    })?;
    if auth_token.is_none() {
        tracing::warn!(
            "Export runtime is in development LocalTrusted mode: any local process may submit jobs"
        );
    }

    tokio::spawn(async move {
        lifecycle_clone.run_idle_checker().await;
    });

    while let Ok((stream, peer)) = listener.accept().await {
        tracing::info!("New connection from {}", peer);
        lifecycle.record_activity();

        let lifecycle = lifecycle.clone();
        let runtime = runtime.clone();
        let allowed_origins = allowed_origins.clone();
        let auth_token = auth_token.clone();
        tokio::spawn(async move {
            if let Err(e) =
                handle_connection(stream, peer, lifecycle, runtime, allowed_origins, auth_token).await
            {
                tracing::error!("Connection error from {}: {}", peer, e);
            }
        });
    }

    Ok(())
}

fn is_allowed_origin(origin: &str, allowed: &[String]) -> bool {
    let Ok(url) = url::Url::parse(origin) else {
        return false;
    };

    let Some(host) = url.host_str() else {
        return false;
    };

    let origin_port = url.port().unwrap_or_else(|| match url.scheme() {
        "https" => 443,
        "http" => 80,
        _ => 0,
    });

    allowed.iter().any(|allowed_origin| {
        let Ok(allowed_url) = url::Url::parse(allowed_origin) else {
            return false;
        };

        let allowed_host = allowed_url.host_str().unwrap_or("");
        let allowed_port = allowed_url
            .port()
            .unwrap_or_else(|| match allowed_url.scheme() {
                "https" => 443,
                "http" => 80,
                _ => 0,
            });

        url.scheme() == allowed_url.scheme()
            && (host == allowed_host
                || (allowed_host == "localhost" && (host == "localhost" || host == "127.0.0.1")))
            && origin_port == allowed_port
    })
}

async fn handle_connection(
    stream: TcpStream,
    peer: SocketAddr,
    lifecycle: std::sync::Arc<LifecycleManager>,
    runtime: SharedRuntimeState,
    allowed_origins: Vec<String>,
    expected_token: Option<String>,
) -> Result<()> {
    // Origin validation is enforced here, not "in the browser": a renderer
    // cannot be trusted to validate itself. Clients without an Origin header
    // (native tools) are still subject to the token handshake below.
    tracing::debug!("Accepting connection from {}", peer);
    let ws_stream = tokio_tungstenite::accept_hdr_async(
        stream,
        |req: &Request, response: Response| -> Result<Response, ErrorResponse> {
            if let Some(origin) = req.headers().get("origin").and_then(|v| v.to_str().ok()) {
                if !is_allowed_origin(origin, &allowed_origins) {
                    return Err(Response::builder()
                        .status(403)
                        .body(Some("Forbidden origin".to_string()))
                        .expect("valid 403 response"));
                }
            }
            Ok(response)
        },
    )
    .await?;
    let (mut tx, mut rx) = ws_stream.split();

    let (cmd_tx, mut cmd_rx) = mpsc::channel::<String>(32);
    let (progress_tx, _) = broadcast::channel::<ExportProgress>(64);
    let (completion_tx, _) = broadcast::channel::<String>(1);
    let (log_tx, _) = broadcast::channel::<ExportLog>(64);

    let mut session = Session::new(runtime, expected_token);

    // Forward outbound messages (responses + logs) to WebSocket
    tokio::spawn(async move {
        while let Some(msg) = cmd_rx.recv().await {
            if tx.send(Message::Text(msg)).await.is_err() {
                break;
            }
        }
    });

    // Forward progress messages as WebSocket text
    let cmd_tx_progress = cmd_tx.clone();
    let mut progress_rx = progress_tx.subscribe();
    tokio::spawn(async move {
        while let Ok(progress) = progress_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&ServerMessage::ExportProgress(progress)) {
                if cmd_tx_progress.send(json).await.is_err() {
                    break;
                }
            }
        }
    });

    while let Some(msg) = rx.next().await {
        let msg = msg?;
        lifecycle.record_activity();

        match msg {
            Message::Text(text) => {
                match serde_json::from_str::<ner_protocol::messages::ClientMessage>(&text) {
                    Ok(client_msg) => {
                        let response = session.handle_message(
                            client_msg,
                            progress_tx.clone(),
                            completion_tx.clone(),
                            log_tx.clone(),
                            cmd_tx.clone(),
                            lifecycle.clone(),
                        );
                        if let Some(resp) = response {
                            let json = serde_json::to_string(&resp)?;
                            cmd_tx.send(json).await?;
                        }
                    }
                    Err(e) => {
                        tracing::warn!("Invalid message from {}: {}", peer, e);
                        // Send explicit rejection so the browser doesn't hang
                        let rejection = serde_json::json!({
                            "type": "export_rejected",
                            "job_id": "unknown",
                            "reason": "protocol_validation_error",
                            "message": format!("Invalid message: {}", e),
                            "recoverable": false,
                        });
                        let _ = cmd_tx.send(rejection.to_string()).await;
                    }
                }
            }
            Message::Close(_) => {
                tracing::info!("Connection closed by {}", peer);
                break;
            }
            _ => {}
        }
    }

    tracing::info!("Connection ended with {}", peer);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed() -> Vec<String> {
        vec![
            "http://localhost:3000".to_string(),
            "https://editor.example.com".to_string(),
        ]
    }

    #[test]
    fn allowed_origins_are_accepted() {
        assert!(is_allowed_origin("http://localhost:3000", &allowed()));
        assert!(is_allowed_origin("http://127.0.0.1:3000", &allowed()));
        assert!(is_allowed_origin("https://editor.example.com", &allowed()));
    }

    #[test]
    fn unexpected_origins_are_rejected_before_upgrade() {
        assert!(!is_allowed_origin("http://evil.example", &allowed()));
        assert!(!is_allowed_origin("http://localhost:3001", &allowed()));
        assert!(!is_allowed_origin("https://editor.example.com.evil", &allowed()));
        assert!(!is_allowed_origin("not a url", &allowed()));
    }

    #[test]
    fn origin_check_is_scheme_and_port_sensitive() {
        assert!(!is_allowed_origin("http://editor.example.com", &allowed()));
        assert!(!is_allowed_origin("https://editor.example.com:8443", &allowed()));
    }
}
