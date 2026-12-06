#!/usr/bin/env bash
set -euo pipefail
set -euo pipefail
python3 scripts/wire_zfl_core.py --core native/core --upstream upstream
storage=upstream/storages/sqlite-storage/src
cp native/archive/zfl_archive_db.rs "$storage/"
cp native/archive/schema-v1.sql "$storage/zfl-schema-v1.sql"
cp native/archive/nonce-ledger-v1.sql "$storage/zfl-nonce-v1.sql"
cp native/archive/page-v1.sql "$storage/zfl-page-v1.sql"
printf '\npub mod zfl_archive_db;\n' >> "$storage/lib.rs"
cp native/archive/zfl_archive_identity.rs upstream/tests/zfl_archive_identity.rs
cp native/archive/identity-v2.sql "$storage/zfl-identity-v2.sql"
python3 scripts/test-archive-sql.py
(
cd upstream
cargo +1.100.0 test --locked -p whatsapp-rust --no-default-features --features mobile-core,tokio-runtime,tokio-transport,ureq-client,sqlite-storage-bundled,voip-mlow,voip-relay-native --test zfl_archive_identity -- --test-threads=1
)
set -euo pipefail
cp native/abi/zfl_live.rs upstream/src/zfl_live.rs
cp native/archive/zfl_archive_identity.rs upstream/src/zfl_archive_identity.rs
cat >> upstream/src/lib.rs <<'RUST'
mod zfl_live;
mod zfl_archive_identity;
fn legacy_own_chat(client: &crate::Client, chat: &crate::Jid) -> bool {
    use wacore::types::jid::JidExt as _;
    use wacore_binary::JidExt as _;
    let own = client.persistence_manager().get_device_snapshot();
    own.pn.iter().chain(own.lid.iter()).any(|j| j.is_same_chat_as(chat))
}
// One named dispatch for every offline contract. Integration tests
// report each independently rather than short-circuiting on the first failure.
pub fn legacy_global_host_check(name:&str,root:&std::path::Path)->bool{
    match name{
        "media"=>zfl_live::offline_media_contract(),
        "routing"=>zfl_live::offline_routing_contract(),
        "receipt"=>zfl_live::offline_receipt_contract(),
        "outbound"=>zfl_live::offline_outbound_contract(),
        "timer"=>zfl_live::offline_timer_contract(),
        "history_metadata"=>zfl_live::offline_history_metadata_contract(),
        "history_stage"=>zfl_live::offline_history_stage_contract(),
        "history_transfer"=>zfl_live::offline_history_transfer_contract(),
        "archive_crypto"=>zfl_live::offline_archive_crypto_contract(),
        "archive_writer"=>zfl_live::offline_archive_writer_contract(&root.join("writer.sqlite")),
        "archive_page"=>zfl_live::offline_archive_page_contract(&root.join("page.sqlite")),
        "archive_persistence"=>zfl_live::offline_archive_persistence_contract(root),
        "history_import"=>zfl_live::offline_history_import_contract(),
        "older_request"=>zfl_live::offline_older_request_contract(),
        "media_reference"=>zfl_live::offline_media_reference_contract(),
        "direct_send"=>zfl_live::offline_direct_send_contract(),
        "outbound_large"=>zfl_live::offline_outbound_large_contract(),
        "disk_upload"=>zfl_live::offline_disk_upload_contract(root),
        "file_formats"=>zfl_live::offline_file_formats_contract(),
        "file_abi"=>zfl_live::offline_file_abi_contract(root),
        "personal_history"=>zfl_live::offline_personal_history_contract(root),
        "runtime_alloc"=>zfl_live::offline_runtime_alloc_contract(),
        "session_isolation"=>zfl_live::offline_session_isolation_contract(root),
        "signal_session"=>zfl_live::offline_signal_session_contract(),
        "archive_recovery"=>zfl_live::offline_archive_recovery_contract(root),
        "live_lifecycle"=>zfl_live::offline_live_lifecycle_contract(),
        "classification"=>zfl_live::offline_classification_contract(),
        "contacts_unread"=>zfl_live::offline_contacts_unread_contract(),
        "groups_admin"=>zfl_live::offline_groups_admin_contract(),
        "context_operations"=>zfl_live::offline_context_operations_contract(),
        "appstate_drafts_search"=>zfl_live::offline_appstate_drafts_search_contract(),
        "media_transport"=>zfl_live::offline_media_transport_contract(root),
        "image_conversion"=>zfl_live::offline_image_conversion_contract(),
        "video_gif_audio"=>zfl_live::offline_video_gif_audio_contract(),
        "voice_ptt"=>zfl_live::offline_voice_ptt_contract(),
        "stickers"=>zfl_live::offline_stickers_contract(),
        "documents_export"=>zfl_live::offline_documents_export_contract(),
        "rich_content"=>zfl_live::offline_rich_content_contract(),
        "composer_batch"=>zfl_live::offline_composer_batch_contract(),
        "presentation_cache"=>zfl_live::offline_presentation_cache_contract(root),
        "reconnect_lifecycle"=>zfl_live::offline_reconnect_lifecycle_contract(),
        "presence_notifications"=>zfl_live::offline_presence_notifications_contract(),
        "export_account_controls"=>zfl_live::offline_export_account_controls_contract(root),
        "ffi_integration"=>zfl_live::offline_ffi_integration_contract(root),
        _=>false,
    }
}
RUST
# Fail closed if a new or existing offline contract is omitted from this harness.
python3 - <<'PY'
import pathlib,re
source=pathlib.Path("native/abi/zfl_live.rs").read_text()
harness=pathlib.Path("upstream/src/lib.rs").read_text()
expected=set(re.findall(r"pub[(]crate[)] fn (offline_[A-Za-z0-9_]+_contract)[(]",source))
actual=set(re.findall(r"zfl_live::(offline_[A-Za-z0-9_]+_contract)[(]",harness))
assert expected and actual==expected,(sorted(expected-actual),sorted(actual-expected))
print(f"Global offline contract inventory: {len(expected)}")
PY
cat > upstream/tests/zfl_personal_history.rs <<'RUST'
fn run(name:&str){
    let dir=std::env::temp_dir().join(format!("zfl-global-{}-{}",std::process::id(),name));
    std::fs::create_dir(&dir).unwrap();
    let ok=whatsapp_rust::legacy_global_host_check(name,&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(ok,"contract failed: {name}");
}
#[test] fn media(){run("media");}
#[test] fn routing(){run("routing");}
#[test] fn receipt(){run("receipt");}
#[test] fn outbound(){run("outbound");}
#[test] fn timer(){run("timer");}
#[test] fn history_metadata(){run("history_metadata");}
#[test] fn history_stage(){run("history_stage");}
#[test] fn history_transfer(){run("history_transfer");}
#[test] fn archive_crypto(){run("archive_crypto");}
#[test] fn archive_writer(){run("archive_writer");}
#[test] fn archive_page(){run("archive_page");}
#[test] fn archive_persistence(){run("archive_persistence");}
#[test] fn history_import(){run("history_import");}
#[test] fn older_request(){run("older_request");}
#[test] fn media_reference(){run("media_reference");}
#[test] fn direct_send(){run("direct_send");}
#[test] fn outbound_large(){run("outbound_large");}
#[test] fn disk_upload(){run("disk_upload");}
#[test] fn file_formats(){run("file_formats");}
#[test] fn file_abi(){run("file_abi");}
#[test] fn personal_history(){run("personal_history");}
#[test] fn runtime_alloc(){run("runtime_alloc");}
#[test] fn session_isolation(){run("session_isolation");}
#[test] fn signal_session(){run("signal_session");}
#[test] fn archive_recovery(){run("archive_recovery");}
#[test] fn live_lifecycle(){run("live_lifecycle");}
#[test] fn classification(){run("classification");}
#[test] fn contacts_unread(){run("contacts_unread");}
#[test] fn groups_admin(){run("groups_admin");}
#[test] fn context_operations(){run("context_operations");}
#[test] fn appstate_drafts_search(){run("appstate_drafts_search");}
#[test] fn media_transport(){run("media_transport");}
#[test] fn image_conversion(){run("image_conversion");}
#[test] fn video_gif_audio(){run("video_gif_audio");}
#[test] fn voice_ptt(){run("voice_ptt");}
#[test] fn stickers(){run("stickers");}
#[test] fn documents_export(){run("documents_export");}
#[test] fn rich_content(){run("rich_content");}
#[test] fn composer_batch(){run("composer_batch");}
#[test] fn presentation_cache(){run("presentation_cache");}
#[test] fn reconnect_lifecycle(){run("reconnect_lifecycle");}
#[test] fn presence_notifications(){run("presence_notifications");}
#[test] fn export_account_controls(){run("export_account_controls");}
#[test] fn ffi_integration(){run("ffi_integration");}
RUST
cd upstream
cargo +1.100.0 test --locked -p whatsapp-rust --no-default-features --features mobile-core,tokio-runtime,tokio-transport,ureq-client,sqlite-storage-bundled,voip-mlow,voip-relay-native --test zfl_personal_history
cargo +1.100.0 test --locked -p whatsapp-rust-sqlite-storage --lib agy_fix_01_db_tests
cargo +1.100.0 test --locked -p whatsapp-rust --no-default-features --features mobile-core,tokio-runtime,tokio-transport,ureq-client,sqlite-storage-bundled,voip-mlow,voip-relay-native --lib agy_fix_01_tests
