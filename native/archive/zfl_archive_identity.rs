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

fn identity_tag(master:&[u8;32],id:&[u8;32],account:&[u8])->Result<[u8;32],IdentityError>{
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
