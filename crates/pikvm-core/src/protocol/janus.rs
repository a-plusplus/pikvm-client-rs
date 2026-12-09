use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;

/// Official Janus plugin name used by PiKVM (V3+) for H.264 WebRTC streaming.
pub const USTREAMER_PLUGIN: &str = "janus.plugin.ustreamer";

#[derive(Debug, Error)]
pub enum JanusError {
    #[error("Failed to parse Janus JSON message: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("Missing required field `{0}` in Janus message")]
    MissingField(&'static str),
    #[error("Janus server returned error ({code}): {reason}")]
    ServerError { code: i64, reason: String },
}

/// JSEP SDP payload exchanged during WebRTC negotiation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Jsep {
    #[serde(rename = "type")]
    pub sdp_type: String,
    pub sdp: String,
}

/// WebRTC ICE candidate payload for Janus trickle messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IceCandidate {
    pub candidate: String,
    #[serde(rename = "sdpMid")]
    pub sdp_mid: Option<String>,
    #[serde(rename = "sdpMLineIndex")]
    pub sdp_mline_index: Option<u16>,
}

/// Parsed inbound Janus WebSocket message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JanusIncoming {
    /// `janus: "success"` carrying a numeric `data.id` (used for both `create` and `attach`).
    SuccessId { transaction: String, id: u64 },
    /// `janus: "ack"` for asynchronous requests (`watch`, `start`, `keepalive`).
    Ack { transaction: Option<String> },
    /// `janus: "event"` carrying a JSEP SDP offer from `janus.plugin.ustreamer`.
    Offer { jsep: Jsep },
    /// `janus: "trickle"` carrying a remote ICE candidate (or end-of-candidates when `None`).
    Trickle { candidate: Option<IceCandidate> },
    /// `janus: "webrtcup"` indicating ICE/DTLS media transport is established.
    WebRtcUp,
    /// `janus: "hangup"` indicating the remote peer closed the WebRTC session.
    Hangup { reason: Option<String> },
    /// Other informational Janus events (`media`, `slowlink`, etc.).
    Other { kind: String },
}

/// Build `create` session request.
pub fn build_create(transaction: &str) -> Value {
    json!({
        "janus": "create",
        "transaction": transaction,
    })
}

/// Build `attach` request for `janus.plugin.ustreamer`.
pub fn build_attach(session_id: u64, transaction: &str) -> Value {
    json!({
        "janus": "attach",
        "session_id": session_id,
        "plugin": USTREAMER_PLUGIN,
        "transaction": transaction,
    })
}

/// Build `watch` request to ask PiKVM for a WebRTC SDP offer.
pub fn build_watch(session_id: u64, handle_id: u64, transaction: &str, audio: bool) -> Value {
    json!({
        "janus": "message",
        "session_id": session_id,
        "handle_id": handle_id,
        "transaction": transaction,
        "body": {
            "request": "watch",
            "params": {
                "orientation": 0,
                "audio": audio,
                "video": true,
            }
        }
    })
}

/// Build `start` request carrying the browser's SDP answer.
pub fn build_start(session_id: u64, handle_id: u64, transaction: &str, answer_sdp: &str) -> Value {
    json!({
        "janus": "message",
        "session_id": session_id,
        "handle_id": handle_id,
        "transaction": transaction,
        "body": {
            "request": "start"
        },
        "jsep": {
            "type": "answer",
            "sdp": answer_sdp,
        }
    })
}

/// Build `trickle` ICE candidate message (or end-of-candidates when `candidate` is `None`).
pub fn build_trickle(
    session_id: u64,
    handle_id: u64,
    transaction: &str,
    candidate: Option<&IceCandidate>,
) -> Value {
    let candidate_val = match candidate {
        Some(c) => serde_json::to_value(c).unwrap_or_else(|_| json!({ "completed": true })),
        None => json!({ "completed": true }),
    };
    json!({
        "janus": "trickle",
        "session_id": session_id,
        "handle_id": handle_id,
        "transaction": transaction,
        "candidate": candidate_val,
    })
}

/// Build `keepalive` heartbeat message to keep the Janus session alive.
pub fn build_keepalive(session_id: u64, transaction: &str) -> Value {
    json!({
        "janus": "keepalive",
        "session_id": session_id,
        "transaction": transaction,
    })
}

/// Parse a raw JSON string received from PiKVM's `/janus/ws` endpoint.
pub fn parse_incoming(raw: &str) -> Result<JanusIncoming, JanusError> {
    let val: Value = serde_json::from_str(raw)?;
    let kind = val
        .get("janus")
        .and_then(Value::as_str)
        .ok_or(JanusError::MissingField("janus"))?;

    match kind {
        "error" => {
            let err_obj = val.get("error").ok_or(JanusError::MissingField("error"))?;
            let code = err_obj.get("code").and_then(Value::as_i64).unwrap_or(-1);
            let reason = err_obj
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("Unknown Janus error")
                .to_string();
            Err(JanusError::ServerError { code, reason })
        }
        "success" => {
            let transaction = val
                .get("transaction")
                .and_then(Value::as_str)
                .ok_or(JanusError::MissingField("transaction"))?
                .to_string();
            if let Some(id) = val.pointer("/data/id").and_then(Value::as_u64) {
                Ok(JanusIncoming::SuccessId { transaction, id })
            } else {
                Ok(JanusIncoming::Other {
                    kind: "success".to_string(),
                })
            }
        }
        "ack" => Ok(JanusIncoming::Ack {
            transaction: val
                .get("transaction")
                .and_then(Value::as_str)
                .map(ToString::to_string),
        }),
        "event" => {
            if let Some(jsep_val) = val.get("jsep") {
                let jsep: Jsep = serde_json::from_value(jsep_val.clone())?;
                if jsep.sdp_type == "offer" {
                    return Ok(JanusIncoming::Offer { jsep });
                }
            }
            Ok(JanusIncoming::Other {
                kind: "event".to_string(),
            })
        }
        "trickle" => {
            let cand_val = val.get("candidate");
            let is_completed = cand_val
                .and_then(|c| c.get("completed"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if is_completed || cand_val.is_none() {
                Ok(JanusIncoming::Trickle { candidate: None })
            } else {
                let candidate: IceCandidate =
                    serde_json::from_value(cand_val.unwrap().clone())?;
                Ok(JanusIncoming::Trickle {
                    candidate: Some(candidate),
                })
            }
        }
        "webrtcup" => Ok(JanusIncoming::WebRtcUp),
        "hangup" => Ok(JanusIncoming::Hangup {
            reason: val
                .get("reason")
                .and_then(Value::as_str)
                .map(ToString::to_string),
        }),
        other => Ok(JanusIncoming::Other {
            kind: other.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_signaling_sequence() {
        let create = build_create("tx-1");
        assert_eq!(create["janus"], "create");
        assert_eq!(create["transaction"], "tx-1");

        let attach = build_attach(1001, "tx-2");
        assert_eq!(attach["janus"], "attach");
        assert_eq!(attach["session_id"], 1001);
        assert_eq!(attach["plugin"], USTREAMER_PLUGIN);

        let watch = build_watch(1001, 2002, "tx-3", false);
        assert_eq!(watch["body"]["request"], "watch");
        assert_eq!(watch["body"]["params"]["video"], true);
        assert_eq!(watch["body"]["params"]["audio"], false);

        let start = build_start(1001, 2002, "tx-4", "v=0\r\n...");
        assert_eq!(start["body"]["request"], "start");
        assert_eq!(start["jsep"]["type"], "answer");
        assert_eq!(start["jsep"]["sdp"], "v=0\r\n...");

        let trickle_done = build_trickle(1001, 2002, "tx-5", None);
        assert_eq!(trickle_done["candidate"]["completed"], true);

        let ka = build_keepalive(1001, "tx-6");
        assert_eq!(ka["janus"], "keepalive");
        assert_eq!(ka["session_id"], 1001);
    }

    #[test]
    fn parse_success_offer_trickle_and_error() {
        let s = r#"{"janus":"success","transaction":"tx-1","data":{"id":98765}}"#;
        assert_eq!(
            parse_incoming(s).unwrap(),
            JanusIncoming::SuccessId {
                transaction: "tx-1".to_string(),
                id: 98765,
            }
        );

        let offer = r#"{"janus":"event","jsep":{"type":"offer","sdp":"v=0\r\no=- 1 1 IN IP4 0.0.0.0"}}"#;
        assert_eq!(
            parse_incoming(offer).unwrap(),
            JanusIncoming::Offer {
                jsep: Jsep {
                    sdp_type: "offer".to_string(),
                    sdp: "v=0\r\no=- 1 1 IN IP4 0.0.0.0".to_string(),
                }
            }
        );

        let trickle = r#"{"janus":"trickle","candidate":{"candidate":"candidate:1 1 UDP 2122252543 192.168.1.10 50000 typ host","sdpMid":"0","sdpMLineIndex":0}}"#;
        match parse_incoming(trickle).unwrap() {
            JanusIncoming::Trickle { candidate: Some(c) } => {
                assert_eq!(c.sdp_mid.as_deref(), Some("0"));
                assert_eq!(c.sdp_mline_index, Some(0));
            }
            other => panic!("unexpected: {other:?}"),
        }

        let err = r#"{"janus":"error","error":{"code":458,"reason":"No such session"}}"#;
        assert!(matches!(
            parse_incoming(err),
            Err(JanusError::ServerError { code: 458, .. })
        ));
    }
}
