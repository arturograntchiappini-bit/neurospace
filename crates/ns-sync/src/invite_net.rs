//! The invite over iroh: a temporary endpoint hosts one exchange, the joiner dials its derived id.
//! The endpoint is separate from the sync engine and never touches the sync state (spec 5.2, 5.3).

use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use iroh::endpoint::{Connection, RecvStream, SendStream, VarInt};
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::{Endpoint, EndpointAddr, SecretKey};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::Notify;
use tokio::time::{timeout, timeout_at};

use crate::error::{Result, SyncError};
use crate::invite_code::InviteCode;
use crate::invite_exchange::{
    INVITE_IDLE_TIMEOUT, InvitePayload, host_exchange_with_idle, redeem_exchange,
};
use crate::net::{bind_endpoint, net_error};
use crate::state::{NetConfig, NetMode};

/// The protocol name of the invite exchange.
pub const INVITE_ALPN: &[u8] = b"neurospace/invite/1";
/// How long an invite stays valid.
pub const INVITE_LIFETIME: Duration = Duration::from_secs(600);
/// How long the joiner dials before it reports that no invite was found.
pub const REDEEM_TIMEOUT: Duration = Duration::from_secs(30);

/// A whole exchange, on either side, may take this long.
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(30);
/// In `internet` mode the code is shown once a relay is known, or after this long.
const RELAY_WAIT: Duration = Duration::from_secs(5);
/// Iroh does not retry a dial and fails fast right after the host starts, so the joiner retries.
const RETRY_EVERY: Duration = Duration::from_secs(1);
/// After the exchange the host waits this long for the joiner to close first, so no byte is cut off.
const CLOSE_GRACE: Duration = Duration::from_secs(2);
/// Budget for shutting down the router and its runtime on cancel or drop.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(2);
const RUNTIME_GRACE: Duration = Duration::from_secs(1);
const CLOSE_DONE: VarInt = VarInt::from_u32(0);

/// Where an invite stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InviteState {
    /// The invite is open and nobody used it yet.
    Waiting,
    /// A device redeemed the code; the invite is over.
    Joined,
    /// Someone sent a wrong code; the invite was cancelled.
    WrongCode,
    /// The lifetime passed.
    Expired,
    /// The inviter cancelled.
    Cancelled,
    /// The exchange failed after the joiner had started it; the text never holds a secret.
    Failed(String),
}

/// What the host's acceptor and its end-of-invite task share.
struct Shared {
    code: InviteCode,
    payload: InvitePayload,
    /// One exchange at a time; a second connection waits for its turn.
    turn: tokio::sync::Mutex<()>,
    /// Wakes the end-of-invite task.
    wake: Notify,
    /// How the invite ended; set once, by whoever ends it first.
    outcome: Mutex<Option<InviteState>>,
    /// What `state` reports: the outcome, but only once the endpoint is closed.
    state: Mutex<InviteState>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn new(code: InviteCode, payload: InvitePayload) -> Arc<Shared> {
        Arc::new(Shared {
            code,
            payload,
            turn: tokio::sync::Mutex::new(()),
            wake: Notify::new(),
            outcome: Mutex::new(None),
            state: Mutex::new(InviteState::Waiting),
        })
    }

    /// Records how the invite ended; `false` when it had already ended.
    fn claim(&self, outcome: InviteState) -> bool {
        let mut slot = locked(&self.outcome);
        slot.is_none() && slot.replace(outcome).is_none()
    }

    fn is_over(&self) -> bool {
        locked(&self.outcome).is_some()
    }

    /// Makes the outcome visible; called once the endpoint is closed, so a joiner who sees it dials nothing.
    fn publish(&self) {
        if let Some(outcome) = locked(&self.outcome).clone() {
            *locked(&self.state) = outcome;
        }
    }

    /// Runs one exchange on an accepted connection. `InviteNoAttempt` means nothing was received.
    async fn serve(&self, conn: &Connection) -> Result<()> {
        let started = tokio::time::Instant::now();
        let idle_deadline = started + INVITE_IDLE_TIMEOUT;
        let run = async {
            let opened = timeout_at(idle_deadline, conn.accept_bi()).await;
            let Ok(Ok((send, recv))) = opened else {
                return Err(SyncError::InviteNoAttempt);
            };
            let mut stream = Duplex { recv, send };
            host_exchange_with_idle(&mut stream, &self.code, &self.payload, idle_deadline).await?;
            let _ = stream.shutdown().await;
            Ok(())
        };
        timeout_at(started + EXCHANGE_TIMEOUT, run)
            .await
            .unwrap_or_else(|_| Err(SyncError::Invite("the exchange timed out".to_string())))
    }

    /// A spent attempt ends the invite; an idle connection leaves it waiting.
    fn settle(&self, result: Result<()>) {
        let outcome = match result {
            Ok(()) => InviteState::Joined,
            Err(SyncError::InviteNoAttempt) => return,
            Err(SyncError::InviteWrongCode) => InviteState::WrongCode,
            Err(SyncError::Invite(reason)) => InviteState::Failed(reason),
            Err(other) => InviteState::Failed(other.to_string()),
        };
        if self.claim(outcome) {
            self.wake.notify_one();
        }
    }
}

/// The two halves of a QUIC stream as one reader and writer.
struct Duplex {
    recv: RecvStream,
    send: SendStream,
}

impl AsyncRead for Duplex {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        AsyncRead::poll_read(Pin::new(&mut self.recv), cx, buf)
    }
}

impl AsyncWrite for Duplex {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        AsyncWrite::poll_write(Pin::new(&mut self.send), cx, data)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        AsyncWrite::poll_flush(Pin::new(&mut self.send), cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        AsyncWrite::poll_shutdown(Pin::new(&mut self.send), cx)
    }
}

struct InviteAcceptor(Arc<Shared>);

impl std::fmt::Debug for InviteAcceptor {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("InviteAcceptor").finish_non_exhaustive()
    }
}

impl ProtocolHandler for InviteAcceptor {
    async fn accept(&self, conn: Connection) -> std::result::Result<(), AcceptError> {
        let shared = &self.0;
        let _turn = shared.turn.lock().await;
        if shared.is_over() {
            conn.close(CLOSE_DONE, b"ended");
            return Ok(());
        }
        let result = shared.serve(&conn).await;
        if result.is_ok() {
            let _ = timeout(CLOSE_GRACE, conn.closed()).await;
        }
        conn.close(CLOSE_DONE, b"done");
        shared.settle(result);
        Ok(())
    }
}

/// The invite endpoints never take the engine's fixed port.
fn invite_config(config: &NetConfig) -> NetConfig {
    NetConfig {
        bind_port: None,
        ..config.clone()
    }
}

fn refuse_tokio_thread() -> Result<()> {
    if Handle::try_current().is_ok() {
        return Err(SyncError::Net(
            "an invite cannot be hosted or redeemed on a tokio thread".to_string(),
        ));
    }
    Ok(())
}

fn runtime(workers: usize) -> Result<Runtime> {
    Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .build()
        .map_err(net_error)
}

/// Ends the invite when it is told to or when its lifetime passes, then closes the endpoint.
async fn end_invite(router: Router, shared: Arc<Shared>, lifetime: Duration) {
    tokio::select! {
        () = shared.wake.notified() => {}
        () = tokio::time::sleep(lifetime) => { shared.claim(InviteState::Expired); }
    }
    let _ = timeout(SHUTDOWN_GRACE, router.shutdown()).await;
    shared.publish();
}

/// A temporary iroh endpoint that serves one invite code until it is used, spent, cancelled or expired.
///
/// `start`, `cancel` and `Drop` block on the runtime, so the host calls them from a plain thread:
/// `start` refuses to run on a tokio thread, and there `cancel` and `Drop` only detach the runtime.
pub struct InviteHost {
    runtime: Option<Runtime>,
    endpoint: Endpoint,
    router: Router,
    shared: Arc<Shared>,
    expires_at: Instant,
}

impl InviteHost {
    /// Generates a code and starts hosting it for [`INVITE_LIFETIME`]. Returns once the endpoint is bound
    /// and, in `internet` mode, a relay is known or 5 s passed. The network mode and mDNS follow `config`;
    /// its fixed port is ignored.
    ///
    /// # Errors
    /// `Net` when the endpoint cannot start or on a tokio thread; no randomness for the code.
    pub fn start(payload: InvitePayload, config: &NetConfig) -> Result<(InviteHost, InviteCode)> {
        Self::start_with_lifetime(payload, config, INVITE_LIFETIME)
    }

    pub(crate) fn start_with_lifetime(
        payload: InvitePayload,
        config: &NetConfig,
        lifetime: Duration,
    ) -> Result<(InviteHost, InviteCode)> {
        refuse_tokio_thread()?;
        let code = InviteCode::generate()?;
        let runtime = runtime(2)?;
        let shared = Shared::new(code.clone(), payload);
        let key = SecretKey::from_bytes(&code.rendezvous_key());
        let bound = runtime.block_on(host_endpoint(key, config, &shared));
        let (endpoint, router) = match bound {
            Ok(parts) => parts,
            Err(error) => {
                runtime.shutdown_timeout(RUNTIME_GRACE);
                return Err(error);
            }
        };
        runtime.spawn(end_invite(router.clone(), shared.clone(), lifetime));
        let host = InviteHost {
            runtime: Some(runtime),
            endpoint,
            router,
            shared,
            expires_at: Instant::now() + lifetime,
        };
        Ok((host, code))
    }

    /// Where the invite stands. A finished invite shows `Waiting` until its endpoint is closed.
    pub fn state(&self) -> InviteState {
        locked(&self.shared.state).clone()
    }

    /// When the invite expires.
    pub fn expires_at(&self) -> Instant {
        self.expires_at
    }

    /// The addresses the endpoint listens on; tests hand them to the joiner as hints.
    pub fn addrs(&self) -> Vec<SocketAddr> {
        self.endpoint.addr().ip_addrs().copied().collect()
    }

    /// Ends a waiting invite and closes its endpoint; blocks at most 2 s. Safe to call again.
    pub fn cancel(&mut self) {
        self.shared.claim(InviteState::Cancelled);
        let Some(runtime) = self.runtime.take() else {
            return;
        };
        if Handle::try_current().is_ok() {
            self.shared.publish();
            return runtime.shutdown_background();
        }
        let deadline = Instant::now() + SHUTDOWN_GRACE;
        let stopping = async { timeout(SHUTDOWN_GRACE, self.router.shutdown()).await };
        let _ = runtime.block_on(stopping);
        runtime.shutdown_timeout(deadline.saturating_duration_since(Instant::now()));
        self.shared.publish();
    }
}

impl Drop for InviteHost {
    fn drop(&mut self) {
        self.cancel();
    }
}

async fn host_endpoint(
    key: SecretKey,
    config: &NetConfig,
    shared: &Arc<Shared>,
) -> Result<(Endpoint, Router)> {
    let endpoint = bind_endpoint(key, &invite_config(config), &[INVITE_ALPN]).await?;
    let router = Router::builder(endpoint.clone())
        .accept(INVITE_ALPN, InviteAcceptor(shared.clone()))
        .spawn();
    if matches!(config.mode, NetMode::Internet) {
        let _ = timeout(RELAY_WAIT, endpoint.online()).await;
    }
    Ok((endpoint, router))
}

/// How the joiner reaches an invite and what it may wait for.
#[derive(Clone, Debug)]
pub struct RedeemOptions {
    /// The network mode and mDNS setting of the joiner; its fixed port is ignored.
    pub config: NetConfig,
    /// Direct addresses of the host, for tests; the app and the CLI pass none.
    pub hints: Vec<SocketAddr>,
    /// How long to keep dialling before `InviteNotFound`.
    pub timeout: Duration,
}

/// Redeems `code`: dials the invite for up to `options.timeout`, runs the exchange and returns the payload.
/// Blocking, on its own runtime; refuses to run on a tokio thread.
///
/// # Errors
/// `InviteNotFound` when nobody answers, `InviteWrongCode` when the host rejects the code, `Invite` or
/// `Net` for any other failure.
pub fn redeem(code: &InviteCode, options: &RedeemOptions) -> Result<InvitePayload> {
    refuse_tokio_thread()?;
    let runtime = runtime(1)?;
    let result = runtime.block_on(redeem_async(code, options));
    runtime.shutdown_timeout(RUNTIME_GRACE);
    result
}

async fn redeem_async(code: &InviteCode, options: &RedeemOptions) -> Result<InvitePayload> {
    let config = invite_config(&options.config);
    let endpoint = bind_endpoint(SecretKey::generate(), &config, &[]).await?;
    let result = match dial_until_found(&endpoint, code, options).await {
        Ok(conn) => {
            let result = exchange(&conn, code).await;
            conn.close(CLOSE_DONE, b"done");
            result
        }
        Err(error) => Err(error),
    };
    // A close that never finishes must not hold the joiner past its own result.
    let _ = timeout(SHUTDOWN_GRACE, endpoint.close()).await;
    result
}

/// Dials the rendezvous id every second until a connection opens or `options.timeout` passes.
async fn dial_until_found(
    endpoint: &Endpoint,
    code: &InviteCode,
    options: &RedeemOptions,
) -> Result<Connection> {
    let id = SecretKey::from_bytes(&code.rendezvous_key()).public();
    let hints = options.hints.iter().copied();
    let target = hints.fold(EndpointAddr::new(id), EndpointAddr::with_ip_addr);
    let deadline = tokio::time::Instant::now() + options.timeout;
    loop {
        let dial = endpoint.connect(target.clone(), INVITE_ALPN);
        if let Ok(Ok(conn)) = tokio::time::timeout_at(deadline, dial).await {
            return Ok(conn);
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Err(SyncError::InviteNotFound);
        }
        tokio::time::sleep_until(deadline.min(now + RETRY_EVERY)).await;
    }
}

async fn exchange(conn: &Connection, code: &InviteCode) -> Result<InvitePayload> {
    let run = async {
        let (send, recv) = conn.open_bi().await.map_err(net_error)?;
        redeem_exchange(&mut Duplex { recv, send }, code).await
    };
    timeout(EXCHANGE_TIMEOUT, run)
        .await
        .unwrap_or_else(|_| Err(SyncError::Invite("the exchange timed out".to_string())))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use std::time::{Duration, Instant};

    use iroh::{EndpointAddr, SecretKey};

    use super::*;
    use crate::state::{NetConfig, NetMode};

    const TICKET: &str = "ns1/0101010101010101010101010101010101010101010101010101010101010101/0202020202020202020202020202020202020202020202020202020202020202";

    fn lan() -> NetConfig {
        NetConfig {
            mode: NetMode::Lan,
            bind_port: None,
            mdns: false,
        }
    }

    fn payload() -> InvitePayload {
        InvitePayload {
            ticket: TICKET.parse().unwrap(),
            vault_name: "Team notes".into(),
        }
    }

    fn host() -> (InviteHost, InviteCode) {
        InviteHost::start(payload(), &lan()).unwrap()
    }

    fn options(host: &InviteHost, secs: u64) -> RedeemOptions {
        RedeemOptions {
            config: lan(),
            hints: host.addrs(),
            timeout: Duration::from_secs(secs),
        }
    }

    fn wait_for(host: &InviteHost, wanted: &InviteState) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while host.state() != *wanted && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(host.state(), *wanted);
    }

    #[test]
    fn should_report_a_failure_without_repeating_the_invite_failed_prefix() {
        let shared = Shared::new(InviteCode::generate().unwrap(), payload());
        shared.settle(Err(SyncError::Invite("the connection failed".into())));
        shared.publish();
        let state = locked(&shared.state).clone();
        assert_eq!(state, InviteState::Failed("the connection failed".into()));
    }

    #[test]
    fn should_redeem_a_code_in_process() {
        let (host, code) = host();
        let got = redeem(&code, &options(&host, 10)).unwrap();
        assert_eq!(got.ticket.to_string(), TICKET);
        assert_eq!(got.vault_name, "Team notes");
        wait_for(&host, &InviteState::Joined);
    }

    #[test]
    fn should_cancel_after_one_wrong_attempt() {
        let (host, code) = host();
        let wrong: InviteCode = format!("{}-abandon-zoo", code.nameplate()).parse().unwrap();
        assert_ne!(wrong.password(), code.password());
        let err = redeem(&wrong, &options(&host, 10)).unwrap_err();
        assert!(matches!(err, SyncError::InviteWrongCode), "{err:?}");
        wait_for(&host, &InviteState::WrongCode);
        let err = redeem(&code, &options(&host, 2)).unwrap_err();
        assert!(matches!(err, SyncError::InviteNotFound), "{err:?}");
    }

    /// Connects to the host and closes without sending anything.
    fn idle_connection(host: &InviteHost, code: &InviteCode) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let endpoint = crate::net::bind_endpoint(SecretKey::generate(), &lan(), &[])
                .await
                .unwrap();
            let id = SecretKey::from_bytes(&code.rendezvous_key()).public();
            let target = host
                .addrs()
                .into_iter()
                .fold(EndpointAddr::new(id), EndpointAddr::with_ip_addr);
            let conn = endpoint.connect(target, INVITE_ALPN).await.unwrap();
            conn.close(0u32.into(), b"idle");
            endpoint.close().await;
        });
    }

    #[test]
    fn should_not_spend_the_attempt_on_an_idle_connection() {
        let (host, code) = host();
        idle_connection(&host, &code);
        assert_eq!(host.state(), InviteState::Waiting);
        redeem(&code, &options(&host, 10)).unwrap();
        wait_for(&host, &InviteState::Joined);
    }

    /// Connects to the host, opens a stream and resets it before sending any byte.
    fn reset_before_first_byte(host: &InviteHost, code: &InviteCode) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let endpoint = crate::net::bind_endpoint(SecretKey::generate(), &lan(), &[])
                .await
                .unwrap();
            let id = SecretKey::from_bytes(&code.rendezvous_key()).public();
            let target = host
                .addrs()
                .into_iter()
                .fold(EndpointAddr::new(id), EndpointAddr::with_ip_addr);
            let conn = endpoint.connect(target, INVITE_ALPN).await.unwrap();
            let (mut send, _recv) = conn.open_bi().await.unwrap();
            send.reset(1u32.into()).unwrap();
            let _ = timeout(Duration::from_secs(5), conn.closed()).await;
            endpoint.close().await;
        });
    }

    #[test]
    fn should_not_spend_the_attempt_on_a_reset_stream() {
        let (host, code) = host();
        reset_before_first_byte(&host, &code);
        assert_eq!(host.state(), InviteState::Waiting);
        redeem(&code, &options(&host, 10)).unwrap();
        wait_for(&host, &InviteState::Joined);
    }

    #[test]
    fn should_expire() {
        let (host, code) =
            InviteHost::start_with_lifetime(payload(), &lan(), Duration::from_secs(1)).unwrap();
        wait_for(&host, &InviteState::Expired);
        let err = redeem(&code, &options(&host, 1)).unwrap_err();
        assert!(matches!(err, SyncError::InviteNotFound), "{err:?}");
    }

    #[test]
    fn should_report_not_found_for_an_unknown_nameplate() {
        let code = InviteCode::generate().unwrap();
        let none = RedeemOptions {
            config: lan(),
            hints: Vec::new(),
            timeout: Duration::from_secs(2),
        };
        let started = Instant::now();
        let err = redeem(&code, &none).unwrap_err();
        assert!(matches!(err, SyncError::InviteNotFound), "{err:?}");
        assert!(started.elapsed() >= Duration::from_secs(2));
    }

    #[test]
    fn should_report_cancelled_after_cancel() {
        let (mut host, _code) = host();
        host.cancel();
        assert_eq!(host.state(), InviteState::Cancelled);
    }

    #[test]
    fn should_stop_quickly_when_dropped() {
        let (host, _code) = host();
        let started = Instant::now();
        drop(host);
        assert!(started.elapsed() < Duration::from_millis(2500));
    }
}
