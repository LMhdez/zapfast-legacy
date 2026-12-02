//! Independent, explicit self-chat text candidate. Reuses the qualified Bot
//! builders and own-JID check from the P1 live fixtures. No history download,
//! third-party sends, background connection, or credential logging.
use crate::prelude::*;
use serde_json::{json, Value};
use std::{path::Path, sync::{Arc, atomic::{AtomicBool, Ordering}}, thread, time::Duration};

const MAX_TEXT: usize = 4096;
const MAX_EVENT: usize = 32768;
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

async fn session(path: String, phone: Option<String>, cmds: async_channel::Receiver<String>,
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
            let valid=ctx.info.source.is_from_me && !ctx.info.source.is_group
                && crate::legacy_own_chat(&ctx.client,&ctx.info.source.chat);
            let item=if valid {
                let id=ctx.info.id.to_string();
                let text=ctx.message.text_content().filter(|x|x.len()<=MAX_TEXT).map(str::to_owned);
                if id.len()<=256 { text.map(|text|json!({"kind":"message","id":id,"text":text})) } else {None}
            } else {None};
            async move { if let Some(item)=item { emit(&t,&s,item); } }
        })
        .on_event_for(&[EventKind::Disconnected],move |_,_| {
            let t=dt.clone(); let s=ds.clone(); let r=dr.clone();
            async move { r.store(false,Ordering::Release); emit(&t,&s,json!({"kind":"disconnected"})); s.store(true,Ordering::Release); }
        })
        .on_event_for(&[EventKind::ServerAck,EventKind::Receipt],move |event,client| {
            let t=kt.clone(); let s=ks.clone();
            async move {
                match event.as_ref() {
                    Event::ServerAck(a) if a.class.as_deref()==Some("message")
                        && a.from.as_ref().is_none_or(|j|crate::legacy_own_chat(&client,j)) => {
                        if a.id.len()<=256 {emit(&t,&s,json!({"kind":"ack","id":a.id,"accepted":a.error.is_none()}));}
                    }
                    Event::Receipt(r) if crate::legacy_own_chat(&client,&r.source.chat) => {
                        use wacore::types::presence::ReceiptType;
                        let status=match &r.r#type {ReceiptType::Delivered=>"delivered",ReceiptType::Read|ReceiptType::ReadSelf=>"read event",_=>return};
                        for id in r.message_ids.iter().take(32) {
                            let id=id.to_string();
                            if id.len()<=256 {emit(&t,&s,json!({"kind":"receipt","id":id,"status":status}));}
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
                // Timeout is uncertain, not a negative delivery result. Never retry.
                match tokio::time::timeout(Duration::from_secs(30),client.send_text(dest,text.clone())).await {
                    Ok(Ok(sent))=>emit(&tx,&stop,json!({"kind":"submitted","id":sent.message_id.as_str(),"text":text})),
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
pub unsafe extern "C" fn zfl_live_open(path:*const u8,n:u32,phone:*const u8,m:u32,out:*mut *mut Live)->i32 {
    if path.is_null() || out.is_null() || n==0 || n>1024 || m>15 || !unsafe{*out}.is_null(){return -1;}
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
            rt.block_on(session(path,phone,cr,et,s,r));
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
