//! Independent native direct-chat preview; sends remain self-chat only. Reuses the qualified Bot
//! builders and own-JID check from the P1 live fixtures. No history download,
//! third-party sends, background connection, or credential logging.
use crate::prelude::*;
use serde_json::{json, Value};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{path::Path, sync::{Arc, atomic::{AtomicBool, Ordering}}, thread, time::Duration};

const MAX_TEXT: usize = 4096;
const MAX_EVENT: usize = 32768;
const MAX_THUMB: usize = 12 * 1024;

fn thumbnail(data: Option<&[u8]>) -> Option<String> {
    let b=data?;
    if b.len()>MAX_THUMB {return None;}
    if b.starts_with(&[0xff,0xd8,0xff]) || b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(STANDARD.encode(b))
    } else {None}
}

fn bounded_caption(s: Option<&str>) -> Option<&str> {
    s.filter(|v|v.len()<=512)
}

// Only direct, non-expiring media fields. Never expose a URL, media key,
// digest, view-once wrapper, or full attachment. Missing data stays missing.
fn inline_media(msg: &waproto::whatsapp::Message) -> Option<Value> {
    if msg.view_once_message.is_set() || msg.view_once_message_v2.is_set()
        || msg.view_once_message_v2_extension.is_set() || msg.ephemeral_message.is_set() {
        return None;
    }
    if let Some(m)=msg.image_message.as_option() {
        if m.view_once.unwrap_or(false) {return None;}
        return Some(json!({"type":"photo","thumb":thumbnail(m.jpeg_thumbnail.as_deref()),"caption":bounded_caption(m.caption.as_deref())}));
    }
    if let Some(m)=msg.video_message.as_option() {
        if m.view_once.unwrap_or(false) {return None;}
        return Some(json!({"type":"video","thumb":thumbnail(m.jpeg_thumbnail.as_deref()),"caption":bounded_caption(m.caption.as_deref()),"duration":m.seconds.filter(|v|*v<=86400)}));
    }
    if let Some(m)=msg.audio_message.as_option() {
        if m.view_once.unwrap_or(false) {return None;}
        let wave=m.waveform.as_deref().filter(|b|!b.is_empty()&&b.len()<=256).map(|b|STANDARD.encode(b));
        return Some(json!({"type":if m.ptt.unwrap_or(false) {"voice"} else {"audio"},"duration":m.seconds.filter(|v|*v<=86400),"waveform":wave}));
    }
    if let Some(m)=msg.sticker_message.as_option() {
        return Some(json!({"type":"sticker","thumb":thumbnail(m.png_thumbnail.as_deref()),"animated":m.is_animated.unwrap_or(false)}));
    }
    if let Some(m)=msg.document_message.as_option() {
        return Some(json!({"type":"document","thumb":thumbnail(m.jpeg_thumbnail.as_deref()),"caption":bounded_caption(m.caption.as_deref()),"filename":bounded_caption(m.file_name.as_deref())}));
    }
    None
}

// Pure offline acceptance with synthetic payloads, no network or disk.
// Use real generated protobuf types, including forbidden view-once fields.
pub(crate) fn offline_media_contract() -> bool {
    use waproto::whatsapp::Message;
    let mut m=Message::default();
    m.image_message.modify(|image|image.jpeg_thumbnail=Some(vec![0xff,0xd8,0xff,0].into()));
    let Some(v)=inline_media(&m)else{return false;};
    if v["type"]!="photo"||v["thumb"]!=STANDARD.encode([0xff,0xd8,0xff,0]) {return false;}
    m.image_message.modify(|image|image.view_once=Some(true));
    if inline_media(&m).is_some(){return false;}
    m=Message::default();
    m.audio_message.modify(|audio| {
        audio.seconds=Some(12);
        audio.ptt=Some(true);
        audio.waveform=Some(vec![0,20,80,40].into());
    });
    let Some(v)=inline_media(&m)else{return false;};
    v["type"]=="voice"&&v["duration"]==12&&v["waveform"]==STANDARD.encode([0,20,80,40])
        &&thumbnail(Some(&vec![0xff;MAX_THUMB+1])).is_none()
        &&thumbnail(Some(b"not an image")).is_none()
}
// Adapted from crmne/zapfast MIT, c50a0d511930b4b56630b4deaa77449f8dc46d4c,
// src/backend/worker.rs canonical/resolve_lid_chat. Use the actual pinned
// Oxidezap Jid and persisted LID-PN lookup; no second mapping database.
// Unmapped LIDs are intentionally not exposed yet (no split/merge ambiguity).
fn pn_dialog(jid: &crate::Jid) -> Option<String> {
    if !jid.is_pn() {return None;}
    let user=jid.user_base();
    if user.is_empty() || user.len()>32 || !user.bytes().all(|b|b.is_ascii_digit()) {return None;}
    Some(jid.to_non_ad_string())
}
async fn direct_dialog(client:&crate::Client, chat:&crate::Jid) -> Option<String> {
    if crate::legacy_own_chat(client,chat) {return Some("self".into());}
    if chat.is_pn() {return pn_dialog(chat);}
    if !chat.is_lid() {return None;}
    let entry=tokio::time::timeout(Duration::from_secs(2),client.get_lid_pn_entry(chat)).await.ok()?.ok()??;
    if entry.lid.as_ref()!=chat.user_base() {return None;}
    let pn:crate::Jid=format!("{}@s.whatsapp.net",entry.phone_number).parse().ok()?;
    if crate::legacy_own_chat(client,&pn) {return Some("self".into());}
    pn_dialog(&pn)
}
pub(crate) fn offline_routing_contract() -> bool {
    let parse=|s:&str|s.parse::<crate::Jid>().ok();
    let route=|s:&str|parse(s).as_ref().and_then(pn_dialog);
    route("15550000001@s.whatsapp.net").as_deref()==Some("15550000001@s.whatsapp.net") &&
    route("15550000001:4@s.whatsapp.net").as_deref()==Some("15550000001@s.whatsapp.net") &&
    route("15550000002@s.whatsapp.net").as_deref()!=route("15550000001@s.whatsapp.net").as_deref() &&
    route("15550000001@lid").is_none() && route("123-456@g.us").is_none() &&
    route("status@broadcast").is_none()
}
// Adapted from ZapFast worker.rs on_receipt: own-device read/play events
// are distinct from the remote recipient's read/play. The preview does not
// advance earlier messages, send read receipts, or infer group delivery.
fn receipt_status(kind:&wacore::types::presence::ReceiptType, own_chat:bool,
                  author_is_own:bool, author_matches:bool) -> Option<&'static str> {
    use wacore::types::presence::ReceiptType::*;
    if own_chat {
        if !author_matches {return None;}
        return match kind {
            Delivered | Inactive => Some("own delivery event"),
            Read | ReadSelf | Sender => Some("own read event"),
            Played | PlayedSelf => Some("own played event"),
            _=>None,
        };
    }
    if author_is_own || !author_matches {return None;}
    match kind {
        Delivered | Inactive => Some("delivered"),
        Read => Some("read event"),
        Played => Some("played event"),
        _ => None,
    }
}
pub(crate) fn offline_receipt_contract() -> bool {
    use wacore::types::presence::ReceiptType::*;
    receipt_status(&Delivered,false,false,true)==Some("delivered") &&
    receipt_status(&Inactive,false,false,true)==Some("delivered") &&
    receipt_status(&Read,false,false,true)==Some("read event") &&
    receipt_status(&Played,false,false,true)==Some("played event") &&
    receipt_status(&ReadSelf,false,true,true).is_none() &&
    receipt_status(&ReadSelf,false,false,true).is_none() &&
    receipt_status(&PlayedSelf,false,false,true).is_none() &&
    receipt_status(&Delivered,false,true,true).is_none() &&
    receipt_status(&Read,false,false,false).is_none() &&
    receipt_status(&Sent,false,false,true).is_none() &&
    receipt_status(&Retry,false,false,true).is_none() &&
    receipt_status(&ReadSelf,true,true,true)==Some("own read event") &&
    receipt_status(&Read,true,false,false).is_none()
}
// Reuse the upstream generated MessageId and SendRequest/SendOptions path.
// Inspired by ZapFast worker's awaiting-ack map. Only IDs registered locally
// before send can resolve a message-class ACK; never infer a chat from an ACK.
const ACK_LIMIT: usize=64;
const ACK_TTL: Duration=Duration::from_secs(300);
#[derive(Default)]
struct OutboundLedger {
    rows: std::collections::VecDeque<(String,String,std::time::Instant)>,
}
impl OutboundLedger {
    fn prune(&mut self, now:std::time::Instant) {
        self.rows.retain(|(_,_,at)|now.saturating_duration_since(*at)<ACK_TTL);
    }
    fn register(&mut self,id:&str,dialog:&str,now:std::time::Instant)->bool {
        self.prune(now);
        if id.is_empty() || id.len()>256 || dialog.is_empty() || dialog.len()>256 ||
            self.rows.iter().any(|(i,_,_)|i==id) || self.rows.len()>=ACK_LIMIT {return false;}
        self.rows.push_back((id.to_owned(),dialog.to_owned(),now));true
    }
    fn resolve(&mut self,id:&str,source:Option<&str>,now:std::time::Instant)->Option<String> {
        self.prune(now);
        self.rows.iter().find(|(i,d,_)|i==id && source.is_none_or(|s|s==d))
            .map(|(_,d,_)|d.clone())
    }
}
pub(crate) fn offline_outbound_contract()->bool {
    let now=std::time::Instant::now();
    let mut l=OutboundLedger::default();
    if !l.register("m1","self",now)||!l.register("m2","15550000001@s.whatsapp.net",now)||
        l.register("m1","15550000001@s.whatsapp.net",now) ||
        l.resolve("m1",None,now).as_deref()!=Some("self") ||
        l.resolve("m1",Some("15550000001@s.whatsapp.net"),now).is_some() ||
        l.resolve("m2",Some("self"),now).is_some() ||
        l.resolve("m2",Some("15550000001@s.whatsapp.net"),now).as_deref()!=Some("15550000001@s.whatsapp.net") ||
        l.resolve("unknown",None,now).is_some() {return false;}
    for i in 2..ACK_LIMIT {if !l.register(&format!("fixture-{i}"),"self",now){return false;}}
    !l.register("overflow","self",now) &&
        l.resolve("m1",None,now+ACK_TTL).is_none() &&
        l.register("fresh","self",now+ACK_TTL)
}
type Events = async_channel::Sender<Vec<u8>>;

pub struct Live {
    tx: async_channel::Sender<String>,
    rx: async_channel::Receiver<Vec<u8>>,
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    pending: Option<Vec<u8>>,
}

fn emit(tx: &Events, stop: &AtomicBool, v: Value) {
    // Overflow fails closed. Never silently continue with a missing event.
    if let Ok(bytes) = serde_json::to_vec(&v) {
        if bytes.len() <= MAX_EVENT && tx.try_send(bytes).is_ok() { return; }
    }
    stop.store(true, Ordering::Release);
}

async fn session(path: String, phone: Option<String>, allow_direct: bool, cmds: async_channel::Receiver<String>,
                 tx: Events, stop: Arc<AtomicBool>, ready: Arc<AtomicBool>) {
    let pair = phone.is_some();
    let fail = |reason: &str| emit(&tx, &stop, json!({"kind":"error","reason":reason}));
    let Ok(Ok(store)) = tokio::time::timeout(Duration::from_secs(25), SqliteStore::open(&path)).await else {
        fail("store"); return;
    };
    let (auth_tx,auth_rx)=async_channel::bounded::<bool>(4);
    let at=auth_tx.clone(); let lt=auth_tx.clone(); let qt=auth_tx.clone(); let et=auth_tx.clone();
    let ct=tx.clone(); let cs=stop.clone();
    let dt=tx.clone(); let ds=stop.clone(); let dr=ready.clone();
    let mt=tx.clone(); let ms=stop.clone();
    let kt=tx.clone(); let ks=stop.clone();
    let ledger=Arc::new(std::sync::Mutex::new(OutboundLedger::default()));
    let ack_ledger=ledger.clone();
    let mut builder=Bot::builder()
        .with_backend(store)
        .with_runtime(crate::TokioRuntime)
        .with_transport_factory(crate::transport::TokioWebSocketTransportFactory::new())
        .with_http_client(crate::http::UreqHttpClient::new())
        .with_noise_cert_policy(wacore::noise::NoiseCertPolicy::Strict)
        .with_presence_policy(crate::features::PresencePolicy::Manual)
        .skip_history_sync()
        .on_qr_code(move |_,_| { let t=qt.clone(); async move { if !pair { let _=t.try_send(false); } } })
        .on_pair_code(move |code,ttl| {
            let t=ct.clone(); let s=cs.clone();
            async move { if pair { emit(&t,&s,json!({"kind":"code","code":code,"ttl":ttl.as_secs()})); } }
        })
        .on_pair_code_error(move |_,_| { let t=et.clone(); async move { let _=t.try_send(false); } })
        .on_connected(move |_| { let t=at.clone(); async move { let _=t.try_send(true); } })
        .on_logged_out(move |_| { let t=lt.clone(); async move { let _=t.try_send(false); } })
        .on_message(move |ctx| {
            let t=mt.clone(); let s=ms.clone();
            let own=crate::legacy_own_chat(&ctx.client,&ctx.info.source.chat);
            let outgoing=ctx.info.source.is_from_me;
            let valid=!ctx.info.source.is_group
                && ((own && outgoing) || (!own && allow_direct &&
                    (ctx.info.source.chat.is_pn() || ctx.info.source.chat.is_lid())))
                && ctx.ephemeral_expiration.unwrap_or(0)==0
                && ctx.message.view_once_message.is_unset()
                && ctx.message.view_once_message_v2.is_unset()
                && ctx.message.view_once_message_v2_extension.is_unset()
                && ctx.message.ephemeral_message.is_unset();
            let chat=ctx.info.source.chat.clone();
            let client=ctx.client.clone();
            let item=if valid {
                let id=ctx.info.id.to_string();
                let timestamp=ctx.info.timestamp.as_secs();
                if id.len()>256 {None} else if let Some(media)=inline_media(&ctx.message) {
                    Some(json!({"kind":"message","outgoing":outgoing,"id":id,"text":"","timestamp":timestamp,"media":media}))
                } else if ctx.message.image_message.is_set()||ctx.message.video_message.is_set()||ctx.message.audio_message.is_set() {
                    // A rejected direct media (e.g. view-once) must not fall through to its caption.
                    None
                } else {
                    ctx.message.text_content().filter(|x|x.len()<=MAX_TEXT)
                        .map(|text|json!({"kind":"message","outgoing":outgoing,"id":id,"text":text,"timestamp":timestamp}))
                }
            } else {None};
            async move {
                if let Some(mut item)=item {
                    let dialog=if own {Some("self".into())} else {direct_dialog(&client,&chat).await};
                    if let Some(dialog)=dialog {
                        if dialog=="self" && !outgoing {return;}
                        item["dialog"]=json!(dialog);
                        if !s.load(Ordering::Acquire) {emit(&t,&s,item);}
                    }
                }
            }
        })
        .on_event_for(&[EventKind::Disconnected],move |_,_| {
            let t=dt.clone(); let s=ds.clone(); let r=dr.clone();
            async move { r.store(false,Ordering::Release); emit(&t,&s,json!({"kind":"disconnected"})); s.store(true,Ordering::Release); }
        })
        .on_event_for(&[EventKind::ServerAck,EventKind::Receipt],move |event,client| {
            let t=kt.clone(); let s=ks.clone(); let ledger=ack_ledger.clone();
            async move {
                match event.as_ref() {
                    Event::ServerAck(a) if a.class.as_deref()==Some("message") => {
                        let source=match a.from.as_ref() {
                            Some(j)=>match direct_dialog(&client,j).await {Some(d)=>Some(d),None=>return},
                            None=>None,
                        };
                        let route=ledger.lock().ok().and_then(|mut l|
                            l.resolve(&a.id,source.as_deref(),std::time::Instant::now()));
                        if let Some(dialog)=route {
                            emit(&t,&s,json!({"kind":"local_ack","dialog":dialog,"id":a.id,"accepted":a.error.is_none()}));
                        }
                    }
                    Event::Receipt(r) => {
                        let own=crate::legacy_own_chat(&client,&r.source.chat);
                        if !own && !allow_direct {return;}
                        if r.source.is_group {return;}
                        let Some(dialog)=direct_dialog(&client,&r.source.chat).await else {return;};
                        let Some(author)=direct_dialog(&client,&r.source.sender).await else {return;};
                        let Some(status)=receipt_status(&r.r#type,dialog=="self",
                            r.source.is_from_me || author=="self",author==dialog) else {return;};
                        if s.load(Ordering::Acquire) {return;}
                        for id in r.message_ids.iter().take(32) {
                            let id=id.to_string();
                            if !id.is_empty() && id.len()<=256 {
                                emit(&t,&s,json!({"kind":"receipt","dialog":dialog,"id":id,"status":status}));
                            }
                        }
                    }
                    _=>{}
                }
            }
        });
    if let Some(phone_number)=phone {builder=builder.with_pair_code(crate::pair_code::PairCodeOptions{phone_number,..Default::default()});}
    let Ok(Ok(bot))=tokio::time::timeout(Duration::from_secs(25),builder.build()).await else {fail("build");return;};
    let client=bot.client();
    client.set_auto_reconnect(false);
    if stop.load(Ordering::Acquire) {return;}
    let handle=bot.spawn();
    emit(&tx,&stop,json!({"kind":"connecting"}));
    let deadline=tokio::time::Instant::now()+Duration::from_secs(if pair {240}else{150});
    let mut connected=false;
    while !stop.load(Ordering::Acquire) && tokio::time::Instant::now()<deadline {
        match auth_rx.try_recv() {Ok(true)=>{connected=true;break;},Ok(false)=>break,_=>{}}
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    if connected && !stop.load(Ordering::Acquire) {
        ready.store(true,Ordering::Release);
        emit(&tx,&stop,json!({"kind":"connected"}));
    } else if !stop.load(Ordering::Acquire) {fail("authentication");}
    while connected && !stop.load(Ordering::Acquire) {
        if matches!(auth_rx.try_recv(),Ok(false)) {fail("unlinked");break;}
        if let Ok(text)=cmds.try_recv() {
            if stop.load(Ordering::Acquire) || !ready.load(Ordering::Acquire) || !client.is_logged_in() {
                fail("not connected"); break;
            }
            // Exact qualified self-chat destination; no caller-supplied JID.
            let snapshot=client.persistence_manager().get_device_snapshot();
            if let Some(pn)=snapshot.pn.as_ref() {
                use wacore_binary::JidExt as _;
                let dest=pn.to_non_ad();
                use wacore::proto_helpers::MessageBuilderExt as _;
                let id=client.generate_message_id();
                let registered=ledger.lock().ok().is_some_and(|mut l|
                    l.register(id.as_str(),"self",std::time::Instant::now()));
                if !registered {
                    emit(&tx,&stop,json!({"kind":"send_refused","reason":"correlation_capacity"}));
                    continue;
                }
                let request=crate::SendRequest::new(&dest,waproto::whatsapp::Message::text(text.clone()))
                    .with_options(crate::SendOptions::default().with_message_id(id.clone()));
                // Timeout is uncertain, not a negative delivery result. Never retry.
                match tokio::time::timeout(Duration::from_secs(30),client.send(request)).await {
                    Ok(Ok(sent)) if sent.message_id==id=>emit(&tx,&stop,json!({"kind":"submitted","dialog":"self","outgoing":true,"id":id.as_str(),"text":text})),
                    _=>emit(&tx,&stop,json!({"kind":"send_uncertain"})),
                }
            } else {emit(&tx,&stop,json!({"kind":"send_uncertain"}));}
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    ready.store(false,Ordering::Release);
    drop(client);
    let clean=matches!(tokio::time::timeout(Duration::from_secs(30),handle.shutdown()).await,Ok(report) if report.is_clean());
    emit(&tx,&stop,json!({"kind":"stopped","clean":clean}));
}

// Serialized main-thread calls; opaque handle and copied buffers only.
// path must be from the app's private directory, not arbitrary user input.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_open(path:*const u8,n:u32,phone:*const u8,m:u32,allow_direct:u32,out:*mut *mut Live)->i32 {
    if allow_direct>1 || path.is_null() || out.is_null() || n==0 || n>1024 || m>15 || !unsafe{*out}.is_null(){return -1;}
    let Ok(path)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(path,n as usize)}) else{return -1;};
    let p=Path::new(path);
    if !p.is_absolute() || p.file_name().and_then(|s|s.to_str())!=Some("zfl-session.sqlite") || path.contains('\0'){return -1;}
    let phone=if m==0 {None}else{
        if phone.is_null() || m<8{return -1;}
        let b=unsafe{std::slice::from_raw_parts(phone,m as usize)};
        if b[0]==b'0'|| !b.iter().all(u8::is_ascii_digit){return -1;}
        Some(String::from_utf8(b.to_vec()).expect("validated digits"))
    };
    if phone.is_some() {
        use std::os::unix::fs::OpenOptionsExt;
        if std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(p).is_err(){return -2;}
    } else if !std::fs::symlink_metadata(p).is_ok_and(|x|x.file_type().is_file()){return -2;}
    let path=path.to_owned();
    let (ct,cr)=async_channel::bounded(1);
    let (et,er)=async_channel::bounded(64);
    let stop=Arc::new(AtomicBool::new(false));let ready=Arc::new(AtomicBool::new(false));
    let s=stop.clone();let r=ready.clone();
    let Ok(worker)=thread::Builder::new().name("zfl-live".into()).spawn(move||{
        if let Ok(rt)=tokio::runtime::Builder::new_current_thread().enable_all().max_blocking_threads(4).build(){
            rt.block_on(session(path,phone,allow_direct==1,cr,et,s,r));
        }else{emit(&et,&s,json!({"kind":"error","reason":"runtime"}));}
    })else{return -3;};
    unsafe{*out=Box::into_raw(Box::new(Live{tx:ct,rx:er,stop,ready,worker:Some(worker),pending:None}));}
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_send(h:*mut Live,text:*const u8,n:u32)->i32{
    let Some(h)=(unsafe{h.as_mut()})else{return -1;};
    if text.is_null()||n==0||n as usize>MAX_TEXT{return -1;}
    if h.stop.load(Ordering::Acquire)||!h.ready.load(Ordering::Acquire){return -2;}
    let Ok(text)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(text,n as usize)})else{return -1;};
    if text.trim().is_empty(){return -1;}
    if h.tx.try_send(text.to_owned()).is_ok(){0}else{2}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_poll(h:*mut Live,out:*mut u8,cap:u32,n:*mut u32)->i32{
    let Some(h)=(unsafe{h.as_mut()})else{return -1;};
    if out.is_null()||n.is_null(){return -1;}
    if h.pending.is_none(){h.pending=h.rx.try_recv().ok();}
    let Some(b)=h.pending.as_ref()else{return 1;};
    unsafe{*n=b.len() as u32;}
    if b.len()>cap as usize{return 2;}
    unsafe{std::ptr::copy_nonoverlapping(b.as_ptr(),out,b.len());}
    h.pending=None;0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_stop(h:*mut Live)->i32{
    let Some(h)=(unsafe{h.as_mut()})else{return -1;};
    h.stop.store(true,Ordering::Release);0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_destroy(slot:*mut *mut Live)->i32{
    if slot.is_null(){return -1;}
    let ptr=unsafe{*slot};
    let Some(h)=(unsafe{ptr.as_mut()})else{return 0;};
    if !h.worker.as_ref().is_some_and(|w|w.is_finished()) {return 2;}
    if h.pending.is_some()||!h.rx.is_empty(){return 2;}
    let mut h=unsafe{Box::from_raw(ptr)};
    unsafe{*slot=std::ptr::null_mut();}
    if h.worker.take().is_some_and(|w|w.join().is_ok()){0}else{-3}
}
