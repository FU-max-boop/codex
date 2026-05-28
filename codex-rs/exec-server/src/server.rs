mod file_system_handler;
mod handler;
mod process_handler;
mod processor;
mod registry;
mod session_registry;
mod transport;

pub(crate) use handler::ExecServerHandler;
pub(crate) use processor::ConnectionProcessor;
pub use transport::DEFAULT_LISTEN_URL;
pub use transport::ExecServerListenUrlParseError;

use crate::ExecServerRuntimePaths;

/// Pre-shared token required by direct websocket exec-server clients.
pub struct DirectWebSocketConnectionToken(String);

impl DirectWebSocketConnectionToken {
    pub fn new(token: String) -> Self {
        Self(token)
    }
}

pub async fn run_main(
    listen_url: &str,
    runtime_paths: ExecServerRuntimePaths,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    transport::run_transport(
        listen_url,
        transport::DirectWebSocketAuth::Unauthenticated,
        runtime_paths,
    )
    .await
}

pub async fn run_main_with_connection_token(
    listen_url: &str,
    connection_token: DirectWebSocketConnectionToken,
    runtime_paths: ExecServerRuntimePaths,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    transport::run_transport(
        listen_url,
        transport::DirectWebSocketAuth::ConnectionToken(connection_token.0),
        runtime_paths,
    )
    .await
}
