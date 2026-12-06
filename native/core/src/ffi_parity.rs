//! Pure-Rust JSON request/response parity adapters invoked by `crate::ffi`.
//! Connects desktop-ported modules (`chat_ops`, `transcript`, `mentions`, `dto`,
//! `media_cards`, `sticker_search`, `sticker_meta`, `video_rate`, `memory_budget`,
//! `privacy`, `settings_export`, `target`) to the C99 FFI boundary without altering
//! core algorithmic behavior.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    chat_ops, dto, media_cards, memory_budget, mentions, privacy, settings_export, sticker_meta,
    sticker_search, target, text_util, transcript, video_rate,
};

#[derive(Deserialize)]
struct FilterChatsReq {
    chats: Vec<chat_ops::ChatListItem>,
    chip: chat_ops::ChatFilterChip,
    #[serde(default)]
    active_label: Option<String>,
}

#[derive(Serialize)]
struct FilterChatsResp<'a> {
    chats: Vec<&'a chat_ops::ChatListItem>,
    dialog_ids: Vec<&'a str>,
}

pub fn filter_chats_json(raw: &str) -> Result<String, i32> {
    let req: FilterChatsReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let out = chat_ops::filter_chats(&req.chats, req.chip, req.active_label.as_deref());
    let dialog_ids: Vec<&str> = out.iter().map(|c| c.dialog_id.as_str()).collect();
    serde_json::to_string(&FilterChatsResp {
        chats: out,
        dialog_ids,
    })
    .map_err(|_| -3)
}

#[derive(Deserialize)]
struct LabelCatalogReq {
    #[serde(default)]
    labels: Vec<chat_ops::LocalLabel>,
    op: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    color_hex: Option<String>,
}

pub fn label_catalog_op_json(raw: &str) -> Result<String, i32> {
    let req: LabelCatalogReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let seed = json!({ "labels": req.labels });
    let mut catalog: chat_ops::LabelCatalog = serde_json::from_value(seed).map_err(|_| 1)?;
    let mut ok = true;
    let mut error: Option<&str> = None;
    match req.op.as_str() {
        "add" => {
            let id = req.id.as_deref().unwrap_or("");
            let name = req.name.as_deref().unwrap_or("");
            let color = req.color_hex.as_deref().unwrap_or("#00a884");
            if let Err(e) = catalog.add_label(id, name, color) {
                ok = false;
                error = Some(e);
            }
        }
        "remove" => {
            let id = req.id.as_deref().unwrap_or("");
            if !catalog.remove_label(id) {
                ok = false;
                error = Some("label not found");
            }
        }
        "list" => {}
        _ => return Err(1),
    }
    serde_json::to_string(&json!({
        "ok": ok,
        "error": error,
        "count": catalog.len(),
        "labels": catalog.labels(),
    }))
    .map_err(|_| -3)
}

#[derive(Deserialize)]
struct PinBannerReq {
    #[serde(default)]
    pinned_ids: Vec<String>,
    #[serde(default)]
    active_index: usize,
    op: String,
    #[serde(default)]
    msg_id: Option<String>,
}

pub fn pin_banner_op_json(raw: &str) -> Result<String, i32> {
    let req: PinBannerReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let mut state = chat_ops::PinBannerState {
        pinned_ids: req.pinned_ids,
        active_index: req.active_index,
    };
    if state.pinned_ids.len() > chat_ops::MAX_PINNED_MESSAGES {
        state.pinned_ids.truncate(chat_ops::MAX_PINNED_MESSAGES);
    }
    if !state.pinned_ids.is_empty() {
        state.active_index %= state.pinned_ids.len();
    } else {
        state.active_index = 0;
    }
    match req.op.as_str() {
        "pin" => {
            let id = req.msg_id.as_deref().unwrap_or("");
            if id.is_empty() {
                return Err(1);
            }
            state.pin(id);
        }
        "unpin" => {
            let id = req.msg_id.as_deref().unwrap_or("");
            state.unpin(id);
        }
        "cycle" => {
            let _ = state.cycle_next();
        }
        "status" => {}
        _ => return Err(1),
    }
    let active_msg_id = state.pinned_ids.get(state.active_index).cloned();
    serde_json::to_string(&json!({
        "pinned_ids": state.pinned_ids,
        "active_index": state.active_index,
        "active_msg_id": active_msg_id,
    }))
    .map_err(|_| -3)
}

#[derive(Deserialize)]
struct CalendarMsgItem {
    id: String,
    ts: i64,
}

#[derive(Deserialize)]
struct CalendarIndexReq {
    messages: Vec<CalendarMsgItem>,
}

fn day_key_to_iso(day_key: i64) -> String {
    let ts = day_key.saturating_mul(86_400);
    let mut days = ts.div_euclid(86_400);
    let mut year = 1970i64;
    let is_leap = |y: i64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    if days >= 0 {
        loop {
            let len = 365 + i64::from(is_leap(year));
            if days < len {
                break;
            }
            days -= len;
            year += 1;
        }
    } else {
        days = 0;
    }
    let lengths = [31, 28 + i64::from(is_leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 1;
    for len in lengths {
        if days < len {
            break;
        }
        days -= len;
        month += 1;
    }
    format!("{year:04}-{month:02}-{:02}", days + 1)
}

pub fn build_calendar_index_json(raw: &str) -> Result<String, i32> {
    let req: CalendarIndexReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let map = chat_ops::build_calendar_day_index(
        req.messages.iter().map(|m| (m.id.as_str(), m.ts)),
    );
    let days: Vec<Value> = map
        .into_iter()
        .map(|(day_key, first_msg_id)| {
            json!({
                "day_key": day_key,
                "date_iso": day_key_to_iso(day_key),
                "first_msg_id": first_msg_id,
            })
        })
        .collect();
    serde_json::to_string(&json!({ "days": days })).map_err(|_| -3)
}

#[derive(Deserialize)]
struct TranscriptReq {
    copied: String,
    rows: Vec<transcript::Row>,
}

pub fn format_transcript_json(raw: &str) -> Result<String, i32> {
    let req: TranscriptReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let annotated = transcript::annotate(&req.copied, &req.rows);
    let refined = transcript::refine(&req.copied, &req.rows);
    serde_json::to_string(&json!({
        "annotated": annotated,
        "refined": refined,
    }))
    .map_err(|_| -3)
}

#[derive(Deserialize)]
struct MentionsReq {
    #[serde(default)]
    text: String,
    #[serde(default = "default_alias")]
    alias: String,
    #[serde(default)]
    op: String,
    #[serde(default)]
    names: Vec<(String, String)>,
    #[serde(default)]
    query: String,
}

fn default_alias() -> String {
    mentions::ALL_USER.to_owned()
}

pub fn mentions_rewrite_json(raw: &str) -> Result<String, i32> {
    let req: MentionsReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let mut text = req.text.clone();
    let has_everyone = match req.op.as_str() {
        "spell_out" => {
            text = mentions::spell_out(&req.text, &req.names);
            mentions::has_everyone_token(&text)
        }
        "query_matches" => mentions::has_everyone_token(&text),
        _ => mentions::rewrite_alias(&mut text, &req.alias),
    };
    let query_matches = mentions::everyone_query_matches(&req.query, &req.alias);
    serde_json::to_string(&json!({
        "text": text,
        "has_everyone": has_everyone,
        "query_matches": query_matches,
        "all_id": mentions::ALL_ID,
    }))
    .map_err(|_| -3)
}

#[derive(Deserialize)]
struct PollCreationReq {
    title: String,
    options: Vec<String>,
    #[serde(default = "default_one")]
    selectable_count: u32,
    #[serde(default)]
    secret_hex: Option<String>,
}

fn default_one() -> u32 {
    1
}

fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    let clean = hex.trim();
    if clean.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    let bytes = clean.as_bytes();
    for i in 0..32 {
        let hi = (bytes[i * 2] as char).to_digit(16)? as u8;
        let lo = (bytes[i * 2 + 1] as char).to_digit(16)? as u8;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

pub fn poll_creation_json(raw: &str) -> Result<String, i32> {
    let req: PollCreationReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let secret = match req.secret_hex.as_deref() {
        Some(h) if !h.trim().is_empty() => Some(decode_hex_32(h).ok_or(1)?),
        _ => None,
    };
    let opt_refs: Vec<&str> = req.options.iter().map(String::as_str).collect();
    let Some(built) = dto::PollCreationDto::build(
        &req.title,
        &opt_refs,
        req.selectable_count,
        secret.as_ref().map(|s| &s[..]),
    ) else {
        return Err(1);
    };
    serde_json::to_string(&built).map_err(|_| -3)
}

#[derive(Deserialize)]
struct LayoutAlbumReq {
    count: usize,
    #[serde(default)]
    same_sender: Option<bool>,
    #[serde(default)]
    prev_ts: Option<i64>,
    #[serde(default)]
    next_ts: Option<i64>,
    #[serde(default)]
    is_media: Option<bool>,
    #[serde(default)]
    current_group_len: Option<usize>,
}

pub fn layout_album_json(raw: &str) -> Result<String, i32> {
    let req: LayoutAlbumReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let tiles = media_cards::layout_album_tiles(req.count);
    let overflow_count = req.count.saturating_sub(4);
    let can_group = media_cards::can_group_into_album(
        req.same_sender.unwrap_or(false),
        req.prev_ts.unwrap_or(0),
        req.next_ts.unwrap_or(0),
        req.is_media.unwrap_or(false),
        req.current_group_len.unwrap_or(1),
    );
    serde_json::to_string(&json!({
        "tiles": tiles,
        "overflow_count": overflow_count,
        "can_group": can_group,
    }))
    .map_err(|_| -3)
}

#[derive(Deserialize)]
struct CropStateReq {
    #[serde(default)]
    state: media_cards::ImageEditState,
    op: String,
    #[serde(default)]
    crop: Option<[f32; 4]>,
}

pub fn crop_image_state_json(raw: &str) -> Result<String, i32> {
    let req: CropStateReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let mut state = req.state;
    let ok = match req.op.as_str() {
        "rotate_cw" => {
            state.rotate_90_cw();
            true
        }
        "set_crop" => match req.crop {
            Some([l, t, r, b]) => state.set_crop(l, t, r, b),
            None => false,
        },
        "reset" => {
            state = media_cards::ImageEditState::default();
            true
        }
        "validate" => {
            state.set_crop(state.left, state.top, state.right, state.bottom)
        }
        _ => return Err(1),
    };
    serde_json::to_string(&json!({
        "ok": ok,
        "state": state,
    }))
    .map_err(|_| -3)
}

#[derive(Deserialize)]
struct StickerPackInput {
    name: String,
    #[serde(default)]
    dir: String,
    #[serde(default)]
    stickers: Vec<String>,
    #[serde(default)]
    local: bool,
}

#[derive(Deserialize)]
struct StickerSearchReq {
    #[serde(default)]
    op: Option<String>,
    #[serde(default)]
    query: String,
    #[serde(default)]
    recent: Vec<String>,
    #[serde(default)]
    favorites: Vec<String>,
    #[serde(default)]
    packs: Vec<StickerPackInput>,
    #[serde(default)]
    received: Vec<String>,
    #[serde(default)]
    emojis: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    raw_emojis: Option<String>,
}

pub fn sticker_search_json(raw: &str) -> Result<String, i32> {
    let req: StickerSearchReq = serde_json::from_str(raw).map_err(|_| 1)?;
    if req.op.as_deref() == Some("clean_emojis") {
        let cleaned = sticker_meta::clean_emojis(req.raw_emojis.as_deref().unwrap_or(""));
        return serde_json::to_string(&json!({ "emojis": cleaned })).map_err(|_| -3);
    }
    let recent: Vec<PathBuf> = req.recent.iter().map(PathBuf::from).collect();
    let favorites: Vec<PathBuf> = req.favorites.iter().map(PathBuf::from).collect();
    let received: Vec<PathBuf> = req.received.iter().map(PathBuf::from).collect();
    let packs: Vec<sticker_search::StickerPack> = req
        .packs
        .iter()
        .map(|p| sticker_search::StickerPack {
            name: p.name.clone(),
            dir: PathBuf::from(&p.dir),
            stickers: p.stickers.iter().map(PathBuf::from).collect(),
            local: p.local,
        })
        .collect();
    let emojis: HashMap<PathBuf, Vec<String>> = req
        .emojis
        .into_iter()
        .map(|(k, v)| (PathBuf::from(k), v))
        .collect();
    let lib = sticker_search::Library {
        recent: &recent,
        favorites: &favorites,
        packs: &packs,
        received: &received,
        emojis: &emojis,
    };
    let hits: Vec<String> = sticker_search::search(&lib, &req.query)
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    serde_json::to_string(&json!({ "paths": hits })).map_err(|_| -3)
}

pub fn video_rate_step_json(raw: &str) -> Result<String, i32> {
    let req: video_rate::RateStepInput = serde_json::from_str(raw).map_err(|_| 1)?;
    let out = video_rate::step_rate_session(&req);
    serde_json::to_string(&out).map_err(|_| -3)
}

#[derive(Deserialize)]
struct MemoryBudgetEntryInput {
    key: String,
    bytes: usize,
    #[serde(default)]
    animated: bool,
}

#[derive(Deserialize)]
struct MemoryBudgetReq {
    #[serde(default)]
    texture_limit: Option<usize>,
    #[serde(default)]
    animation_limit: Option<usize>,
    #[serde(default)]
    entries: Vec<MemoryBudgetEntryInput>,
    #[serde(default)]
    visible_keys: Vec<String>,
    #[serde(default)]
    next_visible_keys: Option<Vec<String>>,
    #[serde(default)]
    memory_warning: bool,
}

pub fn memory_budget_check_json(raw: &str) -> Result<String, i32> {
    let req: MemoryBudgetReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let tex_lim = req.texture_limit.unwrap_or(memory_budget::A5_TEXTURE_BUDGET_BYTES);
    let anim_lim = req.animation_limit.unwrap_or(memory_budget::A5_ANIMATION_BUDGET_BYTES);
    let mut mgr = memory_budget::MemoryBudgetManager::new(tex_lim, anim_lim);
    let _ = mgr.update_viewport(req.visible_keys.iter().map(String::as_str));
    let mut rejected = Vec::new();
    for entry in &req.entries {
        if !mgr.insert(&entry.key, entry.bytes, entry.animated) {
            rejected.push(entry.key.clone());
        }
    }
    let paused = if let Some(next_vis) = &req.next_visible_keys {
        mgr.update_viewport(next_vis.iter().map(String::as_str))
    } else {
        Vec::new()
    };
    let warning_evicted_bytes = if req.memory_warning {
        mgr.trim_on_memory_warning()
    } else {
        0
    };
    let mut active_animated = Vec::new();
    for entry in &req.entries {
        if entry.animated && mgr.should_animate(&entry.key) {
            active_animated.push(entry.key.clone());
        }
    }
    serde_json::to_string(&json!({
        "texture_limit": tex_lim,
        "animation_limit": anim_lim,
        "texture_used": mgr.texture_used(),
        "animation_used": mgr.animation_used(),
        "entry_count": mgr.entry_count(),
        "rejected_keys": rejected,
        "paused_keys": paused,
        "warning_evicted_bytes": warning_evicted_bytes,
        "active_animated_keys": active_animated,
    }))
    .map_err(|_| -3)
}

#[derive(Deserialize)]
struct PrivacyReq {
    #[serde(default)]
    snapshot: Option<privacy::Snapshot>,
    op: String,
    #[serde(default)]
    fetched: Option<BTreeMap<String, String>>,
    #[serde(default)]
    failed: Option<bool>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    choice: Option<String>,
}

fn parse_privacy_kind(raw: &str) -> Option<privacy::PrivacyKind> {
    privacy::PrivacyKind::from_wire_name(raw).or_else(|| match raw {
        "LastSeen" => Some(privacy::PrivacyKind::LastSeen),
        "Online" => Some(privacy::PrivacyKind::Online),
        "Profile" => Some(privacy::PrivacyKind::Profile),
        "About" => Some(privacy::PrivacyKind::About),
        "GroupAdd" => Some(privacy::PrivacyKind::GroupAdd),
        "ReadReceipts" => Some(privacy::PrivacyKind::ReadReceipts),
        "CallAdd" => Some(privacy::PrivacyKind::CallAdd),
        _ => None,
    })
}

pub fn privacy_snapshot_json(raw: &str) -> Result<String, i32> {
    let req: PrivacyReq = serde_json::from_str(raw).map_err(|_| 1)?;
    let mut snap = req.snapshot.unwrap_or_default();
    let mut ok = true;
    match req.op.as_str() {
        "apply_fetch" => {
            let mut pairs = Vec::new();
            if let Some(map) = req.fetched {
                for (k, v) in map {
                    if let (Some(kind), Some(choice)) = (parse_privacy_kind(&k), privacy::PrivacyChoice::from_wire_name(&v)) {
                        pairs.push((kind, choice));
                    }
                }
            }
            snap.apply_fetch(pairs, req.failed.unwrap_or(false));
        }
        "begin_set" => {
            let Some(kind) = req.kind.as_deref().and_then(parse_privacy_kind) else {
                return Err(1);
            };
            let Some(choice) = req.choice.as_deref().and_then(privacy::PrivacyChoice::from_wire_name) else {
                return Err(1);
            };
            ok = snap.begin_set(kind, choice);
        }
        "finish_set" => {
            let Some(kind) = req.kind.as_deref().and_then(parse_privacy_kind) else {
                return Err(1);
            };
            ok = snap.finish_set(kind);
        }
        "fail_set" => {
            let Some(kind) = req.kind.as_deref().and_then(parse_privacy_kind) else {
                return Err(1);
            };
            snap.fail_set(kind);
        }
        "catalog" | "status" => {}
        _ => return Err(1),
    }
    let categories: Vec<Value> = privacy::PrivacyKind::ALL
        .iter()
        .map(|&kind| {
            let val = snap.get(kind);
            let choices: Vec<Value> = kind
                .choices()
                .iter()
                .map(|&c| json!({ "wire": c.wire_name(), "label": c.label() }))
                .collect();
            json!({
                "wire": kind.wire_name(),
                "label": kind.label(),
                "value_wire": val.map(|v| v.wire_name()),
                "value_label": val.map(|v| v.label()),
                "pending": snap.pending(kind),
                "choices": choices,
            })
        })
        .collect();
    serde_json::to_string(&json!({
        "ok": ok,
        "editable": snap.editable(),
        "loaded": snap.loaded,
        "fetch_failed": snap.fetch_failed,
        "snapshot": snap,
        "categories": categories,
    }))
    .map_err(|_| -3)
}

#[derive(Deserialize)]
struct SettingsMigrationReq {
    op: String,
    #[serde(default)]
    query: String,
    #[serde(default)]
    settings_json: Option<Value>,
    #[serde(default)]
    throttle: Option<settings_export::NotificationThrottle>,
    #[serde(default)]
    dialog: Option<String>,
    #[serde(default)]
    msg_id: Option<String>,
    #[serde(default)]
    now_secs: Option<i64>,
    #[serde(default)]
    sound_only: Option<bool>,
    #[serde(default)]
    export_rows: Option<Vec<(i64, String, String)>>,
    #[serde(default)]
    cancelled: Option<bool>,
}

pub fn settings_migration_json(raw: &str) -> Result<String, i32> {
    let req: SettingsMigrationReq = serde_json::from_str(raw).map_err(|_| 1)?;
    match req.op.as_str() {
        "search" => {
            let items: Vec<Value> = settings_export::search_settings(&req.query)
                .into_iter()
                .map(|e| json!({ "section": e.section, "id": e.id, "title": e.title, "keywords": e.keywords }))
                .collect();
            serde_json::to_string(&json!({
                "sections": settings_export::SETTINGS_SECTIONS,
                "results": items,
            }))
            .map_err(|_| -3)
        }
        "shortcuts" => {
            let shortcuts: Vec<Value> = settings_export::IPAD_SHORTCUTS
                .iter()
                .map(|&(key, modifiers, title)| json!({ "key": key, "modifiers": modifiers, "title": title }))
                .collect();
            serde_json::to_string(&json!({ "shortcuts": shortcuts })).map_err(|_| -3)
        }
        "notify_check" => {
            let mut th = req.throttle.unwrap_or_default();
            let fire = th.should_fire(
                req.dialog.as_deref().unwrap_or(""),
                req.msg_id.as_deref().unwrap_or(""),
                req.now_secs.unwrap_or(0),
                req.sound_only.unwrap_or(false),
            );
            serde_json::to_string(&json!({
                "should_fire": fire,
                "throttle": th,
            }))
            .map_err(|_| -3)
        }
        "export_preview" => {
            let rows = req.export_rows.unwrap_or_default();
            let refs: Vec<(i64, &str, &str)> = rows
                .iter()
                .map(|(ts, a, b)| (*ts, a.as_str(), b.as_str()))
                .collect();
            let cancel = AtomicBool::new(req.cancelled.unwrap_or(false));
            let mut buf = Vec::new();
            match settings_export::export_utf8_transcript(&mut buf, &refs, &cancel) {
                Ok(n) => {
                    let text = String::from_utf8(buf).unwrap_or_default();
                    serde_json::to_string(&json!({ "ok": true, "bytes": n, "text": text })).map_err(|_| -3)
                }
                Err(e) => serde_json::to_string(&json!({ "ok": false, "error": e })).map_err(|_| -3),
            }
        }
        "migrate" => {
            let mut obj = match req.settings_json {
                Some(Value::Object(map)) => map,
                _ => serde_json::Map::new(),
            };
            let prev_version = obj.get("schema_version").and_then(|v| v.as_u64()).unwrap_or(0);
            obj.insert("schema_version".into(), json!(1));
            obj.entry("theme").or_insert_with(|| json!("whatsapp_light"));
            obj.entry("compact_density").or_insert_with(|| json!(false));
            obj.entry("enter_to_send").or_insert_with(|| json!(true));
            obj.entry("auto_reconnect_authorized").or_insert_with(|| json!(false));
            obj.entry("notifications_enabled").or_insert_with(|| json!(true));
            obj.entry("notifications_preview").or_insert_with(|| json!(true));
            if let Some(Value::String(theme)) = obj.get("theme").cloned() {
                let normalized = text_util::sanitize_title(&theme, "whatsapp_light")
                    .to_ascii_lowercase()
                    .replace(' ', "_");
                obj.insert("theme".into(), json!(normalized));
            }
            serde_json::to_string(&json!({
                "migrated_from": prev_version,
                "schema_version": 1,
                "settings": Value::Object(obj),
            }))
            .map_err(|_| -3)
        }
        _ => Err(1),
    }
}

pub fn resolve_target_json(raw: &str) -> Result<String, i32> {
    let trimmed = raw.trim();
    let target_str = if trimmed.starts_with('{') {
        let v: Value = serde_json::from_str(trimmed).map_err(|_| 1)?;
        v.get("target")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_owned()
    } else {
        trimmed.to_owned()
    };
    let req = target::parse(&target_str)
        .or_else(|| target::Request::from_verb(&target_str))
        .ok_or(1)?;
    serde_json::to_string(&json!({
        "chat": req.chat,
        "display_name": req.display_name(),
        "text": req.text,
        "verb": req.verb(),
    }))
    .map_err(|_| -3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differential_parity_adapters_enforce_constraints_and_edge_cases() {
        // Negative poll inputs (1 option, duplicate option) rejected cleanly.
        assert_eq!(poll_creation_json(r#"{"title":"Q","options":["A"]}"#), Err(1));
        assert_eq!(poll_creation_json(r#"{"title":"Q","options":["A","A"]}"#), Err(1));
        let ok_poll: Value = serde_json::from_str(
            &poll_creation_json(r#"{"title":"Pick","options":["Red","Blue"],"selectable_count":9}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(ok_poll["selectable_count"], 2);
        assert_eq!(ok_poll["options"][0]["sha256_hex"].as_str().unwrap().len(), 64);

        // Label catalog enforces 20-label limit and duplicate rejection.
        let mut labels = Vec::new();
        for i in 0..20 {
            labels.push(json!({"id": format!("l{i}"), "name": format!("Tag {i}"), "color_hex": "#00a884"}));
        }
        let over_req = json!({"op":"add","id":"l20","name":"Tag 20","labels":labels}).to_string();
        let over_res: Value = serde_json::from_str(&label_catalog_op_json(&over_req).unwrap()).unwrap();
        assert_eq!(over_res["ok"], false);

        // Pin banner cycles and enforces max 3 pins.
        let pin_res: Value = serde_json::from_str(
            &pin_banner_op_json(r#"{"op":"cycle","pinned_ids":["m3","m2","m1"],"active_index":2}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(pin_res["active_index"], 0);
        assert_eq!(pin_res["active_msg_id"], "m3");

        // Privacy optimistic rollback and Except rejection.
        let fetch_res: Value = serde_json::from_str(
            &privacy_snapshot_json(r#"{"op":"apply_fetch","fetched":{"last":"contacts","online":"all"}}"#).unwrap(),
        )
        .unwrap();
        let snap = fetch_res["snapshot"].clone();
        let bad_except: Value = serde_json::from_str(
            &privacy_snapshot_json(
                &json!({"op":"begin_set","snapshot":snap,"kind":"last","choice":"contact_blacklist"}).to_string(),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(bad_except["ok"], false);
        let begin_res: Value = serde_json::from_str(
            &privacy_snapshot_json(
                &json!({"op":"begin_set","snapshot":snap,"kind":"last","choice":"none"}).to_string(),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(begin_res["ok"], true);
        let fail_res: Value = serde_json::from_str(
            &privacy_snapshot_json(
                &json!({"op":"fail_set","snapshot":begin_res["snapshot"],"kind":"last"}).to_string(),
            )
            .unwrap(),
        )
        .unwrap();
        let last_cat = fail_res["categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["wire"] == "last")
            .unwrap();
        assert_eq!(last_cat["value_wire"], "contacts");

        // Memory budget pauses newly offscreen animations and drops offscreen entries on warning.
        let mb_res: Value = serde_json::from_str(
            &memory_budget_check_json(
                r#"{"texture_limit":2000,"animation_limit":1000,"entries":[{"key":"s1","bytes":300,"animated":true},{"key":"t1","bytes":800,"animated":false}],"visible_keys":["s1"],"next_visible_keys":[],"memory_warning":true}"#,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(mb_res["paused_keys"], json!(["s1"]));
        assert_eq!(mb_res["entry_count"], 0);

        // Settings cancellation & clean_emojis parity.
        let exp: Value = serde_json::from_str(
            &settings_migration_json(r#"{"op":"export_preview","export_rows":[[100,"Ada","hi"]],"cancelled":true}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(exp["ok"], false);
        assert_eq!(exp["error"], "cancelled");

        let clean: Value = serde_json::from_str(
            &sticker_search_json(r#"{"op":"clean_emojis","raw_emojis":"hello😂🔥👍!"}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(clean["emojis"], json!(["😂", "🔥", "👍"]));
    }
}

