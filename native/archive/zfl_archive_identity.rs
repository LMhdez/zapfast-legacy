//! P6.9A: authenticated read-only lab identity. Not wired to the live client.
use std::path::Path;
use subtle::ConstantTimeEq;
use wacore::libsignal::crypto::{RustCryptoProvider,SymmetricCryptoProvider};
use whatsapp_rust_sqlite_storage::zfl_archive_db::{create_identity_lab,probe_identity_lab};
use zeroize::Zeroizing;

#[derive(Debug,PartialEq,Eq)]
pub enum IdentityError {
    KeyUnavailable,
    AccountUnavailable,
    ProbeFailed,
    AuthenticationFailed,
}

pub(crate) fn identity_tag(master:&[u8;32],id:&[u8;32],account:&[u8])->Result<[u8;32],IdentityError>{
    if account.is_empty()||account.len()>256{return Err(IdentityError::AccountUnavailable);}
    let mut key=Zeroizing::new([0u8;32]);
    wacore::crypto::hkdf_sha256_into(master,Some(id),
        b"zapfast-legacy/archive/v2/identity-auth",&mut *key)
        .map_err(|_|IdentityError::AuthenticationFailed)?;
    let format=2u32.to_be_bytes();
    let len=(account.len() as u16).to_be_bytes();
    RustCryptoProvider.hmac_sha256(&*key,&[
        b"zfl/archive/identity/v2\0",&format,id,&len,account
    ]).map_err(|_|IdentityError::AuthenticationFailed)
}

// A successful result authenticates only the archive header and expected
// account. It is not a writable handle, authorization to migrate, or proof
// of completeness/freshness of the message rows or nonce ledger.
// The future native caller must resolve the account and Keychain ID itself.
pub fn authenticate_identity_lab(path:&Path,id:&[u8;32],master:Option<&[u8;32]>,
    account:Option<&[u8]>)->Result<(),IdentityError>{
    let master=master.ok_or(IdentityError::KeyUnavailable)?;
    let account=account.filter(|a|!a.is_empty()&&a.len()<=256)
        .ok_or(IdentityError::AccountUnavailable)?;
    let row=probe_identity_lab(path).map_err(|_|IdentityError::ProbeFailed)?;
    let tag=identity_tag(master,id,account)?;
    // Both comparisons have fixed length after the bounded probe.
    let matched=row.archive_id.as_slice().ct_eq(id.as_slice())
        & row.tag.as_slice().ct_eq(tag.as_slice());
    if !bool::from(matched){return Err(IdentityError::AuthenticationFailed);}
    Ok(())
}

// Deliberately fixed synthetic account. No caller-supplied account,
// arbitrary archive name, output buffers, key export, or cleanup operation.
const LAB_ACCOUNT:&[u8]=b"synthetic-owner-1";

// Modes: 0 = explicit new lab, 1 = read-only resume. The caller must
// independently supply the expected ID and existing master. No key fallback.
// SAFETY: path points to path_len readable bytes, key and id to 32 readable
// bytes each, for this synchronous invocation only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_archive_identity_lab(path:*const u8,path_len:u32,
    master:*const u8,id:*const u8,mode:u32)->i32{
    if path.is_null()||master.is_null()||id.is_null()||
        path_len==0||path_len>1024||mode>1{return -1;}
    let Ok(path)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(path,path_len as usize)})else{return -1;};
    if path.contains('\0'){return -1;}
    let path=Path::new(path);
    let master=unsafe{&*master.cast::<[u8;32]>()};
    let id=unsafe{&*id.cast::<[u8;32]>()};
    if mode==0{
        let Ok(tag)=identity_tag(master,id,LAB_ACCOUNT)else{return -2;};
        if create_identity_lab(path,id,&tag).is_err(){return -2;}
    }
    match authenticate_identity_lab(path,id,Some(master),Some(LAB_ACCOUNT)){
        Ok(())=>0,
        Err(IdentityError::AuthenticationFailed)=>-4,
        Err(_)=>-3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diesel::{Connection,connection::SimpleConnection,sqlite::SqliteConnection};
    use std::{fs,os::unix::fs::DirBuilderExt,path::PathBuf,sync::atomic::{AtomicUsize,Ordering}};
    const MASTER:[u8;32]=[0x41;32];
    const ID:[u8;32]=[0x42;32];
    const ACCOUNT:&[u8]=b"synthetic-owner-1";
    static NEXT:AtomicUsize=AtomicUsize::new(0);
    struct Lab {root:PathBuf,path:PathBuf}
    impl Lab {
        fn new()->Self{
            // Reserved URI characters must be escaped rather than parsed as options.
            let root=std::env::temp_dir().join(format!("zfl-identity-{}-{}-?#%",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
            let parent=root.join("ZFLArchiveIdentityLabV1");
            fs::DirBuilder::new().mode(0o700).create(&parent).unwrap();
            Self{root,path:parent.join("archive.sqlite")}
        }
        fn call(&self,master:&[u8;32],id:&[u8;32],mode:u32)->i32{
            let path=self.path.to_str().unwrap().as_bytes();
            unsafe{zfl_archive_identity_lab(path.as_ptr(),path.len() as u32,master.as_ptr(),id.as_ptr(),mode)}
        }
        fn create(&self){assert_eq!(self.call(&MASTER,&ID,0),0);}
        fn verify(&self)->Result<(),IdentityError>{
            authenticate_identity_lab(&self.path,&ID,Some(&MASTER),Some(ACCOUNT))
        }
        fn sql(&self,sql:&str){
            let mut db=SqliteConnection::establish(self.path.to_str().unwrap()).unwrap();
            db.batch_execute(sql).unwrap();
        }
    }
    impl Drop for Lab {fn drop(&mut self){let _=fs::remove_dir_all(&self.root);}}

    #[test]
    fn abi_provision_resume_are_distinct(){
        let l=Lab::new();
        assert_eq!(l.call(&MASTER,&ID,1),-3);
        assert!(!l.path.exists());
        assert_eq!(l.call(&MASTER,&ID,2),-1);
        assert!(!l.path.exists());
        assert_eq!(l.call(&MASTER,&ID,0),0);
        let bytes=fs::read(&l.path).unwrap();
        assert_eq!(l.call(&MASTER,&ID,0),-2);
        assert_eq!(l.call(&[0x99;32],&ID,0),-2);
        assert_eq!(l.call(&MASTER,&ID,1),0);
        assert_eq!(l.call(&[0x99;32],&ID,1),-4);
        assert_eq!(l.call(&MASTER,&[0x99;32],1),-4);
        assert_eq!(fs::read(&l.path).unwrap(),bytes);
        assert_eq!(fs::read_dir(l.path.parent().unwrap()).unwrap().count(),1);
    }
    #[test]
    fn provisioning_refuses_existing_unknown_entry(){
        let l=Lab::new();
        let other=l.path.with_file_name("unknown");
        fs::write(&other,b"preserve").unwrap();
        assert_eq!(l.call(&MASTER,&ID,0),-2);
        assert!(!l.path.exists());
        assert_eq!(fs::read(&other).unwrap(),b"preserve");
    }
    #[test]
    fn one_shot_writer_burns_nonces_even_on_failure_or_reopen(){
        use whatsapp_rust_sqlite_storage::zfl_archive_db::FixtureArchive;
        let l=Lab::new();
        let mut db=FixtureArchive::create(&l.path).unwrap();
        let route=[1u8;32];
        let seal=|n:&[u8;12]|{
            let mut out=vec![0u8;29];
            out[0]=1;out[1..13].copy_from_slice(n);Some(out)
        };
        assert_eq!(db.write_once(&[1;12],&route,&[1;32],100,seal),Ok(()));
        assert_eq!(db.counts(),Ok((1,1)));
        assert_eq!(db.write_once(&[1;12],&route,&[2;32],100,|_|panic!("reused nonce reached encryption")),Err(()));
        assert_eq!(db.write_once(&[2;12],&route,&[2;32],100,|_|None),Err(()));
        assert_eq!(db.write_once(&[2;12],&route,&[2;32],100,|_|panic!("failed seal nonce reused")),Err(()));
        assert_eq!(db.write_once(&[3;12],&route,&[2;32],100,|_|seal(&[1;12])),Err(()));
        db.fail_insert_fixture(true).unwrap();
        assert_eq!(db.write_once(&[4;12],&route,&[2;32],100,seal),Err(()));
        db.fail_insert_fixture(false).unwrap();
        assert_eq!(db.counts(),Ok((1,4)));
        drop(db);
        // Existing fixture reopen is for this host-only test, not the
        // authenticated real-account archive opener.
        let mut db=FixtureArchive::reopen(&l.path).unwrap();
        for n in 1u8..=4 {
            assert_eq!(db.write_once(&[n;12],&route,&[2;32],100,|_|panic!("reserved nonce reused after reopen")),Err(()));
        }
        assert_eq!(db.write_once(&[5;12],&route,&[2;32],100,seal),Ok(()));
        assert_eq!(db.counts(),Ok((2,5)));
    }
    #[test]
    fn known_vector_and_domain(){
        let expected=[0xe1,0x2c,0x61,0xae,0xff,0xb1,0x73,0xf1,0x88,0x93,0xfa,0x20,0xb0,0xe0,0x8e,0x7a,0xa5,0x89,0x81,0x63,0x55,0xf2,0xc5,0x95,0xa2,0x96,0xc5,0x1e,0x71,0xa8,0xd3,0xbc];
        assert_eq!(identity_tag(&MASTER,&ID,ACCOUNT).unwrap(),expected);
        assert_ne!(identity_tag(&MASTER,&ID,b"synthetic-owner-2").unwrap(),expected);
        assert_ne!(identity_tag(&MASTER,&[0x43;32],ACCOUNT).unwrap(),expected);
        assert!(identity_tag(&MASTER,&ID,&[]).is_err());
        assert!(identity_tag(&MASTER,&ID,&[1;257]).is_err());
    }
    #[test]
    fn valid_and_wrong_identity_do_not_change_files(){
        let l=Lab::new();l.create();
        let before=fs::read(&l.path).unwrap();
        assert_eq!(l.verify(),Ok(()));
        assert_eq!(authenticate_identity_lab(&l.path,&ID,None,Some(ACCOUNT)),Err(IdentityError::KeyUnavailable));
        assert_eq!(authenticate_identity_lab(&l.path,&ID,Some(&MASTER),None),Err(IdentityError::AccountUnavailable));
        assert_eq!(authenticate_identity_lab(&l.path,&ID,Some(&[0x99;32]),Some(ACCOUNT)),Err(IdentityError::AuthenticationFailed));
        assert_eq!(authenticate_identity_lab(&l.path,&ID,Some(&MASTER),Some(b"wrong-owner")),Err(IdentityError::AuthenticationFailed));
        assert_eq!(authenticate_identity_lab(&l.path,&[0x43;32],Some(&MASTER),Some(ACCOUNT)),Err(IdentityError::AuthenticationFailed));
        assert_eq!(fs::read(&l.path).unwrap(),before);
        assert_eq!(fs::read_dir(l.path.parent().unwrap()).unwrap().count(),1);
    }
    #[test]
    fn missing_db_and_sidecar_fail_closed(){
        let l=Lab::new();
        assert_eq!(l.verify(),Err(IdentityError::ProbeFailed));
        assert!(!l.path.exists());
        l.create();
        let before=fs::read(&l.path).unwrap();
        let journal=l.path.with_file_name("archive.sqlite-journal");
        fs::write(&journal,b"synthetic interrupted transaction").unwrap();
        assert_eq!(l.verify(),Err(IdentityError::ProbeFailed));
        assert_eq!(fs::read(&journal).unwrap(),b"synthetic interrupted transaction");
        assert_eq!(fs::read(&l.path).unwrap(),before);
    }
    #[test]
    fn malformed_identity_and_version_fail_closed(){
        let l=Lab::new();l.create();
        l.sql("DROP TRIGGER zfl_identity_no_update_v1; UPDATE zfl_identity_v1 SET tag=zeroblob(32);");
        let before=fs::read(&l.path).unwrap();
        assert_eq!(l.verify(),Err(IdentityError::AuthenticationFailed));
        assert_eq!(fs::read(&l.path).unwrap(),before);
        l.sql("PRAGMA user_version=1;");
        let before=fs::read(&l.path).unwrap();
        assert_eq!(l.verify(),Err(IdentityError::ProbeFailed));
        assert_eq!(fs::read(&l.path).unwrap(),before);
    }
    #[test]
    fn immutable_and_excess_rows_rejected(){
        let l=Lab::new();l.create();
        let mut db=SqliteConnection::establish(l.path.to_str().unwrap()).unwrap();
        for sql in [
            "UPDATE zfl_identity_v1 SET tag=zeroblob(32)",
            "DELETE FROM zfl_identity_v1",
            "INSERT OR REPLACE INTO zfl_identity_v1 VALUES(1,2,zeroblob(32),zeroblob(32))",
        ]{assert!(db.batch_execute(sql).is_err());}
        drop(db);
        assert_eq!(l.verify(),Ok(()));
        l.sql("ALTER TABLE zfl_identity_v1 RENAME TO old_identity; CREATE TABLE zfl_identity_v1(format,archive_id,tag); INSERT INTO zfl_identity_v1 SELECT format,archive_id,tag FROM old_identity; INSERT INTO zfl_identity_v1 VALUES(2,zeroblob(32),zeroblob(32));");
        let before=fs::read(&l.path).unwrap();
        assert_eq!(l.verify(),Err(IdentityError::ProbeFailed));
        assert_eq!(fs::read(&l.path).unwrap(),before);
    }
    #[test]
    fn unsafe_file_metadata_rejected(){
        use std::os::unix::fs::{symlink,PermissionsExt};
        let l=Lab::new();l.create();
        fs::set_permissions(&l.path,fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(l.verify(),Err(IdentityError::ProbeFailed));
        fs::set_permissions(&l.path,fs::Permissions::from_mode(0o600)).unwrap();
        let other=l.root.join("outside.sqlite");
        fs::hard_link(&l.path,&other).unwrap();
        assert_eq!(l.verify(),Err(IdentityError::ProbeFailed));
        fs::remove_file(&other).unwrap();
        assert_eq!(l.verify(),Ok(()));
        fs::rename(&l.path,&other).unwrap();
        symlink(&other,&l.path).unwrap();
        let before=fs::read(&other).unwrap();
        assert_eq!(l.verify(),Err(IdentityError::ProbeFailed));
        assert_eq!(fs::read(&other).unwrap(),before);
    }
}


// Host-only P6.9C1 qualification. An independently supplied latest anchor
// authenticates the exact closed database snapshot. This is intentionally
// NOT integrated in the ARMv7 binary or the live client.
#[cfg(test)]
mod checkpoint {
    use super::*;
    use std::{fs,io::Read,os::unix::fs::MetadataExt};
    use whatsapp_rust_sqlite_storage::zfl_archive_db::audit_identity_lab;
    const MAX:u64=1048576;
    #[derive(Debug,PartialEq,Eq)]
    enum Error {MissingAnchor,Snapshot,Authentication,Structure}
    #[derive(Clone)]
    struct Anchor {generation:u64,tag:[u8;32]}
    // Private quiescent synthetic lab only; no concurrent writer is permitted.
    // Inode and metadata checks are not a hostile-root/TOCTOU defense.
    fn snapshot(path:&Path)->Result<Vec<u8>,Error>{
        fn stamp(m:&fs::Metadata)->(u64,u64,u64,u32,u32,u64,i64,i64,i64,i64){
            (m.dev(),m.ino(),m.len(),m.uid(),m.mode(),m.nlink(),m.mtime(),m.mtime_nsec(),m.ctime(),m.ctime_nsec())
        }
        let parent=path.parent().ok_or(Error::Snapshot)?;
        if !path.is_absolute()||parent.file_name().and_then(|n|n.to_str())!=Some("ZFLArchiveIdentityLabV1")||
            path.file_name().and_then(|n|n.to_str())!=Some("archive.sqlite"){return Err(Error::Snapshot);}
        let dir=fs::symlink_metadata(parent).map_err(|_|Error::Snapshot)?;
        let before=fs::symlink_metadata(path).map_err(|_|Error::Snapshot)?;
        if !dir.is_dir()||dir.mode()&0o7777!=0o700||!before.is_file()||before.mode()&0o7777!=0o600||
            before.nlink()!=1||before.uid()!=dir.uid()||before.len()==0||before.len()>MAX{return Err(Error::Snapshot);}
        let names=fs::read_dir(parent).map_err(|_|Error::Snapshot)?
            .map(|r|r.map(|e|e.file_name())).collect::<Result<Vec<_>,_>>().map_err(|_|Error::Snapshot)?;
        if names.len()!=1||names[0]!="archive.sqlite"{return Err(Error::Snapshot);}
        let mut file=fs::File::open(path).map_err(|_|Error::Snapshot)?;
        if stamp(&file.metadata().map_err(|_|Error::Snapshot)?)!=stamp(&before){return Err(Error::Snapshot);}
        let mut bytes=Vec::new();
        (&mut file).take(MAX+1).read_to_end(&mut bytes).map_err(|_|Error::Snapshot)?;
        if bytes.len() as u64!=before.len()||stamp(&file.metadata().map_err(|_|Error::Snapshot)?)!=stamp(&before)||
            stamp(&fs::symlink_metadata(path).map_err(|_|Error::Snapshot)?)!=stamp(&before){return Err(Error::Snapshot);}
        Ok(bytes)
    }
    fn tag(master:&[u8;32],id:&[u8;32],account:&[u8],generation:u64,bytes:&[u8])->Result<[u8;32],Error>{
        if generation==0||account.is_empty()||account.len()>256||bytes.is_empty()||bytes.len() as u64>MAX{return Err(Error::Authentication);}
        let mut key=Zeroizing::new([0u8;32]);
        wacore::crypto::hkdf_sha256_into(master,Some(id),
            b"zapfast-legacy/archive/v2/checkpoint-auth",&mut *key).map_err(|_|Error::Authentication)?;
        RustCryptoProvider.hmac_sha256(&*key,&[
            b"zfl/archive/checkpoint/v1\0",id,&(account.len() as u16).to_be_bytes(),account,
            &generation.to_be_bytes(),&(bytes.len() as u64).to_be_bytes(),bytes
        ]).map_err(|_|Error::Authentication)
    }
    // Anchor is supplied by a trusted writer, independently of the DB.
    // Never derive or advance it during verification or recovery.
    fn verify(path:&Path,master:&[u8;32],id:&[u8;32],account:&[u8],latest:Option<&Anchor>)->Result<(i64,i64),Error>{
        let anchor=latest.ok_or(Error::MissingAnchor)?;
        let bytes=snapshot(path)?;
        let expected=tag(master,id,account,anchor.generation,&bytes)?;
        if !bool::from(expected.ct_eq(&anchor.tag)){return Err(Error::Authentication);}
        authenticate_identity_lab(path,id,Some(master),Some(account)).map_err(|_|Error::Authentication)?;
        let counts=audit_identity_lab(path).map_err(|_|Error::Structure)?;
        if snapshot(path)?!=bytes{return Err(Error::Snapshot);}
        Ok(counts)
    }

    #[cfg(test)]
    mod cases {
        use super::*;
        use diesel::{Connection,connection::SimpleConnection,sqlite::SqliteConnection};
        use std::{path::PathBuf,os::unix::fs::DirBuilderExt,sync::atomic::{AtomicUsize,Ordering}};
        const MASTER:[u8;32]=[0x41;32];
        const ID:[u8;32]=[0x42;32];
        const ACCOUNT:&[u8]=b"synthetic-owner-1";
        static NEXT:AtomicUsize=AtomicUsize::new(0);
        struct Lab {root:PathBuf,path:PathBuf}
        impl Lab{
            fn new()->Self{
                let root=std::env::temp_dir().join(format!("zfl-checkpoint-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
                fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
                let parent=root.join("ZFLArchiveIdentityLabV1");
                fs::DirBuilder::new().mode(0o700).create(&parent).unwrap();
                let path=parent.join("archive.sqlite");
                create_identity_lab(&path,&ID,&identity_tag(&MASTER,&ID,ACCOUNT).unwrap()).unwrap();
                Self{root,path}
            }
            fn sql(&self,sql:&str){
                let mut db=SqliteConnection::establish(self.path.to_str().unwrap()).unwrap();
                db.batch_execute(sql).unwrap();
            }
            // Only synthetic trusted test writer. Never used by verify().
            fn anchor(&self,generation:u64)->Anchor{
                Anchor{generation,tag:tag(&MASTER,&ID,ACCOUNT,generation,&snapshot(&self.path).unwrap()).unwrap()}
            }
            fn verify(&self,a:Option<&Anchor>)->Result<(i64,i64),Error>{
                verify(&self.path,&MASTER,&ID,ACCOUNT,a)
            }
        }
        impl Drop for Lab{fn drop(&mut self){let _=fs::remove_dir_all(&self.root);}}
        const RESERVE:&str="INSERT INTO zfl_nonce_v1(nonce) VALUES(X'010101010101010101010101');";
        // Envelope-shaped synthetic bytes, not real AEAD ciphertext.
        // This gate checks structural/anchored byte integrity, not row decryption.
        const INSERT:&str="INSERT INTO zfl_archive_v1(route_token,message_token,timestamp,sealed) VALUES(zeroblob(32),zeroblob(32),100,X'0101010101010101010101010100000000000000000000000000000000');";
        #[test]
        fn current_anchor_and_burned_reservation(){
            let l=Lab::new();
            l.sql(RESERVE);
            let a=l.anchor(1);
            let before=fs::read(&l.path).unwrap();
            assert_eq!(l.verify(Some(&a)),Ok((0,1)));
            assert_eq!(l.verify(None),Err(Error::MissingAnchor));
            assert_eq!(verify(&l.path,&[9;32],&ID,ACCOUNT,Some(&a)),Err(Error::Authentication));
            assert_eq!(verify(&l.path,&MASTER,&ID,b"other",Some(&a)),Err(Error::Authentication));
            assert_eq!(l.verify(Some(&Anchor{generation:2,tag:a.tag})),Err(Error::Authentication));
            assert_eq!(fs::read(&l.path).unwrap(),before);
        }
        #[test]
        fn stale_snapshot_with_valid_identity_is_rejected(){
            let l=Lab::new();
            let old=fs::read(&l.path).unwrap();
            let a1=l.anchor(1);
            l.sql(RESERVE);
            let latest=l.anchor(2);
            assert_eq!(l.verify(Some(&latest)),Ok((0,1)));
            fs::write(&l.path,&old).unwrap();
            assert_eq!(authenticate_identity_lab(&l.path,&ID,Some(&MASTER),Some(ACCOUNT)),Ok(()));
            assert_eq!(l.verify(Some(&latest)),Err(Error::Authentication));
            // Deliberately document the trust boundary: rollback BOTH
            // the trusted anchor and DB cannot be detected by this design.
            assert_eq!(l.verify(Some(&a1)),Ok((0,0)));
            assert_eq!(fs::read(&l.path).unwrap(),old);
        }
        #[test]
        fn valid_reservation_and_duplicate_use_rejected(){
            let l=Lab::new();l.sql(RESERVE);l.sql(INSERT);
            assert_eq!(l.verify(Some(&l.anchor(1))),Ok((1,1)));
            l.sql("INSERT INTO zfl_nonce_v1(nonce) VALUES(X'020202020202020202020202'); INSERT INTO zfl_archive_v1(route_token,message_token,timestamp,sealed) SELECT route_token,randomblob(32),timestamp,sealed FROM zfl_archive_v1;");
            let before=fs::read(&l.path).unwrap();
            assert_eq!(l.verify(Some(&l.anchor(2))),Err(Error::Structure));
            assert_eq!(fs::read(&l.path).unwrap(),before);
        }
        #[test]
        fn absent_reservation_and_modified_schema_rejected(){
            let l=Lab::new();l.sql(INSERT);
            assert_eq!(l.verify(Some(&l.anchor(1))),Err(Error::Structure));
            let l=Lab::new();l.sql("DROP TRIGGER zfl_nonce_no_delete_v1;");
            let before=fs::read(&l.path).unwrap();
            assert_eq!(l.verify(Some(&l.anchor(1))),Err(Error::Structure));
            assert_eq!(fs::read(&l.path).unwrap(),before);
        }
        #[test]
        fn sequence_gap_and_sidecar_preserved(){
            let l=Lab::new();
            l.sql("INSERT INTO zfl_nonce_v1(slot,nonce) VALUES(2,zeroblob(12));");
            assert_eq!(l.verify(Some(&l.anchor(1))),Err(Error::Structure));
            let l=Lab::new();let a=l.anchor(1);
            let journal=l.path.with_file_name("archive.sqlite-journal");
            fs::write(&journal,b"synthetic interrupted transaction").unwrap();
            let before=fs::read(&l.path).unwrap();
            assert_eq!(l.verify(Some(&a)),Err(Error::Snapshot));
            assert_eq!(fs::read(&journal).unwrap(),b"synthetic interrupted transaction");
            assert_eq!(fs::read(&l.path).unwrap(),before);
        }
        // Test harness only. An isolated child exits with an uncommitted
        // transaction and deliberately bypasses all Rust destructors.
        #[test]
        fn interrupted_writer_child(){
            let Some(p)=std::env::var_os("ZFL_CHECKPOINT_CRASH_CHILD") else{return;};
            let path=PathBuf::from(p);
            let root=path.parent().unwrap().parent().unwrap();
            assert!(root.file_name().unwrap().to_string_lossy().starts_with("zfl-checkpoint-"));
            assert_eq!(audit_identity_lab(&path),Ok((12,12)));
            let mut db=SqliteConnection::establish(path.to_str().unwrap()).unwrap();
            db.batch_execute("PRAGMA journal_mode=DELETE; PRAGMA synchronous=EXTRA; PRAGMA cache_size=1; PRAGMA cache_spill=ON; BEGIN IMMEDIATE; DELETE FROM zfl_archive_v1;").unwrap();
            // Dirty pages are forced out by the tiny cache. The parent
            // independently checks the actual hot journal magic and rollback.
            std::process::exit(73);
        }
        #[test]
        fn interrupted_transaction_recovery_on_copy_only(){
            use std::{process::Command,os::unix::fs::PermissionsExt};
            let original=Lab::new();
            for n in 1u8..=12 {
                let nonce=format!("{n:02x}").repeat(12);
                let token=format!("{n:02x}").repeat(32);
                let sealed=format!("01{nonce}{}","ab".repeat(8192));
                original.sql(&format!("INSERT INTO zfl_nonce_v1(nonce) VALUES(X'{nonce}'); INSERT INTO zfl_archive_v1(route_token,message_token,timestamp,sealed) VALUES(zeroblob(32),X'{token}',100,X'{sealed}');"));
            }
            let anchor=original.anchor(1);
            let baseline=fs::read(&original.path).unwrap();
            assert_eq!(original.verify(Some(&anchor)),Ok((12,12)));
            let status=Command::new(std::env::current_exe().unwrap())
                .args(["--exact","checkpoint::cases::interrupted_writer_child","--nocapture"])
                .env("ZFL_CHECKPOINT_CRASH_CHILD",&original.path).status().unwrap();
            assert_eq!(status.code(),Some(73));
            let journal=original.path.with_file_name("archive.sqlite-journal");
            let db_bytes=fs::read(&original.path).unwrap();
            let j_bytes=fs::read(&journal).unwrap();
            assert!(j_bytes.len()>512&&j_bytes.len()<=2*MAX as usize);
            assert_eq!(&j_bytes[..8],&[0xd9,0xd5,0x05,0xf9,0x20,0xa1,0x63,0xd7]);
            assert_ne!(db_bytes,baseline,"no actual dirty-page spill observed");
            assert_eq!(original.verify(Some(&anchor)),Err(Error::Snapshot));
            // Copy to another exclusive, private test directory; never open
            // the interrupted original with write access or delete its journal.
            let copy=Lab::new();
            fs::write(&copy.path,&db_bytes).unwrap();
            let copy_journal=copy.path.with_file_name("archive.sqlite-journal");
            fs::write(&copy_journal,&j_bytes).unwrap();
            fs::set_permissions(&copy_journal,fs::Permissions::from_mode(0o600)).unwrap();
            let mut connection=SqliteConnection::establish(copy.path.to_str().unwrap()).unwrap();
            connection.batch_execute("PRAGMA synchronous=EXTRA; SELECT COUNT(*) FROM zfl_archive_v1;").unwrap();
            drop(connection);
            assert!(!copy_journal.exists());
            assert_eq!(copy.verify(Some(&anchor)),Ok((12,12)));
            assert_eq!(fs::read(&copy.path).unwrap(),baseline);
            assert_eq!(fs::read(&original.path).unwrap(),db_bytes);
            assert_eq!(fs::read(&journal).unwrap(),j_bytes);
        }
        #[test]
        fn corrupt_bytes_not_parsed_without_matching_anchor(){
            let l=Lab::new();let a=l.anchor(1);
            let mut raw=fs::read(&l.path).unwrap();raw[0]^=1;fs::write(&l.path,&raw).unwrap();
            assert_eq!(l.verify(Some(&a)),Err(Error::Authentication));
            assert_eq!(fs::read(&l.path).unwrap(),raw);
        }
    }
}

/// Hardening & Recovery (H01–H03 + H05):
/// - True POSIX flock(LOCK_EX|LOCK_NB) writer exclusion (released by kernel on SIGKILL/crash).
/// - O(1)-memory/time logical commit chain in ProductionAnchor (compatible with >1 MiB history on A5).
/// - 64 KiB streaming digests/copies for staging, promotion, and verified rollback.
/// - 2-phase write-ahead anchor intent (CLEAN -> PENDING_COMMIT -> CLEAN) resolving crash windows A/B/C/D.
/// - Truthful rollback errors (PromotionRolledBack vs RollbackFailedPreservedInBackup).
#[cfg(unix)]
pub mod hardening {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::fs::{self, OpenOptions};
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::path::PathBuf;
    use whatsapp_rust_sqlite_storage::zfl_archive_db::{AuxWitness, FixtureArchive};

    pub const STREAM_CHUNK_BYTES: usize = 65536;
    pub const MAX_SAFE_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
    pub const ANCHOR_FLAG_RESTORED_READONLY: u32 = 1;
    pub const ANCHOR_FLAG_LEDGER_CHAIN_V2: u32 = 1 << 1;
    pub const PENDING_PHASE_CLEAN: u8 = 0;
    pub const PENDING_PHASE_COMMIT: u8 = 1;

    unsafe extern "C" {
        fn flock(fd: std::os::raw::c_int, operation: std::os::raw::c_int) -> std::os::raw::c_int;
    }
    const LOCK_EX: std::os::raw::c_int = 2;
    const LOCK_NB: std::os::raw::c_int = 4;

    #[derive(Debug, PartialEq, Eq)]
    pub enum HardeningError {
        InvalidInput,
        InsecureMetadata,
        AuthenticationFailed,
        DowngradeRejected,
        ConcurrentWriter,
        ReadOnlyRestored,
        InsufficientSpace,
        IoFailed,
        StructureInvalid,
        PromotionRolledBack,
        RollbackFailedPreservedInBackup,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum PromotionFaultPoint {
        None,
        AfterBackupBeforeReplace,
        AfterDbReplaceBeforeAnchor,
        DuringRollbackRestore,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct AnchorRecord {
        pub generation: u64,
        pub nonce_epoch: u32,
        pub reserved_counter: u64,
        pub flags: u32,
        pub db_len: u64,
        pub db_digest: [u8; 32],
        pub tag: [u8; 32],
    }

    /// Production O(1) Logical-Commit Anchor (`ZFLANC4\0`, 173 bytes).
    /// Binds monotonic generation/epoch/counter + committed watermarks/chain + 2-phase pending intent.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ProductionAnchor {
        pub generation: u64,
        pub nonce_epoch: u32,
        pub reserved_counter: u64,
        pub flags: u32,
        pub committed_seq: u64,
        pub committed_nonce_slot: u64,
        pub committed_chain: [u8; 32],
        pub pending_phase: u8,
        pub pending_nonce: [u8; 12],
        pub pending_seq: u64,
        pub pending_nonce_slot: u64,
        pub pending_meta_tag: [u8; 32],
        pub tag: [u8; 32],
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct RecoveryManifest {
        pub archive_id: [u8; 32],
        pub generation: u64,
        pub nonce_epoch: u32,
        pub db_len: u64,
        pub db_digest: [u8; 32],
        pub committed_seq: u64,
        pub committed_nonce_slot: u64,
        pub committed_chain: [u8; 32],
        pub tag: [u8; 32],
    }

    pub fn derive_subkey(master: &[u8; 32], id: &[u8; 32], info: &[u8]) -> Result<Zeroizing<[u8; 32]>, HardeningError> {
        let mut key = Zeroizing::new([0u8; 32]);
        wacore::crypto::hkdf_sha256_into(master, Some(id), info, &mut *key)
            .map_err(|_| HardeningError::AuthenticationFailed)?;
        Ok(key)
    }

    pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(data);
        h.finalize().into()
    }

    /// Streaming HMAC digest over file bytes using a bounded 64 KiB buffer (no 1 MiB cap).
    pub fn compute_file_digest_stream(
        master: &[u8; 32],
        id: &[u8; 32],
        path: &Path,
        dir_meta: &fs::Metadata,
    ) -> Result<(u64, [u8; 32]), HardeningError> {
        let m = fs::symlink_metadata(path).map_err(|_| HardeningError::InsecureMetadata)?;
        if !m.is_file()
            || (m.mode() & 0o7777) != 0o600
            || m.nlink() != 1
            || m.uid() != dir_meta.uid()
            || m.len() == 0
            || m.len() > MAX_SAFE_ARCHIVE_BYTES
        {
            return Err(HardeningError::InsecureMetadata);
        }
        let mut f = fs::File::open(path).map_err(|_| HardeningError::IoFailed)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
        let mut total: u64 = 0;
        loop {
            let n = f.read(&mut buf).map_err(|_| HardeningError::IoFailed)?;
            if n == 0 {
                break;
            }
            total = total.checked_add(n as u64).ok_or(HardeningError::InvalidInput)?;
            if total > MAX_SAFE_ARCHIVE_BYTES {
                return Err(HardeningError::InsecureMetadata);
            }
            hasher.update(&buf[..n]);
        }
        if total != m.len() {
            return Err(HardeningError::IoFailed);
        }
        let raw_hash: [u8; 32] = hasher.finalize().into();
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v3/db-digest")?;
        let mac = RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[b"zfl/archive/db-stream/v3\0", &total.to_be_bytes(), &raw_hash],
            )
            .map_err(|_| HardeningError::AuthenticationFailed)?;
        Ok((total, mac))
    }

    pub fn compute_db_digest(master: &[u8; 32], id: &[u8; 32], bytes: &[u8]) -> Result<[u8; 32], HardeningError> {
        if bytes.is_empty() || bytes.len() as u64 > MAX_SAFE_ARCHIVE_BYTES {
            return Err(HardeningError::InvalidInput);
        }
        let raw_hash = sha256_bytes(bytes);
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v3/db-digest")?;
        RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[b"zfl/archive/db-stream/v3\0", &(bytes.len() as u64).to_be_bytes(), &raw_hash],
            )
            .map_err(|_| HardeningError::AuthenticationFailed)
    }

    pub fn logical_chain_seed(master: &[u8; 32], id: &[u8; 32], account: &[u8]) -> Result<[u8; 32], HardeningError> {
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v4/commit-chain")?;
        RustCryptoProvider
            .hmac_sha256(&*k, &[b"zfl/archive/chain-seed/v4\0", id, &(account.len() as u16).to_be_bytes(), account])
            .map_err(|_| HardeningError::AuthenticationFailed)
    }

    pub fn logical_pending_meta_tag(
        master: &[u8; 32],
        id: &[u8; 32],
        prev_chain: &[u8; 32],
        nonce: &[u8; 12],
        route: &[u8; 32],
        message: &[u8; 32],
        timestamp: i64,
        body_sha256: &[u8; 32],
    ) -> Result<[u8; 32], HardeningError> {
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v4/commit-chain")?;
        RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[
                    b"zfl/archive/pending/v4\0",
                    prev_chain,
                    nonce,
                    route,
                    message,
                    &timestamp.to_be_bytes(),
                    body_sha256,
                ],
            )
            .map_err(|_| HardeningError::AuthenticationFailed)
    }

    pub fn logical_commit_step_legacy_v4(
        master: &[u8; 32],
        id: &[u8; 32],
        prev_chain: &[u8; 32],
        nonce: &[u8; 12],
        route: &[u8; 32],
        message: &[u8; 32],
        timestamp: i64,
        sealed_sha256: &[u8; 32],
        seq: u64,
    ) -> Result<[u8; 32], HardeningError> {
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v4/commit-chain")?;
        RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[
                    b"zfl/archive/commit/v4\0",
                    prev_chain,
                    nonce,
                    route,
                    message,
                    &timestamp.to_be_bytes(),
                    sealed_sha256,
                    &seq.to_be_bytes(),
                ],
            )
            .map_err(|_| HardeningError::AuthenticationFailed)
    }

    pub fn logical_commit_step(
        master: &[u8; 32],
        id: &[u8; 32],
        prev_chain: &[u8; 32],
        nonce: &[u8; 12],
        route: &[u8; 32],
        message: &[u8; 32],
        timestamp: i64,
        sealed_sha256: &[u8; 32],
        seq: u64,
        slot: u64,
    ) -> Result<[u8; 32], HardeningError> {
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v4/commit-chain")?;
        RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[
                    b"zfl/archive/commit/v4\0",
                    prev_chain,
                    nonce,
                    route,
                    message,
                    &timestamp.to_be_bytes(),
                    sealed_sha256,
                    &seq.to_be_bytes(),
                    &slot.to_be_bytes(),
                ],
            )
            .map_err(|_| HardeningError::AuthenticationFailed)
    }

    pub fn logical_burned_nonce_step(
        master: &[u8; 32],
        id: &[u8; 32],
        prev_chain: &[u8; 32],
        nonce: &[u8; 12],
        slot: u64,
    ) -> Result<[u8; 32], HardeningError> {
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v4/commit-chain")?;
        RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[b"zfl/archive/burned/v4\0", prev_chain, nonce, &slot.to_be_bytes()],
            )
            .map_err(|_| HardeningError::AuthenticationFailed)
    }

    pub fn logical_aux_step(
        master: &[u8; 32],
        id: &[u8; 32],
        prev_chain: &[u8; 32],
        nonce: &[u8; 12],
        slot: u64,
        witness: &AuxWitness,
    ) -> Result<[u8; 32], HardeningError> {
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v4/commit-chain")?;
        RustCryptoProvider.hmac_sha256(&*k, &[
            b"zfl/archive/aux/v4\0", prev_chain, nonce, &slot.to_be_bytes(),
            &witness.seq.to_be_bytes(), &witness.kind.to_be_bytes(), &witness.key,
            &witness.timestamp.to_be_bytes(), &witness.digest,
        ]).map_err(|_| HardeningError::AuthenticationFailed)
    }

    pub fn aux_intent_digest(seq: i64, plaintext: &[u8]) -> [u8; 32] {
        let mut input = [0u8; 40];
        input[..8].copy_from_slice(&seq.to_be_bytes());
        input[8..].copy_from_slice(&sha256_bytes(plaintext));
        sha256_bytes(&input)
    }

    fn anchor_mac(
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        generation: u64,
        nonce_epoch: u32,
        reserved_counter: u64,
        flags: u32,
        db_len: u64,
        db_digest: &[u8; 32],
    ) -> Result<[u8; 32], HardeningError> {
        if account.is_empty() || account.len() > 256 || generation == 0 || nonce_epoch == 0 {
            return Err(HardeningError::InvalidInput);
        }
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v3/anchor-auth")?;
        RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[
                    b"zfl/archive/anchor/v3\0",
                    id,
                    &(account.len() as u16).to_be_bytes(),
                    account,
                    &generation.to_be_bytes(),
                    &nonce_epoch.to_be_bytes(),
                    &reserved_counter.to_be_bytes(),
                    &flags.to_be_bytes(),
                    &db_len.to_be_bytes(),
                    db_digest,
                ],
            )
            .map_err(|_| HardeningError::AuthenticationFailed)
    }

    fn production_anchor_mac(
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        a: &ProductionAnchor,
    ) -> Result<[u8; 32], HardeningError> {
        if account.is_empty() || account.len() > 256 || a.generation == 0 || a.nonce_epoch == 0 || a.pending_phase > PENDING_PHASE_COMMIT {
            return Err(HardeningError::InvalidInput);
        }
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v4/anchor-auth")?;
        RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[
                    b"zfl/archive/anchor/v4\0",
                    id,
                    &(account.len() as u16).to_be_bytes(),
                    account,
                    &a.generation.to_be_bytes(),
                    &a.nonce_epoch.to_be_bytes(),
                    &a.reserved_counter.to_be_bytes(),
                    &a.flags.to_be_bytes(),
                    &a.committed_seq.to_be_bytes(),
                    &a.committed_nonce_slot.to_be_bytes(),
                    &a.committed_chain,
                    &[a.pending_phase],
                    &a.pending_nonce,
                    &a.pending_seq.to_be_bytes(),
                    &a.pending_nonce_slot.to_be_bytes(),
                    &a.pending_meta_tag,
                ],
            )
            .map_err(|_| HardeningError::AuthenticationFailed)
    }

    fn recovery_mac(
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        generation: u64,
        nonce_epoch: u32,
        db_len: u64,
        db_digest: &[u8; 32],
        committed_seq: u64,
        committed_nonce_slot: u64,
        committed_chain: &[u8; 32],
    ) -> Result<[u8; 32], HardeningError> {
        if account.is_empty() || account.len() > 256 || generation == 0 || nonce_epoch == 0 {
            return Err(HardeningError::InvalidInput);
        }
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v4/recovery-auth")?;
        RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[
                    b"zfl/archive/recovery/v4\0",
                    id,
                    &(account.len() as u16).to_be_bytes(),
                    account,
                    &generation.to_be_bytes(),
                    &nonce_epoch.to_be_bytes(),
                    &db_len.to_be_bytes(),
                    db_digest,
                    &committed_seq.to_be_bytes(),
                    &committed_nonce_slot.to_be_bytes(),
                    committed_chain,
                ],
            )
            .map_err(|_| HardeningError::AuthenticationFailed)
    }

    impl AnchorRecord {
        pub fn seal(
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            generation: u64,
            nonce_epoch: u32,
            reserved_counter: u64,
            flags: u32,
            db_bytes: &[u8],
        ) -> Result<Self, HardeningError> {
            let db_digest = compute_db_digest(master, id, db_bytes)?;
            let db_len = db_bytes.len() as u64;
            Self::seal_precomputed(master, id, account, generation, nonce_epoch, reserved_counter, flags, db_len, db_digest)
        }

        pub fn seal_precomputed(
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            generation: u64,
            nonce_epoch: u32,
            reserved_counter: u64,
            flags: u32,
            db_len: u64,
            db_digest: [u8; 32],
        ) -> Result<Self, HardeningError> {
            let tag = anchor_mac(
                master, id, account, generation, nonce_epoch, reserved_counter, flags, db_len, &db_digest,
            )?;
            Ok(Self {
                generation,
                nonce_epoch,
                reserved_counter,
                flags,
                db_len,
                db_digest,
                tag,
            })
        }

        pub fn encode(&self) -> [u8; 104] {
            let mut out = [0u8; 104];
            out[0..8].copy_from_slice(b"ZFLANC3\0");
            out[8..16].copy_from_slice(&self.generation.to_be_bytes());
            out[16..20].copy_from_slice(&self.nonce_epoch.to_be_bytes());
            out[20..28].copy_from_slice(&self.reserved_counter.to_be_bytes());
            out[28..32].copy_from_slice(&self.flags.to_be_bytes());
            out[32..40].copy_from_slice(&self.db_len.to_be_bytes());
            out[40..72].copy_from_slice(&self.db_digest);
            out[72..104].copy_from_slice(&self.tag);
            out
        }

        pub fn decode(raw: &[u8]) -> Result<Self, HardeningError> {
            if raw.len() != 104 || &raw[0..8] != b"ZFLANC3\0" {
                return Err(HardeningError::AuthenticationFailed);
            }
            Ok(Self {
                generation: u64::from_be_bytes(raw[8..16].try_into().map_err(|_| HardeningError::InvalidInput)?),
                nonce_epoch: u32::from_be_bytes(raw[16..20].try_into().map_err(|_| HardeningError::InvalidInput)?),
                reserved_counter: u64::from_be_bytes(raw[20..28].try_into().map_err(|_| HardeningError::InvalidInput)?),
                flags: u32::from_be_bytes(raw[28..32].try_into().map_err(|_| HardeningError::InvalidInput)?),
                db_len: u64::from_be_bytes(raw[32..40].try_into().map_err(|_| HardeningError::InvalidInput)?),
                db_digest: raw[40..72].try_into().map_err(|_| HardeningError::InvalidInput)?,
                tag: raw[72..104].try_into().map_err(|_| HardeningError::InvalidInput)?,
            })
        }

        pub fn verify(
            &self,
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            db_len_digest: Option<(u64, &[u8; 32])>,
        ) -> Result<(), HardeningError> {
            let expected = anchor_mac(
                master,
                id,
                account,
                self.generation,
                self.nonce_epoch,
                self.reserved_counter,
                self.flags,
                self.db_len,
                &self.db_digest,
            )?;
            if !bool::from(expected.ct_eq(&self.tag)) {
                return Err(HardeningError::AuthenticationFailed);
            }
            if let Some((len, digest)) = db_len_digest {
                if len != self.db_len || !bool::from(digest.ct_eq(&self.db_digest)) {
                    return Err(HardeningError::AuthenticationFailed);
                }
            }
            Ok(())
        }
    }

    impl ProductionAnchor {
        pub fn seal_new(
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            generation: u64,
            nonce_epoch: u32,
            reserved_counter: u64,
            flags: u32,
            committed_seq: u64,
            committed_nonce_slot: u64,
            committed_chain: [u8; 32],
            pending_phase: u8,
            pending_nonce: [u8; 12],
            pending_seq: u64,
            pending_nonce_slot: u64,
            pending_meta_tag: [u8; 32],
        ) -> Result<Self, HardeningError> {
            let mut rec = Self {
                generation,
                nonce_epoch,
                reserved_counter,
                flags,
                committed_seq,
                committed_nonce_slot,
                committed_chain,
                pending_phase,
                pending_nonce,
                pending_seq,
                pending_nonce_slot,
                pending_meta_tag,
                tag: [0u8; 32],
            };
            rec.tag = production_anchor_mac(master, id, account, &rec)?;
            Ok(rec)
        }

        pub fn encode(&self) -> [u8; 173] {
            let mut out = [0u8; 173];
            out[0..8].copy_from_slice(b"ZFLANC4\0");
            out[8..16].copy_from_slice(&self.generation.to_be_bytes());
            out[16..20].copy_from_slice(&self.nonce_epoch.to_be_bytes());
            out[20..28].copy_from_slice(&self.reserved_counter.to_be_bytes());
            out[28..32].copy_from_slice(&self.flags.to_be_bytes());
            out[32..40].copy_from_slice(&self.committed_seq.to_be_bytes());
            out[40..48].copy_from_slice(&self.committed_nonce_slot.to_be_bytes());
            out[48..80].copy_from_slice(&self.committed_chain);
            out[80] = self.pending_phase;
            out[81..93].copy_from_slice(&self.pending_nonce);
            out[93..101].copy_from_slice(&self.pending_seq.to_be_bytes());
            out[101..109].copy_from_slice(&self.pending_nonce_slot.to_be_bytes());
            out[109..141].copy_from_slice(&self.pending_meta_tag);
            out[141..173].copy_from_slice(&self.tag);
            out
        }

        pub fn decode(raw: &[u8]) -> Result<Self, HardeningError> {
            if raw.len() != 173 || &raw[0..8] != b"ZFLANC4\0" {
                return Err(HardeningError::AuthenticationFailed);
            }
            Ok(Self {
                generation: u64::from_be_bytes(raw[8..16].try_into().map_err(|_| HardeningError::InvalidInput)?),
                nonce_epoch: u32::from_be_bytes(raw[16..20].try_into().map_err(|_| HardeningError::InvalidInput)?),
                reserved_counter: u64::from_be_bytes(raw[20..28].try_into().map_err(|_| HardeningError::InvalidInput)?),
                flags: u32::from_be_bytes(raw[28..32].try_into().map_err(|_| HardeningError::InvalidInput)?),
                committed_seq: u64::from_be_bytes(raw[32..40].try_into().map_err(|_| HardeningError::InvalidInput)?),
                committed_nonce_slot: u64::from_be_bytes(raw[40..48].try_into().map_err(|_| HardeningError::InvalidInput)?),
                committed_chain: raw[48..80].try_into().map_err(|_| HardeningError::InvalidInput)?,
                pending_phase: raw[80],
                pending_nonce: raw[81..93].try_into().map_err(|_| HardeningError::InvalidInput)?,
                pending_seq: u64::from_be_bytes(raw[93..101].try_into().map_err(|_| HardeningError::InvalidInput)?),
                pending_nonce_slot: u64::from_be_bytes(raw[101..109].try_into().map_err(|_| HardeningError::InvalidInput)?),
                pending_meta_tag: raw[109..141].try_into().map_err(|_| HardeningError::InvalidInput)?,
                tag: raw[141..173].try_into().map_err(|_| HardeningError::InvalidInput)?,
            })
        }

        pub fn verify(&self, master: &[u8; 32], id: &[u8; 32], account: &[u8]) -> Result<(), HardeningError> {
            let expected = production_anchor_mac(master, id, account, self)?;
            if !bool::from(expected.ct_eq(&self.tag)) {
                return Err(HardeningError::AuthenticationFailed);
            }
            Ok(())
        }
    }

    impl RecoveryManifest {
        pub fn seal_precomputed(
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            generation: u64,
            nonce_epoch: u32,
            db_len: u64,
            db_digest: [u8; 32],
            committed_seq: u64,
            committed_nonce_slot: u64,
            committed_chain: [u8; 32],
        ) -> Result<Self, HardeningError> {
            let tag = recovery_mac(
                master,
                id,
                account,
                generation,
                nonce_epoch,
                db_len,
                &db_digest,
                committed_seq,
                committed_nonce_slot,
                &committed_chain,
            )?;
            Ok(Self {
                archive_id: *id,
                generation,
                nonce_epoch,
                db_len,
                db_digest,
                committed_seq,
                committed_nonce_slot,
                committed_chain,
                tag,
            })
        }

        pub fn encode(&self) -> [u8; 172] {
            let mut out = [0u8; 172];
            out[0..8].copy_from_slice(b"ZFLREC4\0");
            out[8..40].copy_from_slice(&self.archive_id);
            out[40..48].copy_from_slice(&self.generation.to_be_bytes());
            out[48..52].copy_from_slice(&self.nonce_epoch.to_be_bytes());
            out[52..60].copy_from_slice(&self.db_len.to_be_bytes());
            out[60..92].copy_from_slice(&self.db_digest);
            out[92..100].copy_from_slice(&self.committed_seq.to_be_bytes());
            out[100..108].copy_from_slice(&self.committed_nonce_slot.to_be_bytes());
            out[108..140].copy_from_slice(&self.committed_chain);
            out[140..172].copy_from_slice(&self.tag);
            out
        }

        pub fn decode(raw: &[u8]) -> Result<Self, HardeningError> {
            if raw.len() != 172 || &raw[0..8] != b"ZFLREC4\0" {
                return Err(HardeningError::AuthenticationFailed);
            }
            Ok(Self {
                archive_id: raw[8..40].try_into().map_err(|_| HardeningError::InvalidInput)?,
                generation: u64::from_be_bytes(raw[40..48].try_into().map_err(|_| HardeningError::InvalidInput)?),
                nonce_epoch: u32::from_be_bytes(raw[48..52].try_into().map_err(|_| HardeningError::InvalidInput)?),
                db_len: u64::from_be_bytes(raw[52..60].try_into().map_err(|_| HardeningError::InvalidInput)?),
                db_digest: raw[60..92].try_into().map_err(|_| HardeningError::InvalidInput)?,
                committed_seq: u64::from_be_bytes(raw[92..100].try_into().map_err(|_| HardeningError::InvalidInput)?),
                committed_nonce_slot: u64::from_be_bytes(raw[100..108].try_into().map_err(|_| HardeningError::InvalidInput)?),
                committed_chain: raw[108..140].try_into().map_err(|_| HardeningError::InvalidInput)?,
                tag: raw[140..172].try_into().map_err(|_| HardeningError::InvalidInput)?,
            })
        }

        pub fn verify_stream(
            &self,
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            staged_db: &Path,
            stage_meta: &fs::Metadata,
        ) -> Result<(), HardeningError> {
            if !bool::from(self.archive_id.ct_eq(id)) {
                return Err(HardeningError::AuthenticationFailed);
            }
            let expected = recovery_mac(
                master,
                id,
                account,
                self.generation,
                self.nonce_epoch,
                self.db_len,
                &self.db_digest,
                self.committed_seq,
                self.committed_nonce_slot,
                &self.committed_chain,
            )?;
            if !bool::from(expected.ct_eq(&self.tag)) {
                return Err(HardeningError::AuthenticationFailed);
            }
            let (actual_len, actual_digest) = compute_file_digest_stream(master, id, staged_db, stage_meta)?;
            if actual_len != self.db_len || !bool::from(actual_digest.ct_eq(&self.db_digest)) {
                return Err(HardeningError::AuthenticationFailed);
            }
            Ok(())
        }
    }

    pub fn verify_db_commit_chain_streaming(
        db: &mut FixtureArchive,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        expected_seq: u64,
        expected_chain: &[u8; 32],
    ) -> Result<(), HardeningError> {
        let mut chain = logical_chain_seed(master, id, account)?;
        let mut cursor = 0i64;
        let mut prev_seq = 0i64;
        let mut count = 0u64;
        loop {
            let batch = db
                .stream_rows_after(cursor, 64)
                .map_err(|_| HardeningError::StructureInvalid)?;
            if batch.is_empty() {
                break;
            }
            for r in batch {
                if r.seq <= prev_seq || r.sealed.len() < 29 || r.sealed[0] != 1 {
                    return Err(HardeningError::AuthenticationFailed);
                }
                let route: [u8; 32] = r
                    .route_token
                    .as_slice()
                    .try_into()
                    .map_err(|_| HardeningError::StructureInvalid)?;
                let msg: [u8; 32] = r
                    .message_token
                    .as_slice()
                    .try_into()
                    .map_err(|_| HardeningError::StructureInvalid)?;
                let nonce: [u8; 12] = r
                    .sealed
                    .get(1..13)
                    .and_then(|s| s.try_into().ok())
                    .ok_or(HardeningError::StructureInvalid)?;
                let sh = sha256_bytes(&r.sealed);
                chain = logical_commit_step_legacy_v4(
                    master,
                    id,
                    &chain,
                    &nonce,
                    &route,
                    &msg,
                    r.timestamp,
                    &sh,
                    r.seq as u64,
                )?;
                prev_seq = r.seq;
                cursor = r.seq;
                count = count.saturating_add(1);
            }
        }
        if u64::try_from(prev_seq).ok() != Some(expected_seq)
            || (expected_seq == 0) != (count == 0)
            || !bool::from(chain.ct_eq(expected_chain))
        {
            return Err(HardeningError::AuthenticationFailed);
        }
        Ok(())
    }

    pub fn verify_db_prefix_commit_chain_streaming(
        db: &mut FixtureArchive,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        prefix_seq: u64,
        expected_prefix_chain: &[u8; 32],
        pending_seq: u64,
    ) -> Result<(), HardeningError> {
        if pending_seq <= prefix_seq {
            return Err(HardeningError::StructureInvalid);
        }
        let mut chain = logical_chain_seed(master, id, account)?;
        let mut cursor = 0i64;
        let mut prev_seq = 0i64;
        let mut prefix_count = 0u64;
        let mut saw_pending = false;
        loop {
            let batch = db
                .stream_rows_after(cursor, 64)
                .map_err(|_| HardeningError::StructureInvalid)?;
            if batch.is_empty() {
                break;
            }
            for r in batch {
                let r_seq = u64::try_from(r.seq).map_err(|_| HardeningError::StructureInvalid)?;
                if r.seq <= prev_seq || r.sealed.len() < 29 || r.sealed[0] != 1 {
                    return Err(HardeningError::AuthenticationFailed);
                }
                if r_seq <= prefix_seq {
                    let route: [u8; 32] = r
                        .route_token
                        .as_slice()
                        .try_into()
                        .map_err(|_| HardeningError::StructureInvalid)?;
                    let msg: [u8; 32] = r
                        .message_token
                        .as_slice()
                        .try_into()
                        .map_err(|_| HardeningError::StructureInvalid)?;
                    let nonce: [u8; 12] = r
                        .sealed
                        .get(1..13)
                        .and_then(|s| s.try_into().ok())
                        .ok_or(HardeningError::StructureInvalid)?;
                    let sh = sha256_bytes(&r.sealed);
                    chain = logical_commit_step_legacy_v4(
                        master,
                        id,
                        &chain,
                        &nonce,
                        &route,
                        &msg,
                        r.timestamp,
                        &sh,
                        r_seq,
                    )?;
                    prev_seq = r.seq;
                    prefix_count = prefix_count.saturating_add(1);
                } else if r_seq == pending_seq && !saw_pending {
                    saw_pending = true;
                } else {
                    return Err(HardeningError::AuthenticationFailed);
                }
                cursor = r.seq;
            }
        }
        if !saw_pending
            || u64::try_from(prev_seq).ok() != Some(prefix_seq)
            || (prefix_seq == 0) != (prefix_count == 0)
            || !bool::from(chain.ct_eq(expected_prefix_chain))
        {
            return Err(HardeningError::AuthenticationFailed);
        }
        Ok(())
    }

    pub fn verify_db_ledger_chain_streaming(
        db: &mut FixtureArchive,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        expected_seq: u64,
        expected_slot: u64,
        expected_chain: &[u8; 32],
    ) -> Result<(), HardeningError> {
        let (wm_seq, wm_slot, _) = db.watermarks_and_tail().map_err(|_| HardeningError::StructureInvalid)?;
        if u64::try_from(wm_seq).ok() != Some(expected_seq)
            || u64::try_from(wm_slot).ok() != Some(expected_slot)
            || expected_seq > expected_slot
        {
            return Err(HardeningError::AuthenticationFailed);
        }
        db.verify_aux_projection(sha256_bytes).map_err(|_| HardeningError::AuthenticationFailed)?;
        let mut chain = logical_chain_seed(master, id, account)?;
        let mut nonce_cursor = 0i64;
        let mut msg_cursor = 0i64;
        let mut prev_slot = 0u64;
        let mut prev_seq = 0u64;
        let mut msg_buf = std::collections::VecDeque::new();
        let mut msg_eof = false;

        loop {
            let nbatch = db
                .stream_nonces_after(nonce_cursor, 64)
                .map_err(|_| HardeningError::StructureInvalid)?;
            if nbatch.is_empty() {
                break;
            }
            for nr in nbatch {
                let slot = u64::try_from(nr.slot).map_err(|_| HardeningError::StructureInvalid)?;
                if slot != prev_slot.saturating_add(1) || slot > expected_slot {
                    return Err(HardeningError::AuthenticationFailed);
                }
                let nonce: [u8; 12] = nr
                    .nonce
                    .as_slice()
                    .try_into()
                    .map_err(|_| HardeningError::StructureInvalid)?;

                if msg_buf.is_empty() && !msg_eof {
                    let mb = db
                        .stream_rows_after(msg_cursor, 64)
                        .map_err(|_| HardeningError::StructureInvalid)?;
                    if mb.is_empty() {
                        msg_eof = true;
                    } else {
                        msg_cursor = mb.last().map(|r| r.seq).unwrap_or(msg_cursor);
                        msg_buf.extend(mb);
                    }
                }

                if let Some(mr) = msg_buf.front() {
                    if mr.sealed.len() < 29 || mr.sealed[0] != 1 {
                        return Err(HardeningError::AuthenticationFailed);
                    }
                }

                let matches_head = msg_buf
                    .front()
                    .is_some_and(|mr| mr.sealed.get(1..13) == Some(nonce.as_slice()));

                let witness = nr.aux_witness().map_err(|_| HardeningError::StructureInvalid)?;
                if matches_head {
                    if witness.is_some() { return Err(HardeningError::AuthenticationFailed); }
                    let mr = msg_buf.pop_front().expect("checked");
                    let seq = u64::try_from(mr.seq).map_err(|_| HardeningError::StructureInvalid)?;
                    if seq != prev_seq.saturating_add(1) || seq > expected_seq {
                        return Err(HardeningError::AuthenticationFailed);
                    }
                    let route: [u8; 32] = mr
                        .route_token
                        .as_slice()
                        .try_into()
                        .map_err(|_| HardeningError::StructureInvalid)?;
                    let msg: [u8; 32] = mr
                        .message_token
                        .as_slice()
                        .try_into()
                        .map_err(|_| HardeningError::StructureInvalid)?;
                    let sh = sha256_bytes(&mr.sealed);
                    chain = logical_commit_step(
                        master,
                        id,
                        &chain,
                        &nonce,
                        &route,
                        &msg,
                        mr.timestamp,
                        &sh,
                        seq,
                        slot,
                    )?;
                    prev_seq = seq;
                } else if let Some(witness) = witness {
                    chain = logical_aux_step(master, id, &chain, &nonce, slot, &witness)?;
                } else {
                    chain = logical_burned_nonce_step(master, id, &chain, &nonce, slot)?;
                }
                prev_slot = slot;
                nonce_cursor = nr.slot;
            }
        }
        if msg_buf.is_empty() && !msg_eof {
            let tail_rows = db
                .stream_rows_after(msg_cursor, 64)
                .map_err(|_| HardeningError::StructureInvalid)?;
            if !tail_rows.is_empty() {
                return Err(HardeningError::AuthenticationFailed);
            }
        }
        if !msg_buf.is_empty()
            || prev_slot != expected_slot
            || prev_seq != expected_seq
            || !bool::from(chain.ct_eq(expected_chain))
        {
            return Err(HardeningError::AuthenticationFailed);
        }
        Ok(())
    }

    pub fn verify_db_ledger_prefix_chain_streaming(
        db: &mut FixtureArchive,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        prefix_seq: u64,
        prefix_slot: u64,
        expected_prefix_chain: &[u8; 32],
        pending_seq: u64,
        pending_slot: u64,
        pending_nonce: &[u8; 12],
    ) -> Result<(), HardeningError> {
        if pending_slot != prefix_slot.saturating_add(1)
            || (pending_seq != prefix_seq && pending_seq != prefix_seq.saturating_add(1))
        {
            return Err(HardeningError::StructureInvalid);
        }
        let (wm_seq, wm_slot, _) = db.watermarks_and_tail().map_err(|_| HardeningError::StructureInvalid)?;
        if u64::try_from(wm_seq).ok() != Some(pending_seq)
            || u64::try_from(wm_slot).ok() != Some(pending_slot)
        {
            return Err(HardeningError::AuthenticationFailed);
        }
        db.verify_aux_projection(sha256_bytes).map_err(|_| HardeningError::AuthenticationFailed)?;
        let mut chain = logical_chain_seed(master, id, account)?;
        let mut nonce_cursor = 0i64;
        let mut msg_cursor = 0i64;
        let mut prev_slot = 0u64;
        let mut prev_seq = 0u64;
        let mut msg_buf = std::collections::VecDeque::new();
        let mut msg_eof = false;
        let mut saw_pending_slot = false;
        let mut saw_pending_msg = pending_seq == prefix_seq;

        loop {
            let nbatch = db
                .stream_nonces_after(nonce_cursor, 64)
                .map_err(|_| HardeningError::StructureInvalid)?;
            if nbatch.is_empty() {
                break;
            }
            for nr in nbatch {
                let slot = u64::try_from(nr.slot).map_err(|_| HardeningError::StructureInvalid)?;
                if slot != prev_slot.saturating_add(1) || slot > pending_slot {
                    return Err(HardeningError::AuthenticationFailed);
                }
                let nonce: [u8; 12] = nr
                    .nonce
                    .as_slice()
                    .try_into()
                    .map_err(|_| HardeningError::StructureInvalid)?;

                if msg_buf.is_empty() && !msg_eof {
                    let mb = db
                        .stream_rows_after(msg_cursor, 64)
                        .map_err(|_| HardeningError::StructureInvalid)?;
                    if mb.is_empty() {
                        msg_eof = true;
                    } else {
                        msg_cursor = mb.last().map(|r| r.seq).unwrap_or(msg_cursor);
                        msg_buf.extend(mb);
                    }
                }

                let witness = nr.aux_witness().map_err(|_| HardeningError::StructureInvalid)?;
                if slot <= prefix_slot {
                    if let Some(mr) = msg_buf.front() {
                        if mr.sealed.len() < 29 || mr.sealed[0] != 1 {
                            return Err(HardeningError::AuthenticationFailed);
                        }
                    }
                    let matches_head = msg_buf.front().is_some_and(|mr| {
                        u64::try_from(mr.seq).ok().is_some_and(|s| s <= prefix_seq)
                            && mr.sealed.get(1..13) == Some(nonce.as_slice())
                    });
                    if matches_head {
                        if witness.is_some() { return Err(HardeningError::AuthenticationFailed); }
                        let mr = msg_buf.pop_front().expect("checked");
                        let seq = u64::try_from(mr.seq).map_err(|_| HardeningError::StructureInvalid)?;
                        if seq != prev_seq.saturating_add(1) || seq > prefix_seq {
                            return Err(HardeningError::AuthenticationFailed);
                        }
                        let route: [u8; 32] = mr
                            .route_token
                            .as_slice()
                            .try_into()
                            .map_err(|_| HardeningError::StructureInvalid)?;
                        let msg: [u8; 32] = mr
                            .message_token
                            .as_slice()
                            .try_into()
                            .map_err(|_| HardeningError::StructureInvalid)?;
                        let sh = sha256_bytes(&mr.sealed);
                        chain = logical_commit_step(
                            master,
                            id,
                            &chain,
                            &nonce,
                            &route,
                            &msg,
                            mr.timestamp,
                            &sh,
                            seq,
                            slot,
                        )?;
                        prev_seq = seq;
                    } else if let Some(witness) = witness {
                        chain = logical_aux_step(master, id, &chain, &nonce, slot, &witness)?;
                    } else {
                        chain = logical_burned_nonce_step(master, id, &chain, &nonce, slot)?;
                    }
                } else if slot == pending_slot && !saw_pending_slot {
                    if !bool::from(nonce.ct_eq(pending_nonce)) {
                        return Err(HardeningError::AuthenticationFailed);
                    }
                    saw_pending_slot = true;
                    if pending_seq > prefix_seq {
                        if witness.is_some() { return Err(HardeningError::AuthenticationFailed); }
                        let Some(mr) = msg_buf.pop_front() else {
                            return Err(HardeningError::AuthenticationFailed);
                        };
                        let seq = u64::try_from(mr.seq).map_err(|_| HardeningError::StructureInvalid)?;
                        if seq != pending_seq
                            || prev_seq != prefix_seq
                            || mr.sealed.len() < 29
                            || mr.sealed[0] != 1
                            || mr.sealed.get(1..13) != Some(pending_nonce.as_slice())
                        {
                            return Err(HardeningError::AuthenticationFailed);
                        }
                        saw_pending_msg = true;
                    }
                } else {
                    return Err(HardeningError::AuthenticationFailed);
                }
                prev_slot = slot;
                nonce_cursor = nr.slot;
            }
        }
        if msg_buf.is_empty() && !msg_eof {
            let tail_rows = db
                .stream_rows_after(msg_cursor, 64)
                .map_err(|_| HardeningError::StructureInvalid)?;
            if !tail_rows.is_empty() {
                return Err(HardeningError::AuthenticationFailed);
            }
        }
        if !saw_pending_slot
            || !saw_pending_msg
            || !msg_buf.is_empty()
            || prev_slot != pending_slot
            || prev_seq != prefix_seq
            || !bool::from(chain.ct_eq(expected_prefix_chain))
        {
            return Err(HardeningError::AuthenticationFailed);
        }
        Ok(())
    }

    pub fn verify_db_chain_for_flags(
        db: &mut FixtureArchive,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        flags: u32,
        expected_seq: u64,
        expected_slot: u64,
        expected_chain: &[u8; 32],
        require_v2: bool,
    ) -> Result<(), HardeningError> {
        if (flags & ANCHOR_FLAG_LEDGER_CHAIN_V2) != 0 {
            verify_db_ledger_chain_streaming(
                db,
                master,
                id,
                account,
                expected_seq,
                expected_slot,
                expected_chain,
            )
        } else if require_v2 && (expected_seq > 0 || expected_slot > 0) {
            Err(HardeningError::AuthenticationFailed)
        } else {
            verify_db_commit_chain_streaming(db, master, id, account, expected_seq, expected_chain)
        }
    }

    pub fn verify_stage_db_and_chain_readonly(
        db_path: &Path,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        expected_seq: u64,
        expected_slot: u64,
        expected_chain: &[u8; 32],
    ) -> Result<(), HardeningError> {
        let tag = identity_tag(master, id, account).map_err(|_| HardeningError::AuthenticationFailed)?;
        let mut db = FixtureArchive::verify_personal_or_lab_readonly(db_path, |row| {
            bool::from(row.archive_id.as_slice().ct_eq(id.as_slice()) & row.tag.as_slice().ct_eq(tag.as_slice()))
        })
        .map_err(|_| HardeningError::AuthenticationFailed)?;
        let (cur_seq, cur_slot, _) = db.watermarks_and_tail().map_err(|_| HardeningError::StructureInvalid)?;
        if u64::try_from(cur_seq).ok() != Some(expected_seq) || u64::try_from(cur_slot).ok() != Some(expected_slot) {
            return Err(HardeningError::AuthenticationFailed);
        }
        verify_db_ledger_chain_streaming(
            &mut db,
            master,
            id,
            account,
            expected_seq,
            expected_slot,
            expected_chain,
        )
    }

    pub fn verify_private_dir(dir: &Path) -> Result<fs::Metadata, HardeningError> {
        let meta = fs::symlink_metadata(dir).map_err(|_| HardeningError::InsecureMetadata)?;
        if !meta.is_dir() || (meta.mode() & 0o7777) != 0o700 {
            return Err(HardeningError::InsecureMetadata);
        }
        Ok(meta)
    }

    fn read_verified_small_file(path: &Path, dir_meta: &fs::Metadata, max_len: u64) -> Result<Vec<u8>, HardeningError> {
        let m = fs::symlink_metadata(path).map_err(|_| HardeningError::InsecureMetadata)?;
        if !m.is_file() || (m.mode() & 0o7777) != 0o600 || m.nlink() != 1 || m.uid() != dir_meta.uid() || m.len() == 0 || m.len() > max_len {
            return Err(HardeningError::InsecureMetadata);
        }
        let f = fs::File::open(path).map_err(|_| HardeningError::IoFailed)?;
        let mut buf = Vec::new();
        f.take(max_len + 1).read_to_end(&mut buf).map_err(|_| HardeningError::IoFailed)?;
        if buf.len() as u64 != m.len() {
            return Err(HardeningError::IoFailed);
        }
        Ok(buf)
    }

    fn sync_dir(dir: &Path) -> Result<(), HardeningError> {
        let d = fs::File::open(dir).map_err(|_| HardeningError::IoFailed)?;
        d.sync_all().map_err(|_| HardeningError::IoFailed)
    }

    pub(super) fn write_atomic_private(dir: &Path, target: &Path, bytes: &[u8]) -> Result<(), HardeningError> {
        verify_private_dir(dir)?;
        let tmp = dir.join(format!(
            ".{}.tmp.{}",
            target.file_name().and_then(|s| s.to_str()).unwrap_or("file"),
            std::process::id()
        ));
        let _ = fs::remove_file(&tmp);
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|_| HardeningError::IoFailed)?;
        if f.write_all(bytes).is_err() || f.sync_all().is_err() {
            let _ = fs::remove_file(&tmp);
            return Err(HardeningError::IoFailed);
        }
        drop(f);
        fs::rename(&tmp, target).map_err(|_| {
            let _ = fs::remove_file(&tmp);
            HardeningError::IoFailed
        })?;
        fs::set_permissions(target, fs::Permissions::from_mode(0o600)).map_err(|_| HardeningError::IoFailed)?;
        sync_dir(dir)
    }

    /// Bounded 64 KiB streaming atomic file copy into `target` (`0600` inside verified `0700` `dir`).
    pub fn stream_copy_atomic_private(src_path: &Path, dir: &Path, target: &Path) -> Result<u64, HardeningError> {
        let dmeta = verify_private_dir(dir)?;
        let src_parent = src_path.parent().ok_or(HardeningError::InvalidInput)?;
        let src_dir_meta = verify_private_dir(src_parent)?;
        let sm = fs::symlink_metadata(src_path).map_err(|_| HardeningError::InsecureMetadata)?;
        if !sm.is_file() || (sm.mode() & 0o7777) != 0o600 || sm.nlink() != 1 || sm.uid() != src_dir_meta.uid() || sm.len() == 0 || sm.len() > MAX_SAFE_ARCHIVE_BYTES {
            return Err(HardeningError::InsecureMetadata);
        }
        let _ = dmeta;
        let mut src = fs::File::open(src_path).map_err(|_| HardeningError::IoFailed)?;
        let tmp = dir.join(format!(
            ".{}.stream.{}",
            target.file_name().and_then(|s| s.to_str()).unwrap_or("file"),
            std::process::id()
        ));
        let _ = fs::remove_file(&tmp);
        let mut dst = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|_| HardeningError::IoFailed)?;
        let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
        let mut total: u64 = 0;
        loop {
            let n = src.read(&mut buf).map_err(|_| {
                let _ = fs::remove_file(&tmp);
                HardeningError::IoFailed
            })?;
            if n == 0 {
                break;
            }
            if dst.write_all(&buf[..n]).is_err() {
                let _ = fs::remove_file(&tmp);
                return Err(HardeningError::IoFailed);
            }
            total += n as u64;
        }
        if total != sm.len() || dst.sync_all().is_err() {
            let _ = fs::remove_file(&tmp);
            return Err(HardeningError::IoFailed);
        }
        drop(dst);
        fs::rename(&tmp, target).map_err(|_| {
            let _ = fs::remove_file(&tmp);
            HardeningError::IoFailed
        })?;
        fs::set_permissions(target, fs::Permissions::from_mode(0o600)).map_err(|_| HardeningError::IoFailed)?;
        sync_dir(dir)?;
        Ok(total)
    }

    pub fn load_anchor(
        anchor_path: &Path,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        db_len_digest: Option<(u64, &[u8; 32])>,
    ) -> Result<AnchorRecord, HardeningError> {
        let dir = anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
        let dmeta = verify_private_dir(dir)?;
        let raw = read_verified_small_file(anchor_path, &dmeta, 1024)?;
        let rec = AnchorRecord::decode(&raw)?;
        rec.verify(master, id, account, db_len_digest)?;
        Ok(rec)
    }

    pub fn save_anchor_monotonic(
        anchor_path: &Path,
        next: &AnchorRecord,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
    ) -> Result<(), HardeningError> {
        let dir = anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
        verify_private_dir(dir)?;
        next.verify(master, id, account, None)?;
        if anchor_path.symlink_metadata().is_ok() {
            let cur = load_anchor(anchor_path, master, id, account, None)?;
            if next.generation < cur.generation
                || next.nonce_epoch < cur.nonce_epoch
                || (next.nonce_epoch == cur.nonce_epoch && next.reserved_counter < cur.reserved_counter)
            {
                return Err(HardeningError::DowngradeRejected);
            }
        }
        write_atomic_private(dir, anchor_path, &next.encode())
    }

    pub fn resolve_anchor_dir(db_path: &Path) -> Option<PathBuf> {
        let db_parent = db_path.parent()?;
        let store_root = db_parent.parent()?;
        Some(store_root.join(".zfl-archive-anchor-v3"))
    }

    pub fn anchor_file_for_id(anchor_dir: &Path, id: &[u8; 32]) -> PathBuf {
        let hex8: String = id[0..8].iter().map(|b| format!("{b:02x}")).collect();
        anchor_dir.join(format!("anchor-v4-{hex8}.bin"))
    }

    pub fn load_production_anchor(
        anchor_path: &Path,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
    ) -> Result<ProductionAnchor, HardeningError> {
        let dir = anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
        let dmeta = verify_private_dir(dir)?;
        let raw = read_verified_small_file(anchor_path, &dmeta, 1024)?;
        let rec = ProductionAnchor::decode(&raw)?;
        rec.verify(master, id, account)?;
        Ok(rec)
    }

    pub fn save_production_anchor_monotonic(
        anchor_path: &Path,
        next: &ProductionAnchor,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
    ) -> Result<(), HardeningError> {
        let dir = anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
        verify_private_dir(dir)?;
        next.verify(master, id, account)?;
        if anchor_path.symlink_metadata().is_ok() {
            let cur = load_production_anchor(anchor_path, master, id, account)?;
            if next.generation < cur.generation
                || next.nonce_epoch < cur.nonce_epoch
                || (next.nonce_epoch == cur.nonce_epoch && next.reserved_counter < cur.reserved_counter)
            {
                return Err(HardeningError::DowngradeRejected);
            }
        }
        write_atomic_private(dir, anchor_path, &next.encode())
    }

    /// True kernel POSIX `flock(LOCK_EX | LOCK_NB)` writer lease.
    /// Automatically released by OS kernel if the holding process aborts or receives SIGKILL.
    pub struct WriterLease {
        _file: fs::File,
    }

    impl WriterLease {
        pub fn acquire(dir: &Path) -> Result<Self, HardeningError> {
            let dmeta = verify_private_dir(dir)?;
            let lock_path = dir.join("archive.v3.lock");
            if let Ok(existing) = fs::symlink_metadata(&lock_path) {
                if !existing.is_file() || (existing.mode() & 0o7777) != 0o600 || existing.nlink() != 1 || existing.uid() != dmeta.uid() {
                    return Err(HardeningError::InsecureMetadata);
                }
            }
            let mut f = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .mode(0o600)
                .open(&lock_path)
                .map_err(|_| HardeningError::IoFailed)?;
            let lmeta = fs::symlink_metadata(&lock_path).map_err(|_| HardeningError::InsecureMetadata)?;
            let fmeta = f.metadata().map_err(|_| HardeningError::IoFailed)?;
            if !lmeta.is_file() || lmeta.dev() != fmeta.dev() || lmeta.ino() != fmeta.ino() || lmeta.nlink() != 1 {
                return Err(HardeningError::InsecureMetadata);
            }
            let rc = unsafe { flock(f.as_raw_fd(), LOCK_EX | LOCK_NB) };
            if rc != 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::WouldBlock || err.raw_os_error() == Some(11) || err.raw_os_error() == Some(35) {
                    return Err(HardeningError::ConcurrentWriter);
                }
                return Err(HardeningError::IoFailed);
            }
            let _ = f.set_len(0);
            let _ = writeln!(f, "{}", std::process::id());
            let _ = f.sync_data();
            Ok(Self { _file: f })
        }
    }

    pub struct EpochWriter {
        pub db_path: PathBuf,
        pub anchor_path: PathBuf,
        pub lease: WriterLease,
        pub anchor: ProductionAnchor,
    }

    pub fn verify_archive_identity_readonly(
        db_path: &Path,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
    ) -> Result<(), HardeningError> {
        let tag = identity_tag(master, id, account).map_err(|_| HardeningError::AuthenticationFailed)?;
        let mut db = FixtureArchive::verify_personal_or_lab_readonly(db_path, |row| {
            bool::from(row.archive_id.as_slice().ct_eq(id.as_slice()) & row.tag.as_slice().ct_eq(tag.as_slice()))
        })
        .map_err(|_| HardeningError::AuthenticationFailed)?;
        let _ = db.watermarks_and_tail().map_err(|_| HardeningError::StructureInvalid)?;
        Ok(())
    }

    impl EpochWriter {
        pub fn open(
            db_path: PathBuf,
            anchor_path: PathBuf,
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
        ) -> Result<Self, HardeningError> {
            let parent = db_path.parent().ok_or(HardeningError::InvalidInput)?;
            let anchor_parent = anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
            let _ = verify_private_dir(parent)?;
            let lease = WriterLease::acquire(anchor_parent)?;
            for suffix in ["archive.sqlite-journal", "archive.sqlite-wal", "archive.sqlite-shm"] {
                if parent.join(suffix).symlink_metadata().is_ok() {
                    return Err(HardeningError::StructureInvalid);
                }
            }
            if anchor_parent.join("promotion.active").symlink_metadata().is_ok() {
                return Err(HardeningError::ConcurrentWriter);
            }
            let anchor = load_production_anchor(&anchor_path, master, id, account)?;
            if (anchor.flags & ANCHOR_FLAG_RESTORED_READONLY) != 0 {
                return Err(HardeningError::ReadOnlyRestored);
            }
            if (anchor.flags & ANCHOR_FLAG_LEDGER_CHAIN_V2) == 0
                && (anchor.committed_seq > 0 || anchor.committed_nonce_slot > 0)
            {
                return Err(HardeningError::AuthenticationFailed);
            }
            if anchor.pending_phase != PENDING_PHASE_CLEAN {
                return Err(HardeningError::StructureInvalid);
            }
            verify_stage_db_and_chain_readonly(
                &db_path,
                master,
                id,
                account,
                anchor.committed_seq,
                anchor.committed_nonce_slot,
                &anchor.committed_chain,
            )?;
            Ok(Self {
                db_path,
                anchor_path,
                lease,
                anchor,
            })
        }

        pub fn write_with_epoch_nonce<F>(
            &mut self,
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            route: &[u8; 32],
            message: &[u8; 32],
            timestamp: i64,
            seal: F,
        ) -> Result<[u8; 12], HardeningError>
        where
            F: FnOnce(&[u8; 12]) -> Option<Vec<u8>>,
        {
            if (self.anchor.flags & ANCHOR_FLAG_RESTORED_READONLY) != 0 {
                return Err(HardeningError::ReadOnlyRestored);
            }
            let parent = self.db_path.parent().ok_or(HardeningError::InvalidInput)?;
            let _ = verify_private_dir(parent)?;
            let next_counter = self
                .anchor
                .reserved_counter
                .checked_add(1)
                .ok_or(HardeningError::DowngradeRejected)?;
            let mut nonce = [0u8; 12];
            nonce[0..4].copy_from_slice(&self.anchor.nonce_epoch.to_be_bytes());
            nonce[4..12].copy_from_slice(&next_counter.to_be_bytes());
            let pending_seq = self.anchor.committed_seq.checked_add(1).ok_or(HardeningError::DowngradeRejected)?;
            let pending_slot = self.anchor.committed_nonce_slot.checked_add(1).ok_or(HardeningError::DowngradeRejected)?;

            let pre_anchor = ProductionAnchor::seal_new(
                master,
                id,
                account,
                self.anchor.generation.checked_add(1).ok_or(HardeningError::DowngradeRejected)?,
                self.anchor.nonce_epoch,
                next_counter,
                self.anchor.flags | ANCHOR_FLAG_LEDGER_CHAIN_V2,
                self.anchor.committed_seq,
                self.anchor.committed_nonce_slot,
                self.anchor.committed_chain,
                PENDING_PHASE_COMMIT,
                nonce,
                pending_seq,
                pending_slot,
                [0u8; 32],
            )?;
            save_production_anchor_monotonic(&self.anchor_path, &pre_anchor, master, id, account)?;
            self.anchor = pre_anchor;

            let mut db = FixtureArchive::reopen(&self.db_path).map_err(|_| HardeningError::IoFailed)?;
            let mut sealed_sha_opt: Option<[u8; 32]> = None;
            let res = db.write_once(&nonce, route, message, timestamp, |n| {
                let s = seal(n)?;
                sealed_sha_opt = Some(sha256_bytes(&s));
                Some(s)
            });
            let wm = db.watermarks_and_tail();
            drop(db);
            if res.is_err() {
                if let Ok((_, cur_slot, _)) = wm {
                    if let Ok(cur_slot_u64) = u64::try_from(cur_slot) {
                        let burned_chain = if cur_slot_u64 == pending_slot {
                            logical_burned_nonce_step(
                                master,
                                id,
                                &self.anchor.committed_chain,
                                &nonce,
                                cur_slot_u64,
                            )
                            .unwrap_or(self.anchor.committed_chain)
                        } else {
                            self.anchor.committed_chain
                        };
                        if let Ok(cleaned) = ProductionAnchor::seal_new(
                            master,
                            id,
                            account,
                            self.anchor.generation.checked_add(1).ok_or(HardeningError::DowngradeRejected)?,
                            self.anchor.nonce_epoch,
                            next_counter,
                            self.anchor.flags | ANCHOR_FLAG_LEDGER_CHAIN_V2,
                            self.anchor.committed_seq,
                            cur_slot_u64,
                            burned_chain,
                            PENDING_PHASE_CLEAN,
                            [0u8; 12],
                            0,
                            0,
                            [0u8; 32],
                        ) {
                            let _ = save_production_anchor_monotonic(&self.anchor_path, &cleaned, master, id, account);
                            self.anchor = cleaned;
                        }
                    }
                }
                return Err(HardeningError::IoFailed);
            }

            let sealed_sha = sealed_sha_opt.ok_or(HardeningError::IoFailed)?;
            let (cur_seq, cur_slot, _) = wm.map_err(|_| HardeningError::StructureInvalid)?;
            let cur_seq_u64 = u64::try_from(cur_seq).map_err(|_| HardeningError::StructureInvalid)?;
            let cur_slot_u64 = u64::try_from(cur_slot).map_err(|_| HardeningError::StructureInvalid)?;
            let next_chain = logical_commit_step(
                master,
                id,
                &self.anchor.committed_chain,
                &nonce,
                route,
                message,
                timestamp,
                &sealed_sha,
                cur_seq_u64,
                cur_slot_u64,
            )?;
            let post_anchor = ProductionAnchor::seal_new(
                master,
                id,
                account,
                self.anchor.generation.checked_add(1).ok_or(HardeningError::DowngradeRejected)?,
                self.anchor.nonce_epoch,
                next_counter,
                self.anchor.flags | ANCHOR_FLAG_LEDGER_CHAIN_V2,
                cur_seq_u64,
                cur_slot_u64,
                next_chain,
                PENDING_PHASE_CLEAN,
                [0u8; 12],
                0,
                0,
                [0u8; 32],
            )?;
            save_production_anchor_monotonic(&self.anchor_path, &post_anchor, master, id, account)?;
            self.anchor = post_anchor;
            Ok(nonce)
        }
    }

    fn remove_file_strict(path: &Path, dir: &Path) -> Result<(), HardeningError> {
        match fs::remove_file(path) {
            Ok(()) => sync_dir(dir),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(HardeningError::IoFailed),
        }
    }

    fn random_tx_id() -> [u8; 16] {
        use rand::RngExt as _;
        let mut rng = rand::rng();
        let hi: u64 = rng.random();
        let lo: u64 = rng.random();
        let mut out = [0u8; 16];
        out[0..8].copy_from_slice(&hi.to_be_bytes());
        out[8..16].copy_from_slice(&lo.to_be_bytes());
        out
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct PromotionIntent {
        pub flags: u32,
        pub tx_id: [u8; 16],
        pub pre_generation: u64,
        pub pre_nonce_epoch: u32,
        pub pre_committed_seq: u64,
        pub pre_committed_slot: u64,
        pub pre_committed_chain: [u8; 32],
        pub post_generation: u64,
        pub post_nonce_epoch: u32,
        pub orig_len: u64,
        pub orig_digest: [u8; 32],
        pub orig_anchor_digest: [u8; 32],
        pub tag: [u8; 32],
    }

    impl PromotionIntent {
        fn mac_for_body(
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            body: &[u8],
        ) -> Result<[u8; 32], HardeningError> {
            let k = derive_subkey(master, id, b"zapfast-legacy/archive/v4/promotion-intent")?;
            let acct_len = u16::try_from(account.len()).map_err(|_| HardeningError::InvalidInput)?;
            RustCryptoProvider
                .hmac_sha256(
                    &*k,
                    &[
                        b"zfl/archive/promotion-intent/v2\0",
                        id,
                        &acct_len.to_be_bytes(),
                        account,
                        body,
                    ],
                )
                .map_err(|_| HardeningError::AuthenticationFailed)
        }

        pub fn seal(
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            tx_id: [u8; 16],
            pre_anchor: &ProductionAnchor,
            post_generation: u64,
            post_nonce_epoch: u32,
            orig_len: u64,
            orig_digest: [u8; 32],
            orig_anchor_digest: [u8; 32],
        ) -> Result<Self, HardeningError> {
            let mut body = [0u8; 172];
            body[0..8].copy_from_slice(b"ZFLPRM2\0");
            body[8..12].copy_from_slice(&1u32.to_be_bytes());
            body[12..28].copy_from_slice(&tx_id);
            body[28..36].copy_from_slice(&pre_anchor.generation.to_be_bytes());
            body[36..40].copy_from_slice(&pre_anchor.nonce_epoch.to_be_bytes());
            body[40..48].copy_from_slice(&pre_anchor.committed_seq.to_be_bytes());
            body[48..56].copy_from_slice(&pre_anchor.committed_nonce_slot.to_be_bytes());
            body[56..88].copy_from_slice(&pre_anchor.committed_chain);
            body[88..96].copy_from_slice(&post_generation.to_be_bytes());
            body[96..100].copy_from_slice(&post_nonce_epoch.to_be_bytes());
            body[100..108].copy_from_slice(&orig_len.to_be_bytes());
            body[108..140].copy_from_slice(&orig_digest);
            body[140..172].copy_from_slice(&orig_anchor_digest);
            let tag = Self::mac_for_body(master, id, account, &body)?;
            Ok(Self {
                flags: 1,
                tx_id,
                pre_generation: pre_anchor.generation,
                pre_nonce_epoch: pre_anchor.nonce_epoch,
                pre_committed_seq: pre_anchor.committed_seq,
                pre_committed_slot: pre_anchor.committed_nonce_slot,
                pre_committed_chain: pre_anchor.committed_chain,
                post_generation,
                post_nonce_epoch,
                orig_len,
                orig_digest,
                orig_anchor_digest,
                tag,
            })
        }

        pub fn encode(&self) -> [u8; 204] {
            let mut out = [0u8; 204];
            out[0..8].copy_from_slice(b"ZFLPRM2\0");
            out[8..12].copy_from_slice(&self.flags.to_be_bytes());
            out[12..28].copy_from_slice(&self.tx_id);
            out[28..36].copy_from_slice(&self.pre_generation.to_be_bytes());
            out[36..40].copy_from_slice(&self.pre_nonce_epoch.to_be_bytes());
            out[40..48].copy_from_slice(&self.pre_committed_seq.to_be_bytes());
            out[48..56].copy_from_slice(&self.pre_committed_slot.to_be_bytes());
            out[56..88].copy_from_slice(&self.pre_committed_chain);
            out[88..96].copy_from_slice(&self.post_generation.to_be_bytes());
            out[96..100].copy_from_slice(&self.post_nonce_epoch.to_be_bytes());
            out[100..108].copy_from_slice(&self.orig_len.to_be_bytes());
            out[108..140].copy_from_slice(&self.orig_digest);
            out[140..172].copy_from_slice(&self.orig_anchor_digest);
            out[172..204].copy_from_slice(&self.tag);
            out
        }

        pub fn decode_and_verify(
            raw: &[u8],
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
        ) -> Result<Self, HardeningError> {
            if raw.len() != 204 || &raw[0..8] != b"ZFLPRM2\0" {
                return Err(HardeningError::AuthenticationFailed);
            }
            let expected = Self::mac_for_body(master, id, account, &raw[0..172])?;
            if !bool::from(expected.ct_eq(&raw[172..204])) {
                return Err(HardeningError::AuthenticationFailed);
            }
            let flags = u32::from_be_bytes(raw[8..12].try_into().map_err(|_| HardeningError::InvalidInput)?);
            if flags != 1 {
                return Err(HardeningError::AuthenticationFailed);
            }
            Ok(Self {
                flags,
                tx_id: raw[12..28].try_into().map_err(|_| HardeningError::InvalidInput)?,
                pre_generation: u64::from_be_bytes(raw[28..36].try_into().map_err(|_| HardeningError::InvalidInput)?),
                pre_nonce_epoch: u32::from_be_bytes(raw[36..40].try_into().map_err(|_| HardeningError::InvalidInput)?),
                pre_committed_seq: u64::from_be_bytes(raw[40..48].try_into().map_err(|_| HardeningError::InvalidInput)?),
                pre_committed_slot: u64::from_be_bytes(raw[48..56].try_into().map_err(|_| HardeningError::InvalidInput)?),
                pre_committed_chain: raw[56..88].try_into().map_err(|_| HardeningError::InvalidInput)?,
                post_generation: u64::from_be_bytes(raw[88..96].try_into().map_err(|_| HardeningError::InvalidInput)?),
                post_nonce_epoch: u32::from_be_bytes(raw[96..100].try_into().map_err(|_| HardeningError::InvalidInput)?),
                orig_len: u64::from_be_bytes(raw[100..108].try_into().map_err(|_| HardeningError::InvalidInput)?),
                orig_digest: raw[108..140].try_into().map_err(|_| HardeningError::InvalidInput)?,
                orig_anchor_digest: raw[140..172].try_into().map_err(|_| HardeningError::InvalidInput)?,
                tag: raw[172..204].try_into().map_err(|_| HardeningError::InvalidInput)?,
            })
        }
    }

    pub fn stage_recovery_copy(
        source_db: &Path,
        source_anchor_path: &Path,
        stage_dir: &Path,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        available_bytes: u64,
    ) -> Result<(PathBuf, PathBuf), HardeningError> {
        let src_parent = source_db.parent().ok_or(HardeningError::InvalidInput)?;
        let anchor_parent = source_anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
        let src_meta = verify_private_dir(src_parent)?;
        verify_private_dir(anchor_parent)?;
        let _lease = WriterLease::acquire(anchor_parent)?;
        for suffix in ["archive.sqlite-journal", "archive.sqlite-wal", "archive.sqlite-shm"] {
            if src_parent.join(suffix).symlink_metadata().is_ok() {
                return Err(HardeningError::StructureInvalid);
            }
        }
        if anchor_parent.join("promotion.active").symlink_metadata().is_ok() {
            return Err(HardeningError::ConcurrentWriter);
        }
        let anchor = load_production_anchor(source_anchor_path, master, id, account)?;
        if (anchor.flags & ANCHOR_FLAG_LEDGER_CHAIN_V2) == 0
            && (anchor.committed_seq > 0 || anchor.committed_nonce_slot > 0)
        {
            return Err(HardeningError::AuthenticationFailed);
        }
        if anchor.pending_phase != PENDING_PHASE_CLEAN {
            return Err(HardeningError::StructureInvalid);
        }
        verify_stage_db_and_chain_readonly(
            source_db,
            master,
            id,
            account,
            anchor.committed_seq,
            anchor.committed_nonce_slot,
            &anchor.committed_chain,
        )?;
        let (db_len, db_digest) = compute_file_digest_stream(master, id, source_db, &src_meta)?;

        let required = db_len.saturating_add(4096);
        if available_bytes < required {
            return Err(HardeningError::InsufficientSpace);
        }

        if stage_dir.symlink_metadata().is_err() {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(stage_dir)
                .map_err(|_| HardeningError::IoFailed)?;
        }
        let stage_meta = verify_private_dir(stage_dir)?;
        let staged_db = stage_dir.join("staged.sqlite");
        let staged_manifest = stage_dir.join("staged.manifest");
        stream_copy_atomic_private(source_db, stage_dir, &staged_db)?;

        // Post-copy verification before sealing staged.manifest (detects copy tear/concurrent tamper).
        let (copied_len, copied_digest) = compute_file_digest_stream(master, id, &staged_db, &stage_meta)?;
        if copied_len != db_len || !bool::from(copied_digest.ct_eq(&db_digest)) {
            return Err(HardeningError::AuthenticationFailed);
        }
        let verify_root = stage_dir.join(".verify-stage");
        let _ = fs::remove_dir_all(&verify_root);
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&verify_root)
            .map_err(|_| HardeningError::IoFailed)?;
        let verify_lab = verify_root.join("ZapFastArchiveV1");
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&verify_lab)
            .map_err(|_| HardeningError::IoFailed)?;
        let verify_db = verify_lab.join("archive.sqlite");
        let copy_check = stream_copy_atomic_private(&staged_db, &verify_lab, &verify_db).and_then(|_| {
            verify_stage_db_and_chain_readonly(
                &verify_db,
                master,
                id,
                account,
                anchor.committed_seq,
                anchor.committed_nonce_slot,
                &anchor.committed_chain,
            )
        });
        let cleanup_res = fs::remove_dir_all(&verify_root).map_err(|_| HardeningError::IoFailed);
        copy_check?;
        cleanup_res?;

        let manifest = RecoveryManifest::seal_precomputed(
            master,
            id,
            account,
            anchor.generation,
            anchor.nonce_epoch,
            db_len,
            db_digest,
            anchor.committed_seq,
            anchor.committed_nonce_slot,
            anchor.committed_chain,
        )?;
        write_atomic_private(stage_dir, &staged_manifest, &manifest.encode())?;
        Ok((staged_db, staged_manifest))
    }

    fn perform_verified_rollback(
        live_parent: &Path,
        live_db: &Path,
        anchor_parent: &Path,
        live_anchor_path: &Path,
        bak_db: &Path,
        bak_anchor: &Path,
        orig_len: u64,
        orig_digest: &[u8; 32],
        orig_anchor_raw: &[u8],
        master: &[u8; 32],
        id: &[u8; 32],
        backup_dir: &Path,
        journal_path: &Path,
        active_marker_path: &Path,
        force_rollback_io_error: bool,
    ) -> Result<(), HardeningError> {
        if force_rollback_io_error {
            return Err(HardeningError::RollbackFailedPreservedInBackup);
        }
        if stream_copy_atomic_private(bak_db, live_parent, live_db).is_err()
            || write_atomic_private(anchor_parent, live_anchor_path, orig_anchor_raw).is_err()
        {
            return Err(HardeningError::RollbackFailedPreservedInBackup);
        }
        let live_meta = verify_private_dir(live_parent).map_err(|_| HardeningError::RollbackFailedPreservedInBackup)?;
        let (rlen, rdigest) = compute_file_digest_stream(master, id, live_db, &live_meta)
            .map_err(|_| HardeningError::RollbackFailedPreservedInBackup)?;
        let r_anchor = fs::read(live_anchor_path).map_err(|_| HardeningError::RollbackFailedPreservedInBackup)?;
        let bak_anchor_read = fs::read(bak_anchor).map_err(|_| HardeningError::RollbackFailedPreservedInBackup)?;
        if rlen != orig_len || rdigest != *orig_digest || r_anchor != orig_anchor_raw || bak_anchor_read != orig_anchor_raw {
            return Err(HardeningError::RollbackFailedPreservedInBackup);
        }
        remove_file_strict(active_marker_path, anchor_parent)
            .map_err(|_| HardeningError::RollbackFailedPreservedInBackup)?;
        remove_file_strict(journal_path, backup_dir)
            .map_err(|_| HardeningError::RollbackFailedPreservedInBackup)?;
        Ok(())
    }

    pub fn promote_recovery_copy(
        live_db: &Path,
        live_anchor_path: &Path,
        staged_db: &Path,
        staged_manifest_path: &Path,
        backup_dir: &Path,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        available_bytes: u64,
        fault_point: PromotionFaultPoint,
    ) -> Result<ProductionAnchor, HardeningError> {
        let live_parent = live_db.parent().ok_or(HardeningError::InvalidInput)?;
        let stage_parent = staged_db.parent().ok_or(HardeningError::InvalidInput)?;
        let anchor_parent = live_anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
        verify_private_dir(live_parent)?;
        let stage_meta = verify_private_dir(stage_parent)?;
        verify_private_dir(anchor_parent)?;
        for suffix in ["archive.sqlite-journal", "archive.sqlite-wal", "archive.sqlite-shm"] {
            if live_parent.join(suffix).symlink_metadata().is_ok() {
                return Err(HardeningError::StructureInvalid);
            }
        }
        for suffix in ["staged.sqlite-journal", "staged.sqlite-wal", "staged.sqlite-shm"] {
            if stage_parent.join(suffix).symlink_metadata().is_ok() {
                return Err(HardeningError::StructureInvalid);
            }
        }

        let _lease = WriterLease::acquire(anchor_parent)?;
        if anchor_parent.join("promotion.active").symlink_metadata().is_ok() {
            return Err(HardeningError::ConcurrentWriter);
        }
        let manifest_raw = read_verified_small_file(staged_manifest_path, &stage_meta, 512)?;
        let manifest = RecoveryManifest::decode(&manifest_raw)?;
        manifest.verify_stream(master, id, account, staged_db, &stage_meta)?;

        if available_bytes < manifest.db_len.saturating_mul(2).saturating_add(8192) {
            return Err(HardeningError::InsufficientSpace);
        }

        let live_meta = verify_private_dir(live_parent)?;
        let (orig_len, orig_digest) = compute_file_digest_stream(master, id, live_db, &live_meta)?;
        let cur_anchor = load_production_anchor(live_anchor_path, master, id, account)?;
        if (cur_anchor.flags & ANCHOR_FLAG_LEDGER_CHAIN_V2) == 0
            && (cur_anchor.committed_seq > 0 || cur_anchor.committed_nonce_slot > 0)
        {
            return Err(HardeningError::AuthenticationFailed);
        }
        let anchor_dir_meta = verify_private_dir(anchor_parent)?;
        let orig_anchor_raw = read_verified_small_file(live_anchor_path, &anchor_dir_meta, 1024)?;
        let orig_anchor_digest = sha256_bytes(&orig_anchor_raw);

        if manifest.generation < cur_anchor.generation || manifest.nonce_epoch < cur_anchor.nonce_epoch {
            return Err(HardeningError::DowngradeRejected);
        }

        if backup_dir.symlink_metadata().is_err() {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(backup_dir)
                .map_err(|_| HardeningError::IoFailed)?;
        }
        verify_private_dir(backup_dir)?;

        // Verify staged SQLite structure, identity, watermarks, and full logical lockstep chain in an isolated dir without touching live.
        let check_root = backup_dir.join("verify-stage");
        let _ = fs::remove_dir_all(&check_root);
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&check_root)
            .map_err(|_| HardeningError::IoFailed)?;
        let check_lab = check_root.join("ZapFastArchiveV1");
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&check_lab)
            .map_err(|_| HardeningError::IoFailed)?;
        let check_db = check_lab.join("archive.sqlite");
        let prep_res = stream_copy_atomic_private(staged_db, &check_lab, &check_db).and_then(|_| {
            verify_stage_db_and_chain_readonly(
                &check_db,
                master,
                id,
                account,
                manifest.committed_seq,
                manifest.committed_nonce_slot,
                &manifest.committed_chain,
            )
        });
        let prep_cleanup = fs::remove_dir_all(&check_root).map_err(|_| HardeningError::IoFailed);
        prep_res?;
        prep_cleanup?;

        // Save recoverable pre-promotion backup copy + authenticated intent journal + active marker before mutating live.
        let bak_db = backup_dir.join("pre-promote.sqlite");
        let bak_anchor = backup_dir.join("pre-promote.anchor");
        let journal_path = backup_dir.join("promotion.journal");
        let active_marker_path = anchor_parent.join("promotion.active");
        stream_copy_atomic_private(live_db, backup_dir, &bak_db)?;
        write_atomic_private(backup_dir, &bak_anchor, &orig_anchor_raw)?;

        let next_gen = cur_anchor
            .generation
            .max(manifest.generation)
            .checked_add(1)
            .ok_or(HardeningError::DowngradeRejected)?;
        let next_epoch = cur_anchor
            .nonce_epoch
            .max(manifest.nonce_epoch)
            .checked_add(1)
            .ok_or(HardeningError::DowngradeRejected)?;

        let tx_id = random_tx_id();
        let intent = PromotionIntent::seal(
            master,
            id,
            account,
            tx_id,
            &cur_anchor,
            next_gen,
            next_epoch,
            orig_len,
            orig_digest,
            orig_anchor_digest,
        )?;
        write_atomic_private(backup_dir, &journal_path, &intent.encode())?;
        write_atomic_private(anchor_parent, &active_marker_path, &tx_id)?;

        if fault_point == PromotionFaultPoint::AfterBackupBeforeReplace {
            remove_file_strict(&active_marker_path, anchor_parent)?;
            remove_file_strict(&journal_path, backup_dir)?;
            return Err(HardeningError::PromotionRolledBack);
        }

        let promoted_anchor = ProductionAnchor::seal_new(
            master,
            id,
            account,
            next_gen,
            next_epoch,
            0,
            ANCHOR_FLAG_RESTORED_READONLY | ANCHOR_FLAG_LEDGER_CHAIN_V2,
            manifest.committed_seq,
            manifest.committed_nonce_slot,
            manifest.committed_chain,
            PENDING_PHASE_CLEAN,
            [0u8; 12],
            0,
            0,
            [0u8; 32],
        )?;

        if stream_copy_atomic_private(staged_db, live_parent, live_db).is_err() {
            perform_verified_rollback(
                live_parent, live_db, anchor_parent, live_anchor_path,
                &bak_db, &bak_anchor, orig_len, &orig_digest, &orig_anchor_raw,
                master, id, backup_dir, &journal_path, &active_marker_path, false,
            )?;
            return Err(HardeningError::PromotionRolledBack);
        }

        if fault_point == PromotionFaultPoint::AfterDbReplaceBeforeAnchor {
            perform_verified_rollback(
                live_parent, live_db, anchor_parent, live_anchor_path,
                &bak_db, &bak_anchor, orig_len, &orig_digest, &orig_anchor_raw,
                master, id, backup_dir, &journal_path, &active_marker_path, false,
            )?;
            return Err(HardeningError::PromotionRolledBack);
        }

        if fault_point == PromotionFaultPoint::DuringRollbackRestore {
            perform_verified_rollback(
                live_parent, live_db, anchor_parent, live_anchor_path,
                &bak_db, &bak_anchor, orig_len, &orig_digest, &orig_anchor_raw,
                master, id, backup_dir, &journal_path, &active_marker_path, true,
            )?;
        }

        if write_atomic_private(anchor_parent, live_anchor_path, &promoted_anchor.encode()).is_err() {
            perform_verified_rollback(
                live_parent, live_db, anchor_parent, live_anchor_path,
                &bak_db, &bak_anchor, orig_len, &orig_digest, &orig_anchor_raw,
                master, id, backup_dir, &journal_path, &active_marker_path, false,
            )?;
            return Err(HardeningError::PromotionRolledBack);
        }

        remove_file_strict(&active_marker_path, anchor_parent)?;
        remove_file_strict(&journal_path, backup_dir)?;
        Ok(promoted_anchor)
    }

    pub fn recover_interrupted_promotion(
        live_db: &Path,
        live_anchor_path: &Path,
        backup_dir: &Path,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
    ) -> Result<bool, HardeningError> {
        let backup_meta = verify_private_dir(backup_dir)?;
        let journal_path = backup_dir.join("promotion.journal");
        if journal_path.symlink_metadata().is_err() {
            return Ok(false);
        }
        let live_parent = live_db.parent().ok_or(HardeningError::InvalidInput)?;
        let anchor_parent = live_anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
        verify_private_dir(live_parent)?;
        let anchor_dir_meta = verify_private_dir(anchor_parent)?;
        let _lease = WriterLease::acquire(anchor_parent)?;

        let jbytes = read_verified_small_file(&journal_path, &backup_meta, 512)?;
        let intent = PromotionIntent::decode_and_verify(&jbytes, master, id, account)?;

        let active_marker_path = anchor_parent.join("promotion.active");
        if active_marker_path.symlink_metadata().is_ok() {
            let marker = read_verified_small_file(&active_marker_path, &anchor_dir_meta, 64)?;
            if marker.len() != 16 || !bool::from(marker.as_slice().ct_eq(&intent.tx_id)) {
                return Err(HardeningError::AuthenticationFailed);
            }
        }

        let live_anchor = load_production_anchor(live_anchor_path, master, id, account)?;
        if live_anchor.generation > intent.post_generation
            || live_anchor.nonce_epoch > intent.post_nonce_epoch
            || live_anchor.generation < intent.pre_generation
        {
            return Err(HardeningError::DowngradeRejected);
        }

        let bak_db = backup_dir.join("pre-promote.sqlite");
        let bak_anchor = backup_dir.join("pre-promote.anchor");
        let (blen, bdigest) = compute_file_digest_stream(master, id, &bak_db, &backup_meta)?;
        if blen != intent.orig_len || !bool::from(bdigest.ct_eq(&intent.orig_digest)) {
            return Err(HardeningError::AuthenticationFailed);
        }
        let orig_anchor_raw = read_verified_small_file(&bak_anchor, &backup_meta, 1024)?;
        if !bool::from(sha256_bytes(&orig_anchor_raw).ct_eq(&intent.orig_anchor_digest)) {
            return Err(HardeningError::AuthenticationFailed);
        }
        let decoded = ProductionAnchor::decode(&orig_anchor_raw)?;
        decoded.verify(master, id, account)?;
        if decoded.generation != intent.pre_generation
            || decoded.nonce_epoch != intent.pre_nonce_epoch
            || decoded.committed_seq != intent.pre_committed_seq
            || decoded.committed_nonce_slot != intent.pre_committed_slot
            || !bool::from(decoded.committed_chain.ct_eq(&intent.pre_committed_chain))
        {
            return Err(HardeningError::AuthenticationFailed);
        }

        perform_verified_rollback(
            live_parent, live_db, anchor_parent, live_anchor_path,
            &bak_db, &bak_anchor, intent.orig_len, &intent.orig_digest, &orig_anchor_raw,
            master, id, backup_dir, &journal_path, &active_marker_path, false,
        )?;
        Ok(true)
    }
}

#[cfg(all(test, unix))]
mod hardening_fault_tests {
    use super::hardening::*;
    use super::*;
    use std::fs;
    use std::os::unix::fs::DirBuilderExt;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use whatsapp_rust_sqlite_storage::zfl_archive_db::{FixtureArchive, create_identity_lab};

    const MASTER: [u8; 32] = [0x51; 32];
    const ID: [u8; 32] = [0x52; 32];
    const ACCOUNT: &[u8] = b"synthetic-owner-1";
    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct HardenedLab {
        root: PathBuf,
        db_path: PathBuf,
        anchor_path: PathBuf,
        stage_dir: PathBuf,
        backup_dir: PathBuf,
    }

    impl HardenedLab {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "zfl-hardening-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
            let lab_dir = root.join("ZFLArchiveIdentityLabV1");
            fs::DirBuilder::new().mode(0o700).create(&lab_dir).unwrap();
            let anchor_dir = root.join("anchor");
            fs::DirBuilder::new().mode(0o700).create(&anchor_dir).unwrap();
            let stage_dir = root.join("stage");
            fs::DirBuilder::new().mode(0o700).create(&stage_dir).unwrap();
            let backup_dir = root.join("backup");
            fs::DirBuilder::new().mode(0o700).create(&backup_dir).unwrap();
            let db_path = lab_dir.join("archive.sqlite");
            create_identity_lab(&db_path, &ID, &identity_tag(&MASTER, &ID, ACCOUNT).unwrap()).unwrap();
            let seed = logical_chain_seed(&MASTER, &ID, ACCOUNT).unwrap();
            let anchor = ProductionAnchor::seal_new(
                &MASTER, &ID, ACCOUNT, 1, 1, 0, ANCHOR_FLAG_LEDGER_CHAIN_V2, 0, 0, seed, PENDING_PHASE_CLEAN, [0u8; 12], 0, 0, [0u8; 32],
            ).unwrap();
            let anchor_path = anchor_dir.join("anchor.v4.bin");
            save_production_anchor_monotonic(&anchor_path, &anchor, &MASTER, &ID, ACCOUNT).unwrap();
            Self {
                root,
                db_path,
                anchor_path,
                stage_dir,
                backup_dir,
            }
        }
    }

    impl Drop for HardenedLab {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn dummy_seal(n: &[u8; 12]) -> Option<Vec<u8>> {
        let mut out = vec![0u8; 32];
        out[0] = 1;
        out[1..13].copy_from_slice(n);
        Some(out)
    }

    #[test]
    fn h01_anchor_tamper_wrong_key_account_and_downgrade_rejected() {
        let lab = HardenedLab::new();
        let rec = load_production_anchor(&lab.anchor_path, &MASTER, &ID, ACCOUNT).unwrap();
        assert_eq!(rec.generation, 1);
        assert_eq!(
            load_production_anchor(&lab.anchor_path, &[0x99; 32], &ID, ACCOUNT),
            Err(HardeningError::AuthenticationFailed)
        );
        assert_eq!(
            load_production_anchor(&lab.anchor_path, &MASTER, &ID, b"other-account"),
            Err(HardeningError::AuthenticationFailed)
        );
        assert_eq!(
            load_production_anchor(&lab.anchor_path, &MASTER, &[0x99; 32], ACCOUNT),
            Err(HardeningError::AuthenticationFailed)
        );

        let a2 = ProductionAnchor::seal_new(
            &MASTER, &ID, ACCOUNT, 2, 1, 1, ANCHOR_FLAG_LEDGER_CHAIN_V2, 0, 0, rec.committed_chain, PENDING_PHASE_CLEAN, [0u8; 12], 0, 0, [0u8; 32],
        ).unwrap();
        save_production_anchor_monotonic(&lab.anchor_path, &a2, &MASTER, &ID, ACCOUNT).unwrap();
        let a_down = ProductionAnchor::seal_new(
            &MASTER, &ID, ACCOUNT, 1, 1, 1, ANCHOR_FLAG_LEDGER_CHAIN_V2, 0, 0, rec.committed_chain, PENDING_PHASE_CLEAN, [0u8; 12], 0, 0, [0u8; 32],
        ).unwrap();
        assert_eq!(
            save_production_anchor_monotonic(&lab.anchor_path, &a_down, &MASTER, &ID, ACCOUNT),
            Err(HardeningError::DowngradeRejected)
        );
        let loaded = load_production_anchor(&lab.anchor_path, &MASTER, &ID, ACCOUNT).unwrap();
        assert_eq!(loaded.generation, 2);

        // Also cover v3 file-digest compat validation directly.
        let dir_meta = verify_private_dir(lab.db_path.parent().unwrap()).unwrap();
        let (db_len, db_digest) = compute_file_digest_stream(&MASTER, &ID, &lab.db_path, &dir_meta).unwrap();
        let v3_path = lab.root.join("anchor").join("anchor.v3.bin");
        let v3 = AnchorRecord::seal_precomputed(&MASTER, &ID, ACCOUNT, 1, 1, 0, 0, db_len, db_digest).unwrap();
        save_anchor_monotonic(&v3_path, &v3, &MASTER, &ID, ACCOUNT).unwrap();
        let mut bad_digest = db_digest;
        bad_digest[0] ^= 0xff;
        assert_eq!(
            load_anchor(&v3_path, &MASTER, &ID, ACCOUNT, Some((db_len, &bad_digest))),
            Err(HardeningError::AuthenticationFailed)
        );
    }

    #[test]
    fn h02_epoch_nonce_uniqueness_crash_and_restored_readonly_enforced() {
        let lab = HardenedLab::new();
        let mut w = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).unwrap();
        let n1 = w
            .write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[1; 32], 100, dummy_seal)
            .unwrap();
        assert_eq!(&n1[0..4], &1u32.to_be_bytes());
        assert_eq!(&n1[4..12], &1u64.to_be_bytes());

        assert_eq!(
            w.write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[2; 32], 101, |_| None),
            Err(HardeningError::IoFailed)
        );
        let n3 = w
            .write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[3; 32], 102, dummy_seal)
            .unwrap();
        assert_eq!(&n3[4..12], &3u64.to_be_bytes());
        drop(w);

        let w1 = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).unwrap();
        let w2 = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT);
        assert!(matches!(w2, Err(HardeningError::ConcurrentWriter)));
        drop(w1);

        let cur = load_production_anchor(&lab.anchor_path, &MASTER, &ID, ACCOUNT).unwrap();
        let ro_anchor = ProductionAnchor::seal_new(
            &MASTER,
            &ID,
            ACCOUNT,
            cur.generation + 1,
            cur.nonce_epoch + 1,
            0,
            ANCHOR_FLAG_RESTORED_READONLY | ANCHOR_FLAG_LEDGER_CHAIN_V2,
            cur.committed_seq,
            cur.committed_nonce_slot,
            cur.committed_chain,
            PENDING_PHASE_CLEAN,
            [0u8; 12],
            0,
            0,
            [0u8; 32],
        )
        .unwrap();
        save_production_anchor_monotonic(&lab.anchor_path, &ro_anchor, &MASTER, &ID, ACCOUNT).unwrap();

        // Option A: once RESTORED_READONLY is set, EpochWriter::open must fail closed permanently under that identity.
        assert!(matches!(
            EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT),
            Err(HardeningError::ReadOnlyRestored)
        ));

        // Resuming writes requires provisioning a distinct new archive identity/key rather than reusing restored identity.
        let rot_root = lab.root.join("rotated");
        let rot_lab_dir = rot_root.join("ZFLArchiveIdentityLabV1");
        let rot_anchor_dir = rot_root.join("anchor");
        fs::DirBuilder::new().mode(0o700).create(&rot_root).unwrap();
        fs::DirBuilder::new().mode(0o700).create(&rot_lab_dir).unwrap();
        fs::DirBuilder::new().mode(0o700).create(&rot_anchor_dir).unwrap();
        let rot_db = rot_lab_dir.join("archive.sqlite");
        let rot_master = [0x61; 32];
        let rot_id = [0x62; 32];
        create_identity_lab(&rot_db, &rot_id, &identity_tag(&rot_master, &rot_id, ACCOUNT).unwrap()).unwrap();
        let rot_seed = logical_chain_seed(&rot_master, &rot_id, ACCOUNT).unwrap();
        let rot_anchor = ProductionAnchor::seal_new(
            &rot_master, &rot_id, ACCOUNT, 1, 1, 0, ANCHOR_FLAG_LEDGER_CHAIN_V2, 0, 0, rot_seed, PENDING_PHASE_CLEAN, [0u8; 12], 0, 0, [0u8; 32],
        ).unwrap();
        let rot_anchor_path = rot_anchor_dir.join("anchor.v4.bin");
        save_production_anchor_monotonic(&rot_anchor_path, &rot_anchor, &rot_master, &rot_id, ACCOUNT).unwrap();
        let mut rot_w = EpochWriter::open(rot_db, rot_anchor_path, &rot_master, &rot_id, ACCOUNT).unwrap();
        let n_new = rot_w
            .write_with_epoch_nonce(&rot_master, &rot_id, ACCOUNT, &[1; 32], &[4; 32], 103, dummy_seal)
            .unwrap();
        assert_eq!(&n_new[0..4], &1u32.to_be_bytes());
        assert_eq!(&n_new[4..12], &1u64.to_be_bytes());
    }

    #[test]
    fn h03_h05_recovery_stage_verified_promotion_space_tamper_and_rollback() {
        let lab = HardenedLab::new();
        {
            let mut w = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).unwrap();
            let _ = w
                .write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[1; 32], 100, dummy_seal)
                .unwrap();
        }
        let orig_bytes = fs::read(&lab.db_path).unwrap();

        assert_eq!(
            stage_recovery_copy(&lab.db_path, &lab.anchor_path, &lab.stage_dir, &MASTER, &ID, ACCOUNT, 100),
            Err(HardeningError::InsufficientSpace)
        );
        assert_eq!(fs::read(&lab.db_path).unwrap(), orig_bytes);

        let (staged_db, staged_manifest) = stage_recovery_copy(
            &lab.db_path,
            &lab.anchor_path,
            &lab.stage_dir,
            &MASTER,
            &ID,
            ACCOUNT,
            10 * 1024 * 1024,
        )
        .unwrap();

        let mut bad_stage = fs::read(&staged_db).unwrap();
        bad_stage[0] ^= 0x01;
        fs::write(&staged_db, &bad_stage).unwrap();
        assert_eq!(
            promote_recovery_copy(
                &lab.db_path, &lab.anchor_path, &staged_db, &staged_manifest, &lab.backup_dir,
                &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024, PromotionFaultPoint::None,
            ),
            Err(HardeningError::AuthenticationFailed)
        );
        assert_eq!(fs::read(&lab.db_path).unwrap(), orig_bytes);

        fs::write(&staged_db, &orig_bytes).unwrap();
        assert_eq!(
            promote_recovery_copy(
                &lab.db_path, &lab.anchor_path, &staged_db, &staged_manifest, &lab.backup_dir,
                &MASTER, &ID, ACCOUNT, 1024, PromotionFaultPoint::None,
            ),
            Err(HardeningError::InsufficientSpace)
        );
        assert_eq!(fs::read(&lab.db_path).unwrap(), orig_bytes);

        // Actual mid-promotion fault AFTER live_db was replaced -> rolls back cleanly to orig_bytes & before_anchor.
        let before_anchor = fs::read(&lab.anchor_path).unwrap();
        assert_eq!(
            promote_recovery_copy(
                &lab.db_path, &lab.anchor_path, &staged_db, &staged_manifest, &lab.backup_dir,
                &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024, PromotionFaultPoint::AfterDbReplaceBeforeAnchor,
            ),
            Err(HardeningError::PromotionRolledBack)
        );
        assert_eq!(fs::read(&lab.db_path).unwrap(), orig_bytes);
        assert_eq!(fs::read(&lab.anchor_path).unwrap(), before_anchor);
        assert!(!lab.backup_dir.join("promotion.journal").exists());

        // Rollback I/O failure reports truthful RollbackFailedPreservedInBackup and keeps backup artifacts intact.
        assert_eq!(
            promote_recovery_copy(
                &lab.db_path, &lab.anchor_path, &staged_db, &staged_manifest, &lab.backup_dir,
                &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024, PromotionFaultPoint::DuringRollbackRestore,
            ),
            Err(HardeningError::RollbackFailedPreservedInBackup)
        );
        assert!(lab.backup_dir.join("promotion.journal").exists());
        assert!(lab.backup_dir.join("pre-promote.sqlite").exists());
        assert!(lab.backup_dir.join("pre-promote.anchor").exists());
        assert_eq!(
            recover_interrupted_promotion(&lab.db_path, &lab.anchor_path, &lab.backup_dir, &MASTER, &ID, ACCOUNT),
            Ok(true)
        );
        assert_eq!(fs::read(&lab.db_path).unwrap(), orig_bytes);
        assert_eq!(fs::read(&lab.anchor_path).unwrap(), before_anchor);

        // Valid verified promotion bumps epoch + sets RESTORED_READONLY.
        let promoted = promote_recovery_copy(
            &lab.db_path, &lab.anchor_path, &staged_db, &staged_manifest, &lab.backup_dir,
            &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024, PromotionFaultPoint::None,
        )
        .unwrap();
        assert_ne!(promoted.flags & ANCHOR_FLAG_RESTORED_READONLY, 0);
        assert!(promoted.nonce_epoch > 1);
        assert!(promoted.generation > 1);
    }

    #[test]
    fn h02_h05_large_archive_over_1mib_and_subprocess_crash_releases_flock() {
        let Ok(crash_dir) = std::env::var("ZFL_SUBPROCESS_CRASH_DIR") else {
            let lab = HardenedLab::new();
            // 1. Test > 1 MiB archive (streaming digest + staging + promotion).
            {
                let mut w = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).unwrap();
                for idx in 1u64..=45 {
                    let msg_tok = [idx as u8; 32];
                    let _ = w
                        .write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[9; 32], &msg_tok, 1_700_000_000 + idx as i64, |n| {
                            let mut out = vec![0xA5u8; 30000];
                            out[0] = 1;
                            out[1..13].copy_from_slice(n);
                            Some(out)
                        })
                        .unwrap();
                }
            }
            let db_len = fs::metadata(&lab.db_path).unwrap().len();
            assert!(db_len > 1_048_576, "expected > 1 MiB DB, got {db_len}");
            let (staged_db, staged_manifest) = stage_recovery_copy(
                &lab.db_path, &lab.anchor_path, &lab.stage_dir, &MASTER, &ID, ACCOUNT, 64 * 1024 * 1024,
            ).unwrap();
            let promoted = promote_recovery_copy(
                &lab.db_path, &lab.anchor_path, &staged_db, &staged_manifest, &lab.backup_dir,
                &MASTER, &ID, ACCOUNT, 64 * 1024 * 1024, PromotionFaultPoint::None,
            ).unwrap();
            assert_eq!(promoted.committed_seq, 45);
            assert!(fs::metadata(&lab.db_path).unwrap().len() > 1_048_576);

            // 2. Spawn subprocess that holds flock WriterLease and aborts without Drop -> parent must acquire cleanly!
            let crash_root = lab.root.join("subcrash");
            fs::DirBuilder::new().mode(0o700).create(&crash_root).unwrap();
            let exe = std::env::current_exe().unwrap();
            let status = std::process::Command::new(exe)
                .arg("--exact")
                .arg("hardening_fault_tests::h02_h05_large_archive_over_1mib_and_subprocess_crash_releases_flock")
                .env("ZFL_SUBPROCESS_CRASH_DIR", &crash_root)
                .status()
                .unwrap();
            assert!(!status.success());
            assert!(crash_root.join("archive.v3.lock").exists());
            // Kernel automatically released flock on abrupt child death -> parent acquires without stranding!
            let _lease = WriterLease::acquire(&crash_root).unwrap();
            return;
        };

        let lease = WriterLease::acquire(Path::new(&crash_dir)).unwrap();
        let _ = lease;
        std::process::abort();
    }

    #[test]
    fn h03_production_v4_anchor_stage_promote_and_rollback() {
        let lab = HardenedLab::new();
        let prod_parent = lab.root.join("prod");
        let prod_dir = prod_parent.join("ZapFastArchiveV1");
        fs::DirBuilder::new().mode(0o700).create(&prod_parent).unwrap();
        fs::DirBuilder::new().mode(0o700).create(&prod_dir).unwrap();
        let prod_db = prod_dir.join("archive.sqlite");
        let mut db_bytes = Vec::new();
        let seed = logical_chain_seed(&MASTER, &ID, ACCOUNT).unwrap();
        let nonce = [0x33u8; 12];
        let route = [0x44u8; 32];
        let msg = [0x55u8; 32];
        let mut sealed = vec![1u8];
        sealed.extend_from_slice(&nonce);
        sealed.extend_from_slice(b"v4-payload-with-auth-tag");
        let sh = sha256_bytes(&sealed);
        let chain = logical_commit_step(&MASTER, &ID, &seed, &nonce, &route, &msg, 1_700_000_001, &sh, 1, 1).unwrap();
        {
            let tag = identity_tag(&MASTER, &ID, ACCOUNT).unwrap();
            let mut db = FixtureArchive::create_personal(&prod_db, &ID, &tag).unwrap();
            db.write_once(&nonce, &route, &msg, 1_700_000_001, |_| Some(sealed.clone())).unwrap();
            db_bytes.extend_from_slice(&fs::read(&prod_db).unwrap());
        }
        let anchor_dir = resolve_anchor_dir(&prod_db).unwrap();
        fs::DirBuilder::new().mode(0o700).create(&anchor_dir).unwrap();
        let anchor_file = anchor_file_for_id(&anchor_dir, &ID);
        let prod_anchor = ProductionAnchor::seal_new(
            &MASTER, &ID, ACCOUNT, 1, 1, 1, ANCHOR_FLAG_LEDGER_CHAIN_V2, 1, 1, chain, PENDING_PHASE_CLEAN, [0u8; 12], 0, 0, [0u8; 32],
        ).unwrap();
        save_production_anchor_monotonic(&anchor_file, &prod_anchor, &MASTER, &ID, ACCOUNT).unwrap();
        let before_anchor = fs::read(&anchor_file).unwrap();

        let (staged_db, staged_manifest) = stage_recovery_copy(
            &prod_db, &anchor_file, &lab.stage_dir, &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024,
        ).unwrap();
        assert_eq!(
            promote_recovery_copy(
                &prod_db, &anchor_file, &staged_db, &staged_manifest, &lab.backup_dir,
                &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024, PromotionFaultPoint::AfterDbReplaceBeforeAnchor,
            ),
            Err(HardeningError::PromotionRolledBack)
        );
        assert_eq!(fs::read(&prod_db).unwrap(), db_bytes);
        assert_eq!(fs::read(&anchor_file).unwrap(), before_anchor);
        let promoted = promote_recovery_copy(
            &prod_db, &anchor_file, &staged_db, &staged_manifest, &lab.backup_dir,
            &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024, PromotionFaultPoint::None,
        ).unwrap();
        assert_ne!(promoted.flags & ANCHOR_FLAG_RESTORED_READONLY, 0);
        assert_ne!(promoted.flags & ANCHOR_FLAG_LEDGER_CHAIN_V2, 0);
        assert!(promoted.nonce_epoch > 1);
    }

    #[test]
    fn a02_001_tampered_nonce_ledger_and_slot_mismatch_rejected() {
        let lab = HardenedLab::new();
        {
            let mut w = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).unwrap();
            let _ = w.write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[1; 32], 100, dummy_seal).unwrap();
            assert_eq!(
                w.write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[2; 32], 101, |_| None),
                Err(HardeningError::IoFailed)
            );
            let _ = w.write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[3; 32], 102, dummy_seal).unwrap();
        }

        // Tamper the burned nonce in slot 2 at byte level inside SQLite -> EpochWriter & staging must reject.
        {
            let mut db = FixtureArchive::reopen(&lab.db_path).unwrap();
            // Verify logical_commit_step depends on slot.
            let s1 = logical_commit_step(&MASTER, &ID, &[0; 32], &[1; 12], &[2; 32], &[3; 32], 5, &[4; 32], 1, 1).unwrap();
            let s2 = logical_commit_step(&MASTER, &ID, &[0; 32], &[1; 12], &[2; 32], &[3; 32], 5, &[4; 32], 1, 2).unwrap();
            assert_ne!(s1, s2);
            let rows = db.stream_nonces_after(1, 16).unwrap();
            let target_nonce = rows.into_iter().find(|r| r.slot == 2).unwrap().nonce;
            assert_eq!(target_nonce.len(), 12);
            drop(db);
            let mut raw_db = fs::read(&lab.db_path).unwrap();
            let pos = raw_db.windows(12).position(|w| w == target_nonce.as_slice()).unwrap();
            raw_db[pos] ^= 0xff;
            fs::write(&lab.db_path, &raw_db).unwrap();
        }
        assert_eq!(
            EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).err(),
            Some(HardeningError::AuthenticationFailed)
        );
        assert_eq!(
            stage_recovery_copy(&lab.db_path, &lab.anchor_path, &lab.stage_dir, &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024),
            Err(HardeningError::AuthenticationFailed)
        );
    }

    #[test]
    fn a02_003_forged_journal_active_marker_and_stale_replay_rejected() {
        let lab = HardenedLab::new();
        {
            let mut w = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).unwrap();
            let _ = w.write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[1; 32], 100, dummy_seal).unwrap();
        }
        let anchor_parent = lab.anchor_path.parent().unwrap();
        let active_marker = anchor_parent.join("promotion.active");

        // 1. Legacy unauthenticated 48-byte ZFLPRM1 journal rejected.
        write_atomic_private(&lab.backup_dir, &lab.backup_dir.join("promotion.journal"), b"ZFLPRM1\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0").unwrap();
        assert_eq!(
            recover_interrupted_promotion(&lab.db_path, &lab.anchor_path, &lab.backup_dir, &MASTER, &ID, ACCOUNT),
            Err(HardeningError::AuthenticationFailed)
        );
        let _ = fs::remove_file(lab.backup_dir.join("promotion.journal"));

        // 2. promotion.active blocks concurrent RW open and staging.
        write_atomic_private(anchor_parent, &active_marker, &[0xAAu8; 16]).unwrap();
        assert!(matches!(
            EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT),
            Err(HardeningError::ConcurrentWriter)
        ));
        assert_eq!(
            stage_recovery_copy(&lab.db_path, &lab.anchor_path, &lab.stage_dir, &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024),
            Err(HardeningError::ConcurrentWriter)
        );
        let _ = fs::remove_file(&active_marker);

        // 3. Stale PromotionIntent replay rejected once live anchor moves strictly past post_generation.
        let dir_meta = verify_private_dir(lab.db_path.parent().unwrap()).unwrap();
        let (orig_len, orig_digest) = compute_file_digest_stream(&MASTER, &ID, &lab.db_path, &dir_meta).unwrap();
        let orig_anchor_raw = fs::read(&lab.anchor_path).unwrap();
        let cur = load_production_anchor(&lab.anchor_path, &MASTER, &ID, ACCOUNT).unwrap();
        stream_copy_atomic_private(&lab.db_path, &lab.backup_dir, &lab.backup_dir.join("pre-promote.sqlite")).unwrap();
        write_atomic_private(&lab.backup_dir, &lab.backup_dir.join("pre-promote.anchor"), &orig_anchor_raw).unwrap();
        let stale_intent = PromotionIntent::seal(
            &MASTER, &ID, ACCOUNT, [0x77; 16], &cur, cur.generation + 1, cur.nonce_epoch + 1,
            orig_len, orig_digest, sha256_bytes(&orig_anchor_raw),
        ).unwrap();
        write_atomic_private(&lab.backup_dir, &lab.backup_dir.join("promotion.journal"), &stale_intent.encode()).unwrap();

        let advanced = ProductionAnchor::seal_new(
            &MASTER, &ID, ACCOUNT, cur.generation + 5, cur.nonce_epoch + 5, cur.reserved_counter,
            cur.flags, cur.committed_seq, cur.committed_nonce_slot, cur.committed_chain,
            PENDING_PHASE_CLEAN, [0u8; 12], 0, 0, [0u8; 32],
        ).unwrap();
        save_production_anchor_monotonic(&lab.anchor_path, &advanced, &MASTER, &ID, ACCOUNT).unwrap();
        assert_eq!(
            recover_interrupted_promotion(&lab.db_path, &lab.anchor_path, &lab.backup_dir, &MASTER, &ID, ACCOUNT),
            Err(HardeningError::DowngradeRejected)
        );
    }

    #[test]
    fn a02_005_stage_recovery_acquires_lease_and_rejects_unauthenticated_non_v2() {
        let lab = HardenedLab::new();
        {
            let mut w = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).unwrap();
            let _ = w.write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[1; 32], 100, dummy_seal).unwrap();
        }
        // Holding WriterLease on anchor_parent blocks stage_recovery_copy.
        let lease = WriterLease::acquire(lab.anchor_path.parent().unwrap()).unwrap();
        assert_eq!(
            stage_recovery_copy(&lab.db_path, &lab.anchor_path, &lab.stage_dir, &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024),
            Err(HardeningError::ConcurrentWriter)
        );
        drop(lease);

        // Downgrading flags to omit ANCHOR_FLAG_LEDGER_CHAIN_V2 on a non-empty archive is rejected for staging/RW.
        let cur = load_production_anchor(&lab.anchor_path, &MASTER, &ID, ACCOUNT).unwrap();
        let non_v2 = ProductionAnchor::seal_new(
            &MASTER, &ID, ACCOUNT, cur.generation + 1, cur.nonce_epoch + 1, cur.reserved_counter,
            0, cur.committed_seq, cur.committed_nonce_slot, cur.committed_chain,
            PENDING_PHASE_CLEAN, [0u8; 12], 0, 0, [0u8; 32],
        ).unwrap();
        save_production_anchor_monotonic(&lab.anchor_path, &non_v2, &MASTER, &ID, ACCOUNT).unwrap();
        assert_eq!(
            stage_recovery_copy(&lab.db_path, &lab.anchor_path, &lab.stage_dir, &MASTER, &ID, ACCOUNT, 10 * 1024 * 1024),
            Err(HardeningError::AuthenticationFailed)
        );
        assert_eq!(
            EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).err(),
            Some(HardeningError::AuthenticationFailed)
        );
    }
}
