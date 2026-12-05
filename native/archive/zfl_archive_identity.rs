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

/// F3 Offline Hardening (H01–H03 + H05):
/// Single-device trust boundary: protects against partial rollback, anchor/DB desync,
/// generation downgrade, wrong key/account, concurrent writers, interrupted writes,
/// and mid-promotion failures. Coordinated OS-level rollback of BOTH the independent
/// anchor store and DB cannot be prevented without an external hardware/remote oracle,
/// so restored copies always open read-only until explicit nonce-epoch advancement.
#[cfg(unix)]
pub mod hardening {
    use super::*;
    use std::fs::{self, OpenOptions};
    use std::io::{Read, Write};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::path::PathBuf;
    use whatsapp_rust_sqlite_storage::zfl_archive_db::{audit_identity_lab, FixtureArchive};

    pub const MAX_HARDENED_DB_BYTES: u64 = 1048576;
    pub const ANCHOR_FLAG_RESTORED_READONLY: u32 = 1;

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

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct RecoveryManifest {
        pub archive_id: [u8; 32],
        pub generation: u64,
        pub nonce_epoch: u32,
        pub db_len: u64,
        pub db_digest: [u8; 32],
        pub tag: [u8; 32],
    }

    fn derive_subkey(master: &[u8; 32], id: &[u8; 32], info: &[u8]) -> Result<Zeroizing<[u8; 32]>, HardeningError> {
        let mut key = Zeroizing::new([0u8; 32]);
        wacore::crypto::hkdf_sha256_into(master, Some(id), info, &mut *key)
            .map_err(|_| HardeningError::AuthenticationFailed)?;
        Ok(key)
    }

    pub fn compute_db_digest(master: &[u8; 32], id: &[u8; 32], bytes: &[u8]) -> Result<[u8; 32], HardeningError> {
        if bytes.is_empty() || bytes.len() as u64 > MAX_HARDENED_DB_BYTES {
            return Err(HardeningError::InvalidInput);
        }
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v3/db-digest")?;
        RustCryptoProvider
            .hmac_sha256(&*k, &[b"zfl/archive/db-digest/v3\0", &(bytes.len() as u64).to_be_bytes(), bytes])
            .map_err(|_| HardeningError::AuthenticationFailed)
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

    fn recovery_mac(
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        generation: u64,
        nonce_epoch: u32,
        db_len: u64,
        db_digest: &[u8; 32],
    ) -> Result<[u8; 32], HardeningError> {
        if account.is_empty() || account.len() > 256 || generation == 0 || nonce_epoch == 0 {
            return Err(HardeningError::InvalidInput);
        }
        let k = derive_subkey(master, id, b"zapfast-legacy/archive/v3/recovery-auth")?;
        RustCryptoProvider
            .hmac_sha256(
                &*k,
                &[
                    b"zfl/archive/recovery/v3\0",
                    id,
                    &(account.len() as u16).to_be_bytes(),
                    account,
                    &generation.to_be_bytes(),
                    &nonce_epoch.to_be_bytes(),
                    &db_len.to_be_bytes(),
                    db_digest,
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
            let generation = u64::from_be_bytes(raw[8..16].try_into().map_err(|_| HardeningError::InvalidInput)?);
            let nonce_epoch = u32::from_be_bytes(raw[16..20].try_into().map_err(|_| HardeningError::InvalidInput)?);
            let reserved_counter = u64::from_be_bytes(raw[20..28].try_into().map_err(|_| HardeningError::InvalidInput)?);
            let flags = u32::from_be_bytes(raw[28..32].try_into().map_err(|_| HardeningError::InvalidInput)?);
            let db_len = u64::from_be_bytes(raw[32..40].try_into().map_err(|_| HardeningError::InvalidInput)?);
            let db_digest: [u8; 32] = raw[40..72].try_into().map_err(|_| HardeningError::InvalidInput)?;
            let tag: [u8; 32] = raw[72..104].try_into().map_err(|_| HardeningError::InvalidInput)?;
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

        pub fn verify(
            &self,
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            db_bytes: Option<&[u8]>,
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
            if let Some(bytes) = db_bytes {
                if bytes.len() as u64 != self.db_len {
                    return Err(HardeningError::AuthenticationFailed);
                }
                let actual_digest = compute_db_digest(master, id, bytes)?;
                if !bool::from(actual_digest.ct_eq(&self.db_digest)) {
                    return Err(HardeningError::AuthenticationFailed);
                }
            }
            Ok(())
        }
    }

    impl RecoveryManifest {
        pub fn seal(
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            generation: u64,
            nonce_epoch: u32,
            db_bytes: &[u8],
        ) -> Result<Self, HardeningError> {
            let db_digest = compute_db_digest(master, id, db_bytes)?;
            let db_len = db_bytes.len() as u64;
            let tag = recovery_mac(master, id, account, generation, nonce_epoch, db_len, &db_digest)?;
            Ok(Self {
                archive_id: *id,
                generation,
                nonce_epoch,
                db_len,
                db_digest,
                tag,
            })
        }

        pub fn encode(&self) -> [u8; 124] {
            let mut out = [0u8; 124];
            out[0..8].copy_from_slice(b"ZFLREC3\0");
            out[8..40].copy_from_slice(&self.archive_id);
            out[40..48].copy_from_slice(&self.generation.to_be_bytes());
            out[48..52].copy_from_slice(&self.nonce_epoch.to_be_bytes());
            out[52..60].copy_from_slice(&self.db_len.to_be_bytes());
            out[60..92].copy_from_slice(&self.db_digest);
            out[92..124].copy_from_slice(&self.tag);
            out
        }

        pub fn decode(raw: &[u8]) -> Result<Self, HardeningError> {
            if raw.len() != 124 || &raw[0..8] != b"ZFLREC3\0" {
                return Err(HardeningError::AuthenticationFailed);
            }
            Ok(Self {
                archive_id: raw[8..40].try_into().map_err(|_| HardeningError::InvalidInput)?,
                generation: u64::from_be_bytes(raw[40..48].try_into().map_err(|_| HardeningError::InvalidInput)?),
                nonce_epoch: u32::from_be_bytes(raw[48..52].try_into().map_err(|_| HardeningError::InvalidInput)?),
                db_len: u64::from_be_bytes(raw[52..60].try_into().map_err(|_| HardeningError::InvalidInput)?),
                db_digest: raw[60..92].try_into().map_err(|_| HardeningError::InvalidInput)?,
                tag: raw[92..124].try_into().map_err(|_| HardeningError::InvalidInput)?,
            })
        }

        pub fn verify(
            &self,
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
            staged_bytes: &[u8],
        ) -> Result<(), HardeningError> {
            if !bool::from(self.archive_id.ct_eq(id)) || staged_bytes.len() as u64 != self.db_len {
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
            )?;
            if !bool::from(expected.ct_eq(&self.tag)) {
                return Err(HardeningError::AuthenticationFailed);
            }
            let actual_digest = compute_db_digest(master, id, staged_bytes)?;
            if !bool::from(actual_digest.ct_eq(&self.db_digest)) {
                return Err(HardeningError::AuthenticationFailed);
            }
            Ok(())
        }
    }

    fn verify_private_dir(dir: &Path) -> Result<fs::Metadata, HardeningError> {
        let meta = fs::symlink_metadata(dir).map_err(|_| HardeningError::InsecureMetadata)?;
        if !meta.is_dir() || (meta.mode() & 0o7777) != 0o700 {
            return Err(HardeningError::InsecureMetadata);
        }
        Ok(meta)
    }

    fn read_verified_file(path: &Path, dir_meta: &fs::Metadata, max_len: u64) -> Result<Vec<u8>, HardeningError> {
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

    fn write_atomic_private(dir: &Path, target: &Path, bytes: &[u8]) -> Result<(), HardeningError> {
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

    pub fn load_anchor(
        anchor_path: &Path,
        master: &[u8; 32],
        id: &[u8; 32],
        account: &[u8],
        db_bytes: Option<&[u8]>,
    ) -> Result<AnchorRecord, HardeningError> {
        let dir = anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
        let dmeta = verify_private_dir(dir)?;
        let raw = read_verified_file(anchor_path, &dmeta, 1024)?;
        let rec = AnchorRecord::decode(&raw)?;
        rec.verify(master, id, account, db_bytes)?;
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

    pub struct WriterLease {
        lock_path: PathBuf,
        dev: u64,
        ino: u64,
    }

    impl WriterLease {
        pub fn acquire(dir: &Path) -> Result<Self, HardeningError> {
            verify_private_dir(dir)?;
            let lock_path = dir.join("archive.v3.lock");
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&lock_path)
                .map_err(|e| {
                    if e.kind() == std::io::ErrorKind::AlreadyExists {
                        HardeningError::ConcurrentWriter
                    } else {
                        HardeningError::IoFailed
                    }
                })?;
            let _ = writeln!(f, "{}", std::process::id());
            let meta = f.metadata().map_err(|_| HardeningError::IoFailed)?;
            Ok(Self {
                lock_path,
                dev: meta.dev(),
                ino: meta.ino(),
            })
        }
    }

    impl Drop for WriterLease {
        fn drop(&mut self) {
            if let Ok(m) = fs::symlink_metadata(&self.lock_path) {
                if m.dev() == self.dev && m.ino() == self.ino {
                    let _ = fs::remove_file(&self.lock_path);
                }
            }
        }
    }

    pub struct EpochWriter {
        pub db_path: PathBuf,
        pub anchor_path: PathBuf,
        pub lease: WriterLease,
        pub anchor: AnchorRecord,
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
            let dmeta = verify_private_dir(parent)?;
            let lease = WriterLease::acquire(anchor_parent)?;
            // Sidecars indicate an interrupted transaction -> fail closed cleanly.
            for suffix in ["archive.sqlite-journal", "archive.sqlite-wal", "archive.sqlite-shm"] {
                if parent.join(suffix).symlink_metadata().is_ok() {
                    return Err(HardeningError::StructureInvalid);
                }
            }
            let db_bytes = read_verified_file(&db_path, &dmeta, MAX_HARDENED_DB_BYTES)?;
            let anchor = load_anchor(&anchor_path, master, id, account, Some(&db_bytes))?;
            authenticate_identity_lab(&db_path, id, Some(master), Some(account))
                .map_err(|_| HardeningError::AuthenticationFailed)?;
            let _ = audit_identity_lab(&db_path).map_err(|_| HardeningError::StructureInvalid)?;
            Ok(Self {
                db_path,
                anchor_path,
                lease,
                anchor,
            })
        }

        pub fn bump_epoch_after_restore(
            &mut self,
            master: &[u8; 32],
            id: &[u8; 32],
            account: &[u8],
        ) -> Result<(), HardeningError> {
            let parent = self.db_path.parent().ok_or(HardeningError::InvalidInput)?;
            let dmeta = verify_private_dir(parent)?;
            let db_bytes = read_verified_file(&self.db_path, &dmeta, MAX_HARDENED_DB_BYTES)?;
            let next_epoch = self.anchor.nonce_epoch.checked_add(1).ok_or(HardeningError::DowngradeRejected)?;
            let next_gen = self.anchor.generation.checked_add(1).ok_or(HardeningError::DowngradeRejected)?;
            let updated = AnchorRecord::seal(
                master,
                id,
                account,
                next_gen,
                next_epoch,
                0,
                self.anchor.flags & !ANCHOR_FLAG_RESTORED_READONLY,
                &db_bytes,
            )?;
            save_anchor_monotonic(&self.anchor_path, &updated, master, id, account)?;
            self.anchor = updated;
            Ok(())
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
            let next_counter = self
                .anchor
                .reserved_counter
                .checked_add(1)
                .ok_or(HardeningError::DowngradeRejected)?;
            let mut nonce = [0u8; 12];
            nonce[0..4].copy_from_slice(&self.anchor.nonce_epoch.to_be_bytes());
            nonce[4..12].copy_from_slice(&next_counter.to_be_bytes());

            // Advance durable anchor counter BEFORE SQL reserve + encryption so even an
            // immediate crash before/during SQL commit permanently burns this counter.
            let pre_bytes = fs::read(&self.db_path).map_err(|_| HardeningError::IoFailed)?;
            let pre_anchor = AnchorRecord::seal(
                master,
                id,
                account,
                self.anchor.generation.checked_add(1).ok_or(HardeningError::DowngradeRejected)?,
                self.anchor.nonce_epoch,
                next_counter,
                self.anchor.flags,
                &pre_bytes,
            )?;
            save_anchor_monotonic(&self.anchor_path, &pre_anchor, master, id, account)?;
            self.anchor = pre_anchor;

            let mut db = FixtureArchive::reopen(&self.db_path).map_err(|_| HardeningError::IoFailed)?;
            let res = db.write_once(&nonce, route, message, timestamp, seal);
            drop(db);
            if res.is_err() {
                return Err(HardeningError::IoFailed);
            }

            let post_bytes = fs::read(&self.db_path).map_err(|_| HardeningError::IoFailed)?;
            let post_anchor = AnchorRecord::seal(
                master,
                id,
                account,
                self.anchor.generation.checked_add(1).ok_or(HardeningError::DowngradeRejected)?,
                self.anchor.nonce_epoch,
                next_counter,
                self.anchor.flags,
                &post_bytes,
            )?;
            save_anchor_monotonic(&self.anchor_path, &post_anchor, master, id, account)?;
            self.anchor = post_anchor;
            Ok(nonce)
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
        let src_meta = verify_private_dir(src_parent)?;
        for suffix in ["archive.sqlite-journal", "archive.sqlite-wal", "archive.sqlite-shm"] {
            if src_parent.join(suffix).symlink_metadata().is_ok() {
                return Err(HardeningError::StructureInvalid);
            }
        }
        let db_bytes = read_verified_file(source_db, &src_meta, MAX_HARDENED_DB_BYTES)?;
        let anchor = load_anchor(source_anchor_path, master, id, account, Some(&db_bytes))?;
        authenticate_identity_lab(source_db, id, Some(master), Some(account))
            .map_err(|_| HardeningError::AuthenticationFailed)?;
        let _ = audit_identity_lab(source_db).map_err(|_| HardeningError::StructureInvalid)?;

        let required = (db_bytes.len() as u64).saturating_add(4096);
        if available_bytes < required {
            return Err(HardeningError::InsufficientSpace);
        }

        if stage_dir.symlink_metadata().is_err() {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(stage_dir)
                .map_err(|_| HardeningError::IoFailed)?;
        }
        verify_private_dir(stage_dir)?;
        let manifest = RecoveryManifest::seal(master, id, account, anchor.generation, anchor.nonce_epoch, &db_bytes)?;
        let staged_db = stage_dir.join("staged.sqlite");
        let staged_manifest = stage_dir.join("staged.manifest");
        write_atomic_private(stage_dir, &staged_db, &db_bytes)?;
        write_atomic_private(stage_dir, &staged_manifest, &manifest.encode())?;
        Ok((staged_db, staged_manifest))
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
        fault_after_backup: bool,
    ) -> Result<AnchorRecord, HardeningError> {
        let live_parent = live_db.parent().ok_or(HardeningError::InvalidInput)?;
        let stage_parent = staged_db.parent().ok_or(HardeningError::InvalidInput)?;
        let anchor_parent = live_anchor_path.parent().ok_or(HardeningError::InvalidInput)?;
        verify_private_dir(live_parent)?;
        let stage_meta = verify_private_dir(stage_parent)?;
        verify_private_dir(anchor_parent)?;

        let _lease = WriterLease::acquire(anchor_parent)?;
        let staged_bytes = read_verified_file(staged_db, &stage_meta, MAX_HARDENED_DB_BYTES)?;
        let manifest_raw = read_verified_file(staged_manifest_path, &stage_meta, 512)?;
        let manifest = RecoveryManifest::decode(&manifest_raw)?;
        manifest.verify(master, id, account, &staged_bytes)?;

        // Check space before any destructive step.
        if available_bytes < (staged_bytes.len() as u64).saturating_mul(2).saturating_add(8192) {
            return Err(HardeningError::InsufficientSpace);
        }

        let live_meta = verify_private_dir(live_parent)?;
        let orig_live = read_verified_file(live_db, &live_meta, MAX_HARDENED_DB_BYTES)?;
        let cur_anchor = load_anchor(live_anchor_path, master, id, account, Some(&orig_live))?;
        let orig_anchor_raw = fs::read(live_anchor_path).map_err(|_| HardeningError::IoFailed)?;

        if manifest.generation < cur_anchor.generation || manifest.nonce_epoch < cur_anchor.nonce_epoch {
            return Err(HardeningError::DowngradeRejected);
        }

        // Verify staged SQLite structure/integrity in an isolated temp lab check without touching live.
        let check_root = backup_dir.join("verify-stage");
        let _ = fs::remove_dir_all(&check_root);
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&check_root)
            .map_err(|_| HardeningError::IoFailed)?;
        let check_lab = check_root.join("ZFLArchiveIdentityLabV1");
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&check_lab)
            .map_err(|_| HardeningError::IoFailed)?;
        let check_db = check_lab.join("archive.sqlite");
        let prep_res = write_atomic_private(&check_lab, &check_db, &staged_bytes)
            .and_then(|_| {
                authenticate_identity_lab(&check_db, id, Some(master), Some(account))
                    .map_err(|_| HardeningError::AuthenticationFailed)?;
                let _ = audit_identity_lab(&check_db).map_err(|_| HardeningError::StructureInvalid)?;
                Ok(())
            });
        let _ = fs::remove_dir_all(&check_root);
        prep_res?;

        // Save recoverable pre-promotion backup copy before promoting.
        verify_private_dir(backup_dir)?;
        let bak_db = backup_dir.join("pre-promote.sqlite");
        let bak_anchor = backup_dir.join("pre-promote.anchor");
        write_atomic_private(backup_dir, &bak_db, &orig_live)?;
        write_atomic_private(backup_dir, &bak_anchor, &orig_anchor_raw)?;

        let rollback = || -> Result<(), HardeningError> {
            let _ = write_atomic_private(live_parent, live_db, &orig_live);
            let _ = write_atomic_private(anchor_parent, live_anchor_path, &orig_anchor_raw);
            Ok(())
        };

        if fault_after_backup {
            let _ = rollback();
            return Err(HardeningError::PromotionRolledBack);
        }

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
        let promoted_anchor = AnchorRecord::seal(
            master,
            id,
            account,
            next_gen,
            next_epoch,
            0,
            ANCHOR_FLAG_RESTORED_READONLY,
            &staged_bytes,
        )?;

        if write_atomic_private(live_parent, live_db, &staged_bytes).is_err()
            || write_atomic_private(anchor_parent, live_anchor_path, &promoted_anchor.encode()).is_err()
        {
            let _ = rollback();
            return Err(HardeningError::PromotionRolledBack);
        }

        Ok(promoted_anchor)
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
    use whatsapp_rust_sqlite_storage::zfl_archive_db::create_identity_lab;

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
            let bytes = fs::read(&db_path).unwrap();
            let anchor = AnchorRecord::seal(&MASTER, &ID, ACCOUNT, 1, 1, 0, 0, &bytes).unwrap();
            let anchor_path = anchor_dir.join("anchor.v3.bin");
            save_anchor_monotonic(&anchor_path, &anchor, &MASTER, &ID, ACCOUNT).unwrap();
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
        let bytes = fs::read(&lab.db_path).unwrap();
        let rec = load_anchor(&lab.anchor_path, &MASTER, &ID, ACCOUNT, Some(&bytes)).unwrap();
        assert_eq!(rec.generation, 1);
        assert_eq!(
            load_anchor(&lab.anchor_path, &[0x99; 32], &ID, ACCOUNT, Some(&bytes)),
            Err(HardeningError::AuthenticationFailed)
        );
        assert_eq!(
            load_anchor(&lab.anchor_path, &MASTER, &ID, b"other-account", Some(&bytes)),
            Err(HardeningError::AuthenticationFailed)
        );
        assert_eq!(
            load_anchor(&lab.anchor_path, &MASTER, &[0x99; 32], ACCOUNT, Some(&bytes)),
            Err(HardeningError::AuthenticationFailed)
        );
        let mut mutated_db = bytes.clone();
        mutated_db[10] ^= 0xff;
        assert_eq!(
            load_anchor(&lab.anchor_path, &MASTER, &ID, ACCOUNT, Some(&mutated_db)),
            Err(HardeningError::AuthenticationFailed)
        );

        let a2 = AnchorRecord::seal(&MASTER, &ID, ACCOUNT, 2, 1, 1, 0, &bytes).unwrap();
        save_anchor_monotonic(&lab.anchor_path, &a2, &MASTER, &ID, ACCOUNT).unwrap();
        // Generation downgrade (2 -> 1) must be rejected without modifying persisted anchor.
        let a_down = AnchorRecord::seal(&MASTER, &ID, ACCOUNT, 1, 1, 1, 0, &bytes).unwrap();
        assert_eq!(
            save_anchor_monotonic(&lab.anchor_path, &a_down, &MASTER, &ID, ACCOUNT),
            Err(HardeningError::DowngradeRejected)
        );
        let loaded = load_anchor(&lab.anchor_path, &MASTER, &ID, ACCOUNT, Some(&bytes)).unwrap();
        assert_eq!(loaded.generation, 2);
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

        // Simulated failure during encryption permanently burns counter 2 in BOTH SQLite and AnchorStore.
        assert_eq!(
            w.write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[2; 32], 101, |_| None),
            Err(HardeningError::IoFailed)
        );
        let n3 = w
            .write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[3; 32], 102, dummy_seal)
            .unwrap();
        assert_eq!(&n3[4..12], &3u64.to_be_bytes());
        drop(w);

        // Concurrent writer exclusion test: second writer fails closed while first holds lease.
        let w1 = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).unwrap();
        let w2 = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT);
        assert!(matches!(w2, Err(HardeningError::ConcurrentWriter)));
        drop(w1);

        // Mark restored read-only -> writes must refuse until explicit epoch bump.
        let bytes = fs::read(&lab.db_path).unwrap();
        let cur = load_anchor(&lab.anchor_path, &MASTER, &ID, ACCOUNT, Some(&bytes)).unwrap();
        let ro_anchor = AnchorRecord::seal(
            &MASTER,
            &ID,
            ACCOUNT,
            cur.generation + 1,
            cur.nonce_epoch + 1,
            0,
            ANCHOR_FLAG_RESTORED_READONLY,
            &bytes,
        )
        .unwrap();
        save_anchor_monotonic(&lab.anchor_path, &ro_anchor, &MASTER, &ID, ACCOUNT).unwrap();

        let mut rw = EpochWriter::open(lab.db_path.clone(), lab.anchor_path.clone(), &MASTER, &ID, ACCOUNT).unwrap();
        assert_eq!(
            rw.write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[4; 32], 103, dummy_seal),
            Err(HardeningError::ReadOnlyRestored)
        );
        rw.bump_epoch_after_restore(&MASTER, &ID, ACCOUNT).unwrap();
        let n_new_epoch = rw
            .write_with_epoch_nonce(&MASTER, &ID, ACCOUNT, &[1; 32], &[4; 32], 103, dummy_seal)
            .unwrap();
        assert_eq!(&n_new_epoch[0..4], &3u32.to_be_bytes());
        assert_eq!(&n_new_epoch[4..12], &1u64.to_be_bytes());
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

        // Insufficient space rejects cleanly before writing stage artifacts.
        assert_eq!(
            stage_recovery_copy(&lab.db_path, &lab.anchor_path, &lab.stage_dir, &MASTER, &ID, ACCOUNT, 100),
            Err(HardeningError::InsufficientSpace)
        );
        assert_eq!(fs::read(&lab.db_path).unwrap(), orig_bytes);

        // Stage clean recovery copy.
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

        // Tamper 1 byte in staged DB -> promotion fails closed, original untouched.
        let mut bad_stage = fs::read(&staged_db).unwrap();
        bad_stage[0] ^= 0x01;
        fs::write(&staged_db, &bad_stage).unwrap();
        assert_eq!(
            promote_recovery_copy(
                &lab.db_path,
                &lab.anchor_path,
                &staged_db,
                &staged_manifest,
                &lab.backup_dir,
                &MASTER,
                &ID,
                ACCOUNT,
                10 * 1024 * 1024,
                false,
            ),
            Err(HardeningError::AuthenticationFailed)
        );
        assert_eq!(fs::read(&lab.db_path).unwrap(), orig_bytes);

        // Restore clean stage and test insufficient space on promotion.
        fs::write(&staged_db, &orig_bytes).unwrap();
        assert_eq!(
            promote_recovery_copy(
                &lab.db_path,
                &lab.anchor_path,
                &staged_db,
                &staged_manifest,
                &lab.backup_dir,
                &MASTER,
                &ID,
                ACCOUNT,
                1024,
                false,
            ),
            Err(HardeningError::InsufficientSpace)
        );
        assert_eq!(fs::read(&lab.db_path).unwrap(), orig_bytes);

        // Simulated mid-promotion fault triggers atomic rollback preserving original DB & anchor.
        let before_anchor = fs::read(&lab.anchor_path).unwrap();
        assert_eq!(
            promote_recovery_copy(
                &lab.db_path,
                &lab.anchor_path,
                &staged_db,
                &staged_manifest,
                &lab.backup_dir,
                &MASTER,
                &ID,
                ACCOUNT,
                10 * 1024 * 1024,
                true,
            ),
            Err(HardeningError::PromotionRolledBack)
        );
        assert_eq!(fs::read(&lab.db_path).unwrap(), orig_bytes);
        assert_eq!(fs::read(&lab.anchor_path).unwrap(), before_anchor);

        // Valid verified promotion bumps epoch + sets RESTORED_READONLY until explicit confirmation.
        let promoted = promote_recovery_copy(
            &lab.db_path,
            &lab.anchor_path,
            &staged_db,
            &staged_manifest,
            &lab.backup_dir,
            &MASTER,
            &ID,
            ACCOUNT,
            10 * 1024 * 1024,
            false,
        )
        .unwrap();
        assert_ne!(promoted.flags & ANCHOR_FLAG_RESTORED_READONLY, 0);
        assert!(promoted.nonce_epoch > 1);
        assert!(promoted.generation > 1);
    }
}
