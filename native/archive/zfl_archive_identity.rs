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
