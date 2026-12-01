//! Admit server frames before matching them against a journey's expectations.

use super::{DEADLINE, Editor};
use serde_json::{Value, json};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::io::{self, BufRead, ErrorKind};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::Instant;

enum ServerFrame {
    Reply { id: u64, wire: Value },
    Notification(Value),
}

enum FrameAdmission {
    Observed(ServerFrame),
    Ignored,
}

impl FrameAdmission {
    fn admit(wire: Value) -> Option<Self> {
        let object = wire.as_object()?;
        if object.get("jsonrpc")?.as_str()? != "2.0" {
            return None;
        }
        let id = object.get("id");
        if id.is_some_and(|id| !(id.is_number() || id.is_string() || id.is_null())) {
            return None;
        }
        match (
            object.get("method"),
            id,
            object.contains_key("result"),
            object.get("error"),
        ) {
            (Some(method), None, false, None) if method.is_string() => {
                Some(Self::Observed(ServerFrame::Notification(wire)))
            }
            (Some(method), Some(_), false, None) if method.is_string() => Some(Self::Ignored),
            (None, Some(id), true, None) => Some(Self::reply(id.as_u64(), wire)),
            (None, Some(id), false, Some(error))
                if error["code"].as_i64().is_some() && error["message"].is_string() =>
            {
                Some(Self::reply(id.as_u64(), wire))
            }
            _ => None,
        }
    }

    fn reply(id: Option<u64>, wire: Value) -> Self {
        match id {
            Some(id) => Self::Observed(ServerFrame::Reply { id, wire }),
            None => Self::Ignored,
        }
    }
}

impl ServerFrame {
    fn into_wire(self) -> Value {
        match self {
            Self::Reply { wire, .. } | Self::Notification(wire) => wire,
        }
    }
}

/// Reuse the framing buffers, distinguishing clean EOF from a partial frame.
#[derive(Default)]
struct FrameReader {
    header: String,
    payload: Vec<u8>,
}

impl FrameReader {
    fn read(&mut self, output: &mut impl BufRead) -> io::Result<Option<FrameAdmission>> {
        self.header.clear();
        if output.read_line(&mut self.header)? == 0 {
            return Ok(None);
        }
        let mut length = None;
        while self.header != "\r\n" {
            if let Some(value) = self.header.strip_prefix("Content-Length:") {
                if length.is_some() {
                    return Err(io::Error::new(
                        ErrorKind::InvalidData,
                        "duplicate Content-Length",
                    ));
                }
                length = Some(
                    value
                        .trim()
                        .parse::<usize>()
                        .map_err(|error| io::Error::new(ErrorKind::InvalidData, error))?,
                );
            }
            self.header.clear();
            if output.read_line(&mut self.header)? == 0 {
                return Err(io::Error::new(
                    ErrorKind::UnexpectedEof,
                    "incomplete frame header",
                ));
            }
        }
        let length = length
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "missing Content-Length"))?;
        self.payload.resize(length, 0);
        output.read_exact(&mut self.payload)?;
        let wire = serde_json::from_slice(&self.payload)?;
        FrameAdmission::admit(wire).map(Some).ok_or_else(|| {
            io::Error::new(ErrorKind::InvalidData, "invalid JSON-RPC server envelope")
        })
    }
}

struct PendingReply {
    first: Value,
    later: VecDeque<Value>,
}

pub(super) struct Inbox {
    incoming: Receiver<ServerFrame>,
    replies: HashMap<u64, PendingReply>,
    notices: VecDeque<Value>,
}

pub(super) type StdoutReader = JoinHandle<io::Result<()>>;

pub(super) enum Publication {
    Revision(i32),
    Closed,
}

impl Inbox {
    pub(super) fn read_from(mut output: impl BufRead + Send + 'static) -> (StdoutReader, Self) {
        let (sender, incoming) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            let mut frames = FrameReader::default();
            while let Some(frame) = frames.read(&mut output)? {
                if let FrameAdmission::Observed(frame) = frame
                    && sender.send(frame).is_err()
                {
                    break;
                }
            }
            Ok(())
        });
        (
            reader,
            Self {
                incoming,
                replies: HashMap::new(),
                notices: VecDeque::new(),
            },
        )
    }

    fn take(
        &mut self,
        matches: impl Fn(&ServerFrame) -> bool,
    ) -> Result<ServerFrame, RecvTimeoutError> {
        let deadline = Instant::now() + DEADLINE;
        loop {
            let message = self
                .incoming
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
            if matches(&message) {
                return Ok(message);
            }
            match message {
                ServerFrame::Reply { id, wire } => match self.replies.entry(id) {
                    Entry::Vacant(entry) => {
                        entry.insert(PendingReply {
                            first: wire,
                            later: VecDeque::new(),
                        });
                    }
                    Entry::Occupied(mut entry) => entry.get_mut().later.push_back(wire),
                },
                ServerFrame::Notification(wire) => self.notices.push_back(wire),
            }
        }
    }

    pub(super) fn reply(&mut self, id: u64) -> Result<Value, RecvTimeoutError> {
        if let Entry::Occupied(mut entry) = self.replies.entry(id) {
            return Ok(match entry.get_mut().later.pop_front() {
                Some(next) => std::mem::replace(&mut entry.get_mut().first, next),
                None => entry.remove().first,
            });
        }
        self.take(
            |frame| matches!(frame, ServerFrame::Reply { id: received, .. } if *received == id),
        )
        .map(ServerFrame::into_wire)
    }

    pub(super) fn notification(
        &mut self,
        matches: impl Fn(&Value) -> bool,
    ) -> Result<Value, RecvTimeoutError> {
        if let Some(index) = self.notices.iter().position(&matches) {
            return Ok(self
                .notices
                .remove(index)
                .expect("matched pending notification"));
        }
        self.take(|frame| matches!(frame, ServerFrame::Notification(wire) if matches(wire)))
            .map(ServerFrame::into_wire)
    }

    fn diagnostic_publication(
        &mut self,
        uri: &str,
        expected: Publication,
    ) -> Result<Value, RecvTimeoutError> {
        let mut notice = self.notification(|message| {
            message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == uri
                && match expected {
                    Publication::Revision(version) => message["params"]["version"] == version,
                    Publication::Closed => message["params"]["version"].is_null(),
                }
        })?;
        Ok(notice["params"].take())
    }
}

/// A null success reply grants the already-shut-down editor the exit capability.
pub(super) struct ShutdownEditor(Editor);

impl Editor {
    pub(super) fn diagnostic_publication(&mut self, uri: &str, expected: Publication) -> Value {
        let result = self.inbox.diagnostic_publication(uri, expected);
        self.process
            .require_message(result, "diagnostic publication")
    }

    pub(super) fn shutdown(mut self, id: u64) -> ShutdownEditor {
        self.send(json!({"jsonrpc":"2.0", "id":id, "method":"shutdown"}));
        let reply = self.response(id);
        assert_eq!(reply, json!({"jsonrpc":"2.0", "id":id, "result":null}));
        ShutdownEditor(self)
    }
}

impl ShutdownEditor {
    pub(super) fn assert_running(&mut self) {
        assert!(
            self.0
                .process
                .child
                .try_wait()
                .expect("observed child")
                .is_none()
        );
    }

    pub(super) fn exit(mut self) {
        self.0.send(json!({"jsonrpc":"2.0", "method":"exit"}));
        self.0.expect_exit(0);
    }
}

/// Guards: An interleaved server request sharing a client ID cannot satisfy a reply wait.
///   An earlier reply to a different client ID survives until selected.
///   A later truncated frame keeps its EOF error when the stdout worker disconnects.
/// Kind: wire
/// Not a type: The frame variants restrict the selector after admission. Raw JSON still has to
///   classify a same-ID server request, a notification and two numeric replies. Equal diagnostic
///   versions from different URIs must stay distinct. A mixed result/error, duplicate length
///   and truncated header or body must fail admission. The typed join result must retain an
///   actual parse failure after the reader drops its sender.
/// State: In-memory bytes and the real stdout worker and queue. No child process is needed.
/// Concurrency: The test owns the reader and joins it once after observing channel closure.
#[test]
fn interleaved_envelopes_keep_request_and_reply_roles_distinct() {
    use std::io::{Cursor, Write};

    let request = json!({"jsonrpc":"2.0", "id":4, "method":"workspace/configuration"});
    let notification = json!({"jsonrpc":"2.0", "method":"window/logMessage", "params":{}});
    let reply = json!({"jsonrpc":"2.0", "id":4, "result":null});
    let earlier_reply = json!({"jsonrpc":"2.0", "id":8, "result":{"kind":"earlier"}});
    let document = "file:///controlled.cha";
    let other = "file:///other.cha";
    let publication = |uri| {
        json!({"jsonrpc":"2.0", "method":"textDocument/publishDiagnostics",
        "params":{"uri":uri,"version":2,"diagnostics":[]}})
    };
    let mut bytes = Vec::new();
    for wire in [
        &request,
        &notification,
        &publication(other),
        &earlier_reply,
        &reply,
        &publication(document),
    ] {
        let payload = serde_json::to_vec(wire).expect("server message bytes");
        write!(bytes, "Content-Length: {}\r\n\r\n", payload.len()).expect("frame header");
        bytes.extend(payload);
    }
    bytes.extend(b"Content-Length: 9\r\n\r\n{}");
    let (reader, mut inbox) = Inbox::read_from(Cursor::new(bytes));
    assert_eq!(inbox.reply(4).expect("client reply"), reply);
    assert_eq!(inbox.reply(8).expect("earlier client reply"), earlier_reply);
    assert_eq!(
        inbox.notification(|_| true).expect("notification"),
        notification
    );
    assert_eq!(
        inbox
            .diagnostic_publication(document, Publication::Revision(2))
            .expect("current document publication")["uri"],
        document
    );
    assert_eq!(
        inbox
            .diagnostic_publication(other, Publication::Revision(2))
            .expect("other document publication")["uri"],
        other
    );
    assert_eq!(inbox.reply(5), Err(RecvTimeoutError::Disconnected));
    let error = reader.join().expect("reader returned without panicking");
    assert_eq!(
        error.expect_err("truncated frame body").kind(),
        ErrorKind::UnexpectedEof
    );

    for invalid in [
        json!({"jsonrpc":"2.0", "id":4, "error":{}, "result":null}),
        json!({"jsonrpc":"2.0", "id":4, "error":null}),
        json!({"jsonrpc":"2.0", "id":4, "error":{}}),
    ] {
        assert!(FrameAdmission::admit(invalid).is_none());
    }
    let mut frames = FrameReader::default();
    for (bad_frame, kind) in [
        (
            &b"Content-Type: application/json\r\n"[..],
            ErrorKind::UnexpectedEof,
        ),
        (
            &b"Content-Length: 2\r\nContent-Length: 2\r\n\r\n{}"[..],
            ErrorKind::InvalidData,
        ),
    ] {
        let error = frames
            .read(&mut Cursor::new(bad_frame))
            .err()
            .expect("bad frame");
        assert_eq!(error.kind(), kind);
    }
}
