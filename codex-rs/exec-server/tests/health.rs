#![cfg(unix)]

mod common;

use codex_app_server_protocol::JSONRPCMessage;
use codex_app_server_protocol::JSONRPCResponse;
use codex_exec_server::InitializeParams;
use codex_exec_server::InitializeResponse;
use common::exec_server::connect_websocket_when_ready;
use common::exec_server::exec_server;
use common::exec_server::exec_server_with_connection_token;
use common::exec_server::websocket_url_with_connection_token;
use pretty_assertions::assert_eq;
use tokio_tungstenite::tungstenite::Error;
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exec_server_serves_readyz_alongside_websocket_endpoint() -> anyhow::Result<()> {
    let mut server = exec_server().await?;
    let http_base_url = server
        .websocket_url()
        .strip_prefix("ws://")
        .expect("websocket URL should use ws://");

    let response = reqwest::get(format!("http://{http_base_url}/readyz")).await?;
    assert_eq!(response.status(), reqwest::StatusCode::OK);

    server.shutdown().await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exec_server_connection_token_allows_matching_websocket_token() -> anyhow::Result<()> {
    let mut server = exec_server_with_connection_token(Some("secret")).await?;
    assert!(
        !server.websocket_url().contains("secret"),
        "printed listen URL should not include the connection token"
    );
    assert_initialize_succeeds(&mut server).await?;

    let http_base_url = server
        .websocket_url()
        .strip_prefix("ws://")
        .expect("websocket URL should use ws://");
    let response = reqwest::get(format!("http://{http_base_url}/readyz")).await?;
    assert_eq!(response.status(), reqwest::StatusCode::OK);

    server.shutdown().await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exec_server_connection_token_rejects_missing_websocket_token() -> anyhow::Result<()> {
    let mut server = exec_server_with_connection_token(Some("secret")).await?;

    let err = connect_websocket_when_ready(server.websocket_url())
        .await
        .expect_err("missing connection token should reject websocket upgrade");
    assert_unauthorized_websocket_error(err);

    server.shutdown().await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exec_server_connection_token_rejects_mismatched_websocket_token() -> anyhow::Result<()> {
    let mut server = exec_server_with_connection_token(Some("secret")).await?;
    let mismatched_url =
        websocket_url_with_connection_token(server.websocket_url(), Some("other"))?;

    let err = connect_websocket_when_ready(&mismatched_url)
        .await
        .expect_err("mismatched connection token should reject websocket upgrade");
    assert_unauthorized_websocket_error(err);

    server.shutdown().await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exec_server_without_connection_token_accepts_websocket() -> anyhow::Result<()> {
    let mut server = exec_server().await?;
    assert_initialize_succeeds(&mut server).await?;

    server.shutdown().await?;
    Ok(())
}

async fn assert_initialize_succeeds(
    server: &mut common::exec_server::ExecServerHarness,
) -> anyhow::Result<()> {
    let initialize_id = server
        .send_request(
            "initialize",
            serde_json::to_value(InitializeParams {
                client_name: "exec-server-health-test".to_string(),
                resume_session_id: None,
            })?,
        )
        .await?;

    let response = server.next_event().await?;
    let JSONRPCMessage::Response(JSONRPCResponse { id, result }) = response else {
        panic!("expected initialize response");
    };
    assert_eq!(id, initialize_id);
    let initialize_response: InitializeResponse = serde_json::from_value(result)?;
    Uuid::parse_str(&initialize_response.session_id)?;
    Ok(())
}

fn assert_unauthorized_websocket_error(err: anyhow::Error) {
    let websocket_error = err
        .downcast_ref::<Error>()
        .expect("websocket rejection should be a tungstenite error");
    let Error::Http(response) = websocket_error else {
        panic!("expected websocket HTTP rejection, got {websocket_error:?}");
    };
    assert_eq!(response.status(), reqwest::StatusCode::UNAUTHORIZED);
}
