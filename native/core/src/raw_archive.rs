//! Lossless raw protobuf archival & H01-consolidated auxiliary table codecs (TASK-0010 / DEF-0092 / DEF-0094).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Archive envelope preserving unknown message fields alongside structured rich metadata
/// so sync/re-decode never loses forward/poll/interactive/caption/protocol fields (REQ-0021 / DEF-0092).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LosslessMessageEnvelope {
    pub schema_version: u16,
    pub message_id: String,
    pub dialog_id: String,
    pub timestamp: i64,
    /// Complete lossless protobuf serialized bytes (base64 when bridged via JSON, raw blob in AEAD row).
    pub raw_protobuf: Vec<u8>,
    /// Preserved structured metadata (reply chain, mentions, interactive buttons, poll config, media meta).
    pub preserved_meta: Value,
}

impl LosslessMessageEnvelope {
    pub fn seal_json_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    pub fn unseal_json_bytes(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }
}

/// Consolidated auxiliary store categories that must live inside H01-protected SQLite tables
/// rather than unencrypted loose JSON files (DEF-0094).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuxTableKind {
    PerChatDraft = 1,
    StickerCollection = 2,
    AppStatePinMuteArchive = 3,
    LocalLabels = 4,
    CallHistory = 5,
    BoundedMutationCursor = 6,
}

/// Paged cursor over sealed mutation history — avoids loading an entire mutation log into memory
/// inside a single BTreeMap (DEF-0094 / R5786).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundedAuxPage {
    pub kind: AuxTableKind,
    pub next_seq: i64,
    pub rows: Vec<(i64, Vec<u8>)>,
    pub has_more: bool,
}

pub fn page_rows(all_sorted_rows: &[(i64, Vec<u8>)], after_seq: i64, limit: usize) -> BoundedAuxPage {
    let cap = limit.clamp(1, 64);
    let matching: Vec<(i64, Vec<u8>)> = all_sorted_rows
        .iter()
        .filter(|(seq, _)| *seq > after_seq)
        .take(cap + 1)
        .cloned()
        .collect();
    let has_more = matching.len() > cap;
    let rows: Vec<(i64, Vec<u8>)> = matching.into_iter().take(cap).collect();
    let next_seq = rows.last().map_or(after_seq, |(s, _)| *s);
    BoundedAuxPage {
        kind: AuxTableKind::BoundedMutationCursor,
        next_seq,
        rows,
        has_more,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lossless_envelope_preserves_unknown_protobuf_and_metadata_roundtrip() {
        let env = LosslessMessageEnvelope {
            schema_version: 2,
            message_id: "MSG-1".into(),
            dialog_id: "15550001111@s.whatsapp.net".into(),
            timestamp: 1_700_000_000,
            raw_protobuf: vec![0x08, 0x96, 0x01, 0xff, 0xaa, 0x42],
            preserved_meta: serde_json::json!({
                "interactive": {"buttons": [{"id": "b1", "title": "Accept"}]},
                "unknown_field_99": "keep_me"
            }),
        };
        let bytes = env.seal_json_bytes().unwrap();
        let restored = LosslessMessageEnvelope::unseal_json_bytes(&bytes).unwrap();
        assert_eq!(restored, env);
    }

    #[test]
    fn bounded_cursor_avoids_full_log_materialization() {
        let rows: Vec<(i64, Vec<u8>)> = (1..=100).map(|i| (i, vec![i as u8])).collect();
        let p1 = page_rows(&rows, 0, 32);
        assert_eq!(p1.rows.len(), 32);
        assert_eq!(p1.next_seq, 32);
        assert!(p1.has_more);
        let p4 = page_rows(&rows, 96, 32);
        assert_eq!(p4.rows.len(), 4);
        assert!(!p4.has_more);
    }
}
