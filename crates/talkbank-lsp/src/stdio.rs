//! Bind tower-lsp's protocol lifecycle to transport and process termination.
//!
//! tower-lsp 0.20 closes its service on `exit`, but its transport reader remains
//! parked until another frame or EOF. Observe completed protocol transitions at
//! the service boundary so an editor need not close stdin to stop the process.

use std::task::{Context, Poll};

use tokio::sync::watch;
use tower_lsp::jsonrpc::{Request, Response};
use tower_lsp::{ExitedError, LspService, LspServiceBuilder, Server};
use tower_service::Service;

use crate::backend::Backend;

#[derive(Clone, Copy)]
enum SessionState {
    Running,
    ShutdownCompleted,
    ExitedAfterShutdown,
    ExitedWithoutShutdown,
}

impl SessionState {
    fn complete_shutdown(&mut self) {
        if matches!(self, Self::Running) {
            *self = Self::ShutdownCompleted;
        }
    }

    fn exit(&mut self) {
        *self = match self {
            Self::ShutdownCompleted | Self::ExitedAfterShutdown => Self::ExitedAfterShutdown,
            Self::Running | Self::ExitedWithoutShutdown => Self::ExitedWithoutShutdown,
        };
    }

    fn has_exited(&self) -> bool {
        matches!(
            self,
            Self::ExitedAfterShutdown | Self::ExitedWithoutShutdown
        )
    }
}

struct LifecycleService {
    inner: LspService<Backend>,
    state: watch::Sender<SessionState>,
}

enum LifecycleRequest {
    Shutdown,
    Exit,
}

impl LifecycleRequest {
    fn classify(request: &Request) -> Option<Self> {
        match request.method() {
            "shutdown" if request.id().is_some() => Some(Self::Shutdown),
            "exit" if request.id().is_none() => Some(Self::Exit),
            _ => None,
        }
    }

    fn complete(self, response: Option<&Response>, state: &watch::Sender<SessionState>) {
        match self {
            Self::Shutdown => {
                if response.is_some_and(|reply| reply.error().is_none()) {
                    state.send_modify(SessionState::complete_shutdown);
                }
            }
            Self::Exit => {
                if response.is_none() {
                    state.send_modify(SessionState::exit);
                }
            }
        }
    }
}

impl Service<Request> for LifecycleService {
    type Response = Option<Response>;
    type Error = ExitedError;
    type Future = <LspService<Backend> as Service<Request>>::Future;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let lifecycle = LifecycleRequest::classify(&request);
        let future = self.inner.call(request);
        let Some(lifecycle) = lifecycle else {
            return future;
        };
        let state = self.state.clone();
        Box::pin(async move {
            let response = future.await?;
            lifecycle.complete(response.as_ref(), &state);
            Ok(response)
        })
    }
}

pub(super) async fn serve() -> std::io::Result<()> {
    serve_with(|builder| builder).await
}

pub(super) async fn serve_with(
    configure: impl FnOnce(LspServiceBuilder<Backend>) -> LspServiceBuilder<Backend>,
) -> std::io::Result<()> {
    let (inner, socket) = configure(LspService::build(Backend::new)).finish();
    let (state, mut lifecycle) = watch::channel(SessionState::Running);
    let service = LifecycleService { inner, state };
    let server = Server::new(tokio::io::stdin(), tokio::io::stdout(), socket).serve(service);
    tokio::select! {
        _ = server => {},
        _ = lifecycle.wait_for(SessionState::has_exited) => {},
    }
    // Read the final state even when EOF and exit become ready together.
    match *lifecycle.borrow() {
        SessionState::ExitedWithoutShutdown => Err(std::io::Error::other(
            "LSP exit received without a successful shutdown request",
        )),
        SessionState::Running
        | SessionState::ShutdownCompleted
        | SessionState::ExitedAfterShutdown => Ok(()),
    }
}
