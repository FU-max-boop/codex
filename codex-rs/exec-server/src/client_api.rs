use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use futures::future::BoxFuture;

use crate::ExecServerError;
use crate::HttpRequestParams;
use crate::HttpRequestResponse;
use crate::HttpResponseBodyStream;

pub(crate) const DEFAULT_REMOTE_EXEC_SERVER_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub(crate) const DEFAULT_REMOTE_EXEC_SERVER_INITIALIZE_TIMEOUT: Duration = Duration::from_secs(10);

/// Connection options for any exec-server client transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecServerClientConnectOptions {
    pub client_name: String,
    pub initialize_timeout: Duration,
    pub resume_session_id: Option<String>,
}

/// WebSocket connection arguments for a remote exec-server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteExecServerConnectArgs {
    pub websocket_url: WebSocketUrl,
    pub client_name: String,
    pub connect_timeout: Duration,
    pub initialize_timeout: Duration,
    pub resume_session_id: Option<String>,
}

/// Stdio connection arguments for a command-backed exec-server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StdioExecServerConnectArgs {
    pub command: StdioExecServerCommand,
    pub client_name: String,
    pub initialize_timeout: Duration,
    pub resume_session_id: Option<String>,
}

/// Structured process command used to start an exec-server over stdio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StdioExecServerCommand {
    pub program: String,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
    pub cwd: Option<PathBuf>,
}

/// Parameters used to connect to a remote exec-server environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExecServerTransportParams {
    WebSocketUrl {
        websocket_url: WebSocketUrl,
        connect_timeout: Duration,
        initialize_timeout: Duration,
    },
    #[allow(dead_code)]
    StdioCommand {
        command: StdioExecServerCommand,
        initialize_timeout: Duration,
    },
}

/// WebSocket URL that redacts query params from debug output.
#[derive(Clone, PartialEq, Eq)]
pub struct WebSocketUrl(String);

impl WebSocketUrl {
    /// Returns the raw websocket URL, including any required query params.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for WebSocketUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("WebSocketUrl")
            .field(&websocket_url_without_query(self.as_str()))
            .finish()
    }
}

impl From<String> for WebSocketUrl {
    fn from(websocket_url: String) -> Self {
        Self(websocket_url)
    }
}

impl ExecServerTransportParams {
    pub(crate) fn websocket_url(websocket_url: impl Into<WebSocketUrl>) -> Self {
        Self::WebSocketUrl {
            websocket_url: websocket_url.into(),
            connect_timeout: DEFAULT_REMOTE_EXEC_SERVER_CONNECT_TIMEOUT,
            initialize_timeout: DEFAULT_REMOTE_EXEC_SERVER_INITIALIZE_TIMEOUT,
        }
    }
}

pub(crate) fn websocket_url_without_query(websocket_url: &str) -> String {
    let Ok(mut websocket_url) = reqwest::Url::parse(websocket_url) else {
        return websocket_url.split_once('?').map_or_else(
            || websocket_url.to_string(),
            |(url, _query)| url.to_string(),
        );
    };
    websocket_url.set_query(None);
    websocket_url.to_string()
}

/// Sends HTTP requests through a runtime-selected transport.
///
/// This is the HTTP capability counterpart to [`crate::ExecBackend`]. Callers
/// use it when they need environment-owned network requests but should not
/// depend on the concrete connection type or how that connection is established.
pub trait HttpClient: Send + Sync {
    /// Perform an HTTP request and buffer the response body.
    fn http_request(
        &self,
        params: HttpRequestParams,
    ) -> BoxFuture<'_, Result<HttpRequestResponse, ExecServerError>>;

    /// Perform an HTTP request and return a streamed body handle.
    fn http_request_stream(
        &self,
        params: HttpRequestParams,
    ) -> BoxFuture<'_, Result<(HttpRequestResponse, HttpResponseBodyStream), ExecServerError>>;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use pretty_assertions::assert_eq;

    use super::ExecServerTransportParams;
    use super::RemoteExecServerConnectArgs;
    use super::websocket_url_without_query;

    #[test]
    fn websocket_url_without_query_removes_connection_token() {
        assert_eq!(
            websocket_url_without_query("ws://127.0.0.1:4512/?token=secret"),
            "ws://127.0.0.1:4512/"
        );
    }

    #[test]
    fn websocket_url_without_query_falls_back_for_invalid_url() {
        assert_eq!(
            websocket_url_without_query("not a websocket URL?token=secret"),
            "not a websocket URL"
        );
    }

    #[test]
    fn websocket_connect_debug_output_redacts_query() {
        let args = RemoteExecServerConnectArgs {
            websocket_url: "ws://127.0.0.1:4512/?token=secret".to_string().into(),
            client_name: "client".to_string(),
            connect_timeout: Duration::from_secs(1),
            initialize_timeout: Duration::from_secs(1),
            resume_session_id: None,
        };
        let transport = ExecServerTransportParams::WebSocketUrl {
            websocket_url: args.websocket_url.clone(),
            connect_timeout: args.connect_timeout,
            initialize_timeout: args.initialize_timeout,
        };

        let args_debug = format!("{args:?}");
        let transport_debug = format!("{transport:?}");

        assert!(args_debug.contains("ws://127.0.0.1:4512/"));
        assert!(transport_debug.contains("ws://127.0.0.1:4512/"));
        assert!(!args_debug.contains("secret"));
        assert!(!transport_debug.contains("secret"));
    }
}
