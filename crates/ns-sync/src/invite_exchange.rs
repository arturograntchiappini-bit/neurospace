//! The invite exchange: a SPAKE2 password handshake over any byte stream, then the ticket.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use serde::{Deserialize, Serialize};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::{Instant, timeout_at};

use crate::error::{Result, SyncError};
use crate::invite_code::InviteCode;
use crate::state::random_bytes;
use crate::ticket::Ticket;

/// Largest frame of the invite exchange, in bytes.
pub const INVITE_FRAME_MAX: usize = 4096;

/// How long the inviter waits for the joiner's first message before giving up on it.
pub const INVITE_IDLE_TIMEOUT: Duration = Duration::from_secs(10);

/// What the inviter hands over: the group ticket and the name of the shared vault.
#[derive(Clone, PartialEq, Eq)]
pub struct InvitePayload {
    /// The group ticket; a password in itself.
    pub ticket: Ticket,
    /// The vault name as the inviter wrote it; may be empty (the caller maps that to «Shared
    /// vault») and must be sanitised before use.
    pub vault_name: String,
}

/// The vault's folder name for the invite payload; empty when the folder cannot be resolved.
pub fn vault_display_name(root: &Path) -> String {
    // Canonical first, so `.` or a path with `..` still has a last component.
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    root.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl fmt::Debug for InvitePayload {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("InvitePayload")
            .field("ticket", &"<redacted>")
            .field("vault_name", &self.vault_name)
            .finish()
    }
}

/// Inviter side: proves knowledge of `code`, then sends `payload` encrypted under the agreed key.
///
/// A wrong code from the joiner ends with [`SyncError::InviteWrongCode`] and nothing else sent.
///
/// Attempt contract: [`SyncError::InviteNoAttempt`] means the joiner sent no byte within
/// [`INVITE_IDLE_TIMEOUT`] (or closed or reset the stream before sending one), so the invite is
/// unspent. Any other result after a byte arrived means the attempt was spent.
pub async fn host_exchange<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    code: &InviteCode,
    payload: &InvitePayload,
) -> Result<()> {
    host_exchange_with_idle(stream, code, payload, Instant::now() + INVITE_IDLE_TIMEOUT).await
}

/// Same as [`host_exchange`], sharing an existing `idle_deadline` from connection accept.
pub(crate) async fn host_exchange_with_idle<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    code: &InviteCode,
    payload: &InvitePayload,
    idle_deadline: Instant,
) -> Result<()> {
    if payload.vault_name.len() > MAX_VAULT_NAME {
        return Err(invite("vault name too long"));
    }
    let key = host_handshake(stream, code, idle_deadline)
        .await
        .map_err(spent_probe)?;
    write_frame(stream, confirmation(&key, INVITER_LABEL).as_bytes()).await?;
    let wire = Wire {
        ticket: payload.ticket.to_string(),
        vault_name: payload.vault_name.clone(),
    };
    let json = serde_json::to_vec(&wire).map_err(|_| invite("payload cannot be encoded"))?;
    send_payload(stream, &key, &json).await
}

/// Joiner side: proves knowledge of `code`, then receives and validates the payload.
pub async fn redeem_exchange<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    code: &InviteCode,
) -> Result<InvitePayload> {
    let (state, message) = start(code);
    write_frame(stream, &message).await?;
    let theirs = next_frame(stream, "the inviter closed the connection").await?;
    let key = finish(state, &theirs)?;
    write_frame(stream, confirmation(&key, JOINER_LABEL).as_bytes()).await?;
    // The inviter closes on a wrong code; QUIC may show that as a reset rather than a clean end.
    let sent = match read_frame(stream).await {
        Err(SyncError::Invite(_)) => None,
        other => other?,
    };
    if !confirmed(sent.as_deref(), &key, INVITER_LABEL) {
        return Err(SyncError::InviteWrongCode);
    }
    let sealed = next_frame(stream, "the inviter closed the connection").await?;
    let wire: Wire = serde_json::from_slice(&open(&key, &sealed)?)
        .map_err(|_| invite("payload is malformed"))?;
    if wire.vault_name.len() > MAX_VAULT_NAME {
        return Err(invite("vault name too long"));
    }
    Ok(InvitePayload {
        ticket: wire.ticket.parse()?,
        vault_name: wire.vault_name,
    })
}

/// Longest vault name accepted from the inviter, in bytes.
const MAX_VAULT_NAME: usize = 1024;
const JOINER_LABEL: &[u8] = b"ns-invite-confirm-joiner";
const INVITER_LABEL: &[u8] = b"ns-invite-confirm-inviter";
const PAYLOAD_CONTEXT: &str = "ns-invite-payload-v1";
const NONCE_LEN: usize = 12;

/// The JSON the inviter encrypts.
#[derive(Serialize, Deserialize)]
struct Wire {
    ticket: String,
    #[serde(default)]
    vault_name: String,
}

/// A byte arrived but the exchange broke before the joiner proved the code (malformed or cut-off
/// messages): that is a wrong attempt (spec 5.3), not a failure with a reason of its own.
fn spent_probe(error: SyncError) -> SyncError {
    match error {
        SyncError::Invite(_) | SyncError::Protocol(_) => SyncError::InviteWrongCode,
        other => other,
    }
}

fn invite(why: &str) -> SyncError {
    SyncError::Invite(why.to_string())
}

fn start(code: &InviteCode) -> (Spake2<Ed25519Group>, Vec<u8>) {
    let identity = format!("ns-invite-v1/{}", code.nameplate());
    Spake2::<Ed25519Group>::start_symmetric(
        &Password::new(code.password().as_bytes()),
        &Identity::new(identity.as_bytes()),
    )
}

fn finish(state: Spake2<Ed25519Group>, theirs: &[u8]) -> Result<[u8; 32]> {
    let key = state
        .finish(theirs)
        .map_err(|_| invite("key agreement failed"))?;
    key.try_into().map_err(|_| invite("key agreement failed"))
}

fn confirmation(key: &[u8; 32], label: &[u8]) -> blake3::Hash {
    blake3::keyed_hash(key, label)
}

/// Constant-time check (`blake3::Hash` equality) of a received confirmation frame.
fn confirmed(frame: Option<&[u8]>, key: &[u8; 32], label: &[u8]) -> bool {
    let Some(Ok(bytes)) = frame.map(<[u8; 32]>::try_from) else {
        return false;
    };
    blake3::Hash::from(bytes) == confirmation(key, label)
}

/// Inviter half of the handshake; returns the shared key once the joiner proved the code.
async fn host_handshake<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    code: &InviteCode,
    idle_deadline: Instant,
) -> Result<[u8; 32]> {
    let theirs = read_first_frame(stream, idle_deadline).await?;
    let (state, message) = start(code);
    write_frame(stream, &message).await?;
    let key = finish(state, &theirs)?;
    let sent = read_frame(stream).await?;
    if !confirmed(sent.as_deref(), &key, JOINER_LABEL) {
        let _ = stream.shutdown().await;
        return Err(SyncError::InviteWrongCode);
    }
    Ok(key)
}

fn cipher(key: &[u8; 32]) -> ChaCha20Poly1305 {
    ChaCha20Poly1305::new(&blake3::derive_key(PAYLOAD_CONTEXT, key).into())
}

/// Sends `nonce || ciphertext` as one frame.
async fn send_payload<W: AsyncWrite + Unpin>(
    stream: &mut W,
    key: &[u8; 32],
    plain: &[u8],
) -> Result<()> {
    let nonce = random_bytes::<NONCE_LEN>()?;
    let sealed = cipher(key)
        .encrypt(&nonce.into(), plain)
        .map_err(|_| invite("payload cannot be encrypted"))?;
    write_frame(stream, &[nonce.as_slice(), &sealed].concat()).await
}

fn open(key: &[u8; 32], frame: &[u8]) -> Result<Vec<u8>> {
    let (nonce, sealed) = frame
        .split_at_checked(NONCE_LEN)
        .ok_or_else(|| invite("payload is too short"))?;
    cipher(key)
        .decrypt(Nonce::from_slice(nonce), sealed)
        .map_err(|_| invite("payload failed authentication"))
}

async fn write_frame<W: AsyncWrite + Unpin>(stream: &mut W, body: &[u8]) -> Result<()> {
    let len = u32::try_from(body.len())
        .ok()
        .filter(|_| body.len() <= INVITE_FRAME_MAX)
        .ok_or_else(|| SyncError::Protocol("invite frame too large".into()))?;
    let io = |_| SyncError::Invite("the connection failed".into());
    stream.write_all(&len.to_be_bytes()).await.map_err(io)?;
    stream.write_all(body).await.map_err(io)?;
    stream.flush().await.map_err(io)
}

/// Reads the joiner's first frame before `idle_deadline`.
/// Timeout, clean EOF, or an IO/reset error before the first byte mean no attempt was made.
async fn read_first_frame<R: AsyncRead + Unpin>(
    stream: &mut R,
    idle_deadline: Instant,
) -> Result<Vec<u8>> {
    let mut first = [0u8; 1];
    let Ok(Ok(1)) = timeout_at(idle_deadline, stream.read(&mut first)).await else {
        return Err(SyncError::InviteNoAttempt);
    };
    timeout_at(idle_deadline, read_frame_after_first(stream, first[0]))
        .await
        .unwrap_or_else(|_| Err(invite("the exchange timed out")))
}

/// Reads one frame; `None` when the stream ended before its first byte.
async fn read_frame<R: AsyncRead + Unpin>(stream: &mut R) -> Result<Option<Vec<u8>>> {
    let io = |_| SyncError::Invite("the connection failed".into());
    let mut first = [0u8; 1];
    if stream.read(&mut first).await.map_err(io)? == 0 {
        return Ok(None);
    }
    read_frame_after_first(stream, first[0]).await.map(Some)
}

/// Reads the rest of a frame whose first length byte was already received.
async fn read_frame_after_first<R: AsyncRead + Unpin>(
    stream: &mut R,
    first: u8,
) -> Result<Vec<u8>> {
    let io = |_| SyncError::Invite("the connection failed".into());
    let mut prefix = [first, 0, 0, 0];
    stream.read_exact(&mut prefix[1..]).await.map_err(io)?;
    let len = u32::from_be_bytes(prefix) as usize;
    if len > INVITE_FRAME_MAX {
        return Err(SyncError::Protocol(format!(
            "invite frame of {len} bytes exceeds the limit of {INVITE_FRAME_MAX}"
        )));
    }
    // `take` grows the buffer as bytes arrive: a peer cannot make us allocate `len` up front.
    let mut body = Vec::new();
    stream
        .take(len as u64)
        .read_to_end(&mut body)
        .await
        .map_err(io)?;
    if body.len() < len {
        return Err(SyncError::Protocol("invite frame cut short".into()));
    }
    Ok(body)
}

/// Like [`read_frame`], but a closed stream is an error with `closed` as its reason.
async fn next_frame<R: AsyncRead + Unpin>(stream: &mut R, closed: &str) -> Result<Vec<u8>> {
    read_frame(stream).await?.ok_or_else(|| invite(closed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{copy, duplex, split};

    const TICKET: &str = "ns1/0101010101010101010101010101010101010101010101010101010101010101/0202020202020202020202020202020202020202020202020202020202020202";

    fn payload() -> InvitePayload {
        InvitePayload {
            ticket: TICKET.parse().unwrap(),
            vault_name: "Team notes".into(),
        }
    }

    fn code(text: &str) -> InviteCode {
        text.parse().unwrap()
    }

    #[tokio::test]
    async fn should_deliver_the_payload_with_the_right_code() {
        let (mut host, mut joiner) = duplex(8192);
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        let (host_result, got) = tokio::join!(
            host_exchange(&mut host, &right, &pl),
            redeem_exchange(&mut joiner, &right),
        );
        host_result.unwrap();
        let got = got.unwrap();
        assert_eq!(got.ticket.to_string(), TICKET);
        assert_eq!(got.vault_name, "Team notes");
    }

    #[tokio::test]
    async fn should_treat_a_malformed_first_message_as_a_wrong_attempt() {
        let (mut host, mut probe) = duplex(8192);
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        let probing = async {
            write_frame(&mut probe, b"not a spake2 message")
                .await
                .unwrap();
        };
        let (host_result, ()) = tokio::join!(host_exchange(&mut host, &right, &pl), probing);
        assert!(
            matches!(host_result, Err(SyncError::InviteWrongCode)),
            "{host_result:?}"
        );
    }

    #[test]
    fn should_name_the_vault_from_its_canonical_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Team notes");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        assert_eq!(
            vault_display_name(&root.join("sub").join("..")),
            "Team notes"
        );
        assert_eq!(vault_display_name(&root.join(".")), "Team notes");
        assert_eq!(vault_display_name(&dir.path().join("missing")), "missing");
    }

    #[tokio::test]
    async fn should_fail_both_sides_with_a_wrong_password() {
        let (mut host, mut joiner) = duplex(8192);
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        let wrong = code("4821-abandon-zoo");
        let (host_result, got) = tokio::join!(
            host_exchange(&mut host, &right, &pl),
            redeem_exchange(&mut joiner, &wrong),
        );
        assert!(matches!(host_result, Err(SyncError::InviteWrongCode)));
        assert!(matches!(got, Err(SyncError::InviteWrongCode)));
    }

    /// Wraps a stream so every read fails once the joiner's two frames (four writes) are out.
    struct ResetAfterConfirmation {
        inner: tokio::io::DuplexStream,
        writes: usize,
    }

    impl AsyncRead for ResetAfterConfirmation {
        fn poll_read(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            if self.writes >= 4 {
                let reset = std::io::ErrorKind::ConnectionReset.into();
                return std::task::Poll::Ready(Err(reset));
            }
            std::pin::Pin::new(&mut self.inner).poll_read(cx, buf)
        }
    }

    impl AsyncWrite for ResetAfterConfirmation {
        fn poll_write(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
            data: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            self.writes += 1;
            std::pin::Pin::new(&mut self.inner).poll_write(cx, data)
        }

        fn poll_flush(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::pin::Pin::new(&mut self.inner).poll_flush(cx)
        }

        fn poll_shutdown(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::pin::Pin::new(&mut self.inner).poll_shutdown(cx)
        }
    }

    #[tokio::test]
    async fn should_read_a_reset_after_the_confirmation_as_a_wrong_code() {
        let (mut host, joiner) = duplex(8192);
        let mut joiner = ResetAfterConfirmation {
            inner: joiner,
            writes: 0,
        };
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        let (_, got) = tokio::join!(
            host_exchange(&mut host, &right, &pl),
            redeem_exchange(&mut joiner, &right),
        );
        assert!(matches!(got, Err(SyncError::InviteWrongCode)), "{got:?}");
    }

    #[tokio::test]
    async fn should_report_a_failed_confirmation_write_as_a_connection_error() {
        let (mut host, mut raw) = duplex(8192);
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        let right_ref = &right;
        let joiner = async move {
            let key = raw_joiner_key(&mut raw, right_ref).await;
            write_frame(&mut raw, confirmation(&key, JOINER_LABEL).as_bytes())
                .await
                .unwrap();
            // Dropping the stream here makes the inviter's own confirmation write fail.
        };
        let (host_result, ()) = tokio::join!(host_exchange(&mut host, &right, &pl), joiner);
        assert!(
            matches!(host_result, Err(SyncError::Invite(ref m)) if m == "the connection failed"),
            "{host_result:?}"
        );
    }

    #[tokio::test]
    async fn should_reject_an_oversized_frame() {
        let (mut host, mut raw) = duplex(8192);
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        let prefix = u32::try_from(INVITE_FRAME_MAX + 1).unwrap().to_be_bytes();
        raw.write_all(&prefix).await.unwrap();
        let result = host_exchange(&mut host, &right, &pl).await;
        assert!(
            matches!(result, Err(SyncError::InviteWrongCode)),
            "{result:?}"
        );
    }

    /// Relays the joiner's bytes untouched and the host's frames, flipping a byte of the third.
    async fn tamper_third_host_frame(
        host_side: tokio::io::DuplexStream,
        joiner_side: tokio::io::DuplexStream,
    ) {
        let (mut host_r, mut host_w) = split(host_side);
        let (mut joiner_r, mut joiner_w) = split(joiner_side);
        tokio::spawn(async move { copy(&mut joiner_r, &mut host_w).await });
        for n in 1..=3 {
            let Ok(Some(mut frame)) = read_frame(&mut host_r).await else {
                return;
            };
            if n == 3 {
                let last = frame.len() - 1;
                frame[last] ^= 1;
            }
            if write_frame(&mut joiner_w, &frame).await.is_err() {
                return;
            }
        }
    }

    #[tokio::test]
    async fn should_reject_a_tampered_payload() {
        let (mut host, host_peer) = duplex(8192);
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        let (joiner_peer, mut joiner) = duplex(8192);
        tokio::spawn(tamper_third_host_frame(host_peer, joiner_peer));
        let (_, got) = tokio::join!(
            host_exchange(&mut host, &right, &pl),
            redeem_exchange(&mut joiner, &right),
        );
        assert!(matches!(got, Err(SyncError::Invite(_))), "{got:?}");
    }

    #[tokio::test]
    async fn should_reject_a_payload_with_an_invalid_ticket() {
        let (mut host, mut joiner) = duplex(8192);
        let right = code("4821-tiger-lamp");
        let host_side = async {
            let key =
                host_handshake(&mut host, &right, Instant::now() + INVITE_IDLE_TIMEOUT).await?;
            write_frame(&mut host, confirmation(&key, INVITER_LABEL).as_bytes()).await?;
            send_payload(&mut host, &key, br#"{"ticket":"ns1/bad"}"#).await
        };
        let (host_result, got) = tokio::join!(host_side, redeem_exchange(&mut joiner, &right),);
        host_result.unwrap();
        assert!(matches!(got, Err(SyncError::InvalidTicket(_))), "{got:?}");
    }

    #[tokio::test]
    async fn should_reject_an_overlong_vault_name_from_the_inviter() {
        let (mut host, mut joiner) = duplex(8192);
        let right = code("4821-tiger-lamp");
        let long =
            serde_json::json!({"ticket": TICKET, "vault_name": "v".repeat(MAX_VAULT_NAME + 1)});
        let host_side = async {
            let key =
                host_handshake(&mut host, &right, Instant::now() + INVITE_IDLE_TIMEOUT).await?;
            write_frame(&mut host, confirmation(&key, INVITER_LABEL).as_bytes()).await?;
            send_payload(&mut host, &key, long.to_string().as_bytes()).await
        };
        let (_, got) = tokio::join!(host_side, redeem_exchange(&mut joiner, &right));
        assert!(matches!(got, Err(SyncError::Invite(m)) if m == "vault name too long"));
    }

    /// A joiner that speaks the protocol by hand, with whatever password it is given.
    async fn raw_joiner_key(stream: &mut tokio::io::DuplexStream, code: &InviteCode) -> [u8; 32] {
        let (state, message) = start(code);
        write_frame(stream, &message).await.unwrap();
        let theirs = read_frame(stream).await.unwrap().unwrap();
        finish(state, &theirs).unwrap()
    }

    #[tokio::test]
    async fn should_send_nothing_but_its_spake_message_to_a_wrong_joiner() {
        let (mut host, mut raw) = duplex(8192);
        let (pl, right, wrong) = (payload(), code("4821-tiger-lamp"), code("4821-abandon-zoo"));
        let joiner = async {
            let key = raw_joiner_key(&mut raw, &wrong).await;
            write_frame(&mut raw, confirmation(&key, JOINER_LABEL).as_bytes())
                .await
                .unwrap();
            // The host sent exactly one frame so far; now it must close without another.
            read_frame(&mut raw).await.unwrap()
        };
        let (host_result, after) = tokio::join!(host_exchange(&mut host, &right, &pl), joiner);
        assert!(matches!(host_result, Err(SyncError::InviteWrongCode)));
        assert_eq!(after, None);
    }

    async fn malicious_inviter(stream: &mut tokio::io::DuplexStream, reflect: bool) {
        let right = code("4821-tiger-lamp");
        let theirs = read_frame(stream).await.unwrap().unwrap();
        let (state, message) = start(&right);
        write_frame(stream, &message).await.unwrap();
        let key = finish(state, &theirs).unwrap();
        if reflect {
            let theirs = read_frame(stream).await.unwrap().unwrap();
            write_frame(stream, &theirs).await.unwrap();
        } else {
            send_payload(stream, &key, br#"{"ticket":"ns1/bad"}"#)
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn should_refuse_an_inviter_that_skips_or_reflects_its_confirmation() {
        for reflect in [true, false] {
            let (mut inviter, mut joiner) = duplex(8192);
            let right = code("4821-tiger-lamp");
            let (_, got) = tokio::join!(
                malicious_inviter(&mut inviter, reflect),
                redeem_exchange(&mut joiner, &right),
            );
            assert!(matches!(got, Err(SyncError::InviteWrongCode)), "{got:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn should_not_spend_the_attempt_when_the_joiner_sends_nothing() {
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        // Silent but connected: the idle limit fires (paused time jumps ahead).
        let (mut host, _silent) = duplex(8192);
        let result = host_exchange(&mut host, &right, &pl).await;
        assert!(
            matches!(result, Err(SyncError::InviteNoAttempt)),
            "{result:?}"
        );
        // Closed before the first frame.
        let (mut host, closed) = duplex(8192);
        drop(closed);
        let result = host_exchange(&mut host, &right, &pl).await;
        assert!(
            matches!(result, Err(SyncError::InviteNoAttempt)),
            "{result:?}"
        );
    }

    /// Yields `prefix` bytes, then fails every read with `ConnectionReset`.
    struct FailOnRead {
        prefix: Vec<u8>,
        pos: usize,
    }

    impl AsyncRead for FailOnRead {
        fn poll_read(
            mut self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            if self.pos < self.prefix.len() {
                let n = (self.prefix.len() - self.pos).min(buf.remaining());
                buf.put_slice(&self.prefix[self.pos..self.pos + n]);
                self.pos += n;
                return std::task::Poll::Ready(Ok(()));
            }
            let reset = std::io::ErrorKind::ConnectionReset.into();
            std::task::Poll::Ready(Err(reset))
        }
    }

    impl AsyncWrite for FailOnRead {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            data: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            std::task::Poll::Ready(Ok(data.len()))
        }

        fn poll_flush(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }

        fn poll_shutdown(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn should_not_spend_the_attempt_on_a_reset_before_the_first_byte() {
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        let mut reset_empty = FailOnRead {
            prefix: Vec::new(),
            pos: 0,
        };
        let result = host_exchange(&mut reset_empty, &right, &pl).await;
        assert!(
            matches!(result, Err(SyncError::InviteNoAttempt)),
            "{result:?}"
        );
        // After at least one byte arrived, a reset still spends the attempt.
        let mut reset_partial = FailOnRead {
            prefix: vec![0],
            pos: 0,
        };
        let result = host_exchange(&mut reset_partial, &right, &pl).await;
        assert!(
            matches!(result, Err(SyncError::InviteWrongCode)),
            "{result:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn should_enforce_a_shared_idle_deadline_and_spend_on_partial_timeout() {
        let (pl, right) = (payload(), code("4821-tiger-lamp"));
        let started = Instant::now();
        let deadline = started + INVITE_IDLE_TIMEOUT;
        tokio::time::advance(Duration::from_secs(6)).await;
        let (mut host, _silent) = duplex(8192);
        let result = host_exchange_with_idle(&mut host, &right, &pl, deadline).await;
        assert!(matches!(result, Err(SyncError::InviteNoAttempt)));
        assert_eq!(started.elapsed(), INVITE_IDLE_TIMEOUT);
        // Sending one byte then stalling spends the attempt when the idle deadline expires.
        let (mut host, mut partial) = duplex(8192);
        partial.write_all(&[0]).await.unwrap();
        let result = host_exchange(&mut host, &right, &pl).await;
        assert!(
            matches!(result, Err(SyncError::InviteWrongCode)),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn should_reject_an_overlong_vault_name_before_the_handshake() {
        let (mut host, _joiner) = duplex(8192);
        let (mut pl, right) = (payload(), code("4821-tiger-lamp"));
        pl.vault_name = "v".repeat(MAX_VAULT_NAME + 1);
        let result = host_exchange(&mut host, &right, &pl).await;
        assert!(matches!(result, Err(SyncError::Invite(m)) if m == "vault name too long"));
    }
}
