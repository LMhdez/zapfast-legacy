//! Offline archive qualification adapter inside pinned sqlite-storage.
use diesel::{Connection, OptionalExtension, QueryableByName, RunQueryDsl};
use diesel::connection::SimpleConnection;
use diesel::sqlite::SqliteConnection;
use diesel::sql_types::{BigInt,Binary,Nullable};
use std::path::Path;
#[derive(QueryableByName)]
pub struct ArchiveRow {
    #[diesel(sql_type=BigInt)]
    pub timestamp:i64,
    #[diesel(sql_type=Binary)]
    pub sealed:Vec<u8>,
}
#[derive(QueryableByName)]
pub struct ArchivePageRow {
    #[diesel(sql_type=BigInt)]
    pub seq:i64,
    #[diesel(sql_type=BigInt)]
    pub timestamp:i64,
    #[diesel(sql_type=Binary)]
    pub message_token:Vec<u8>,
    #[diesel(sql_type=Binary)]
    pub sealed:Vec<u8>,
}
#[derive(QueryableByName)]
pub struct RecentArchiveRow {
    #[diesel(sql_type=BigInt)]
    pub seq:i64,
    #[diesel(sql_type=BigInt)]
    pub timestamp:i64,
    #[diesel(sql_type=Binary)]
    pub route_token:Vec<u8>,
    #[diesel(sql_type=Binary)]
    pub message_token:Vec<u8>,
    #[diesel(sql_type=Binary)]
    pub sealed:Vec<u8>,
}
#[derive(QueryableByName)]
pub struct AuxArchiveRow {
    #[diesel(sql_type=BigInt)]
    pub seq:i64,
    #[diesel(sql_type=BigInt)]
    pub aux_kind:i64,
    #[diesel(sql_type=Binary)]
    pub key_token:Vec<u8>,
    #[diesel(sql_type=BigInt)]
    pub timestamp:i64,
    #[diesel(sql_type=Binary)]
    pub sealed:Vec<u8>,
}
#[derive(QueryableByName)]
struct Count {
    #[diesel(sql_type=BigInt)]
    n:i64,
}
const AUX_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS zfl_archive_aux_v2 (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        aux_kind INTEGER NOT NULL CHECK(typeof(aux_kind)='integer' AND aux_kind BETWEEN 1 AND 32),
        key_token BLOB NOT NULL CHECK(typeof(key_token)='blob' AND length(key_token)=32),
        timestamp INTEGER NOT NULL CHECK(typeof(timestamp)='integer' AND timestamp BETWEEN 1 AND 4102444800),
        sealed BLOB NOT NULL CHECK(typeof(sealed)='blob' AND length(sealed) BETWEEN 29 AND 65536),
        UNIQUE(aux_kind,key_token)
    );
    CREATE INDEX IF NOT EXISTS zfl_archive_aux_page_v2 ON zfl_archive_aux_v2(aux_kind,seq ASC);";
const AUX_WITNESS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS zfl_aux_witness_v1 (
        slot INTEGER PRIMARY KEY REFERENCES zfl_nonce_v1(slot),
        seq INTEGER NOT NULL CHECK(typeof(seq)='integer' AND seq>0),
        aux_kind INTEGER NOT NULL CHECK(typeof(aux_kind)='integer' AND aux_kind BETWEEN 1 AND 32),
        key_token BLOB NOT NULL CHECK(typeof(key_token)='blob' AND length(key_token)=32),
        timestamp INTEGER NOT NULL CHECK(typeof(timestamp)='integer' AND timestamp BETWEEN 1 AND 4102444800),
        digest BLOB NOT NULL CHECK(typeof(digest)='blob' AND length(digest)=32)
    );
    CREATE INDEX IF NOT EXISTS zfl_aux_witness_key_v1 ON zfl_aux_witness_v1(aux_kind,key_token,slot DESC);";
pub struct FixtureArchive {db:SqliteConnection, read_only: bool}
impl FixtureArchive {
    // Synthetic UI fixture only: never opens a file or session database.
    pub fn memory_fixture()->Result<Self,()>{
        let mut db=SqliteConnection::establish(":memory:").map_err(|_|())?;
        db.batch_execute("PRAGMA recursive_triggers=ON; PRAGMA foreign_keys=ON; PRAGMA cache_size=-512;").map_err(|_|())?;
        db.batch_execute(include_str!("zfl-schema-v1.sql")).map_err(|_|())?;
        db.batch_execute(include_str!("zfl-nonce-v1.sql")).map_err(|_|())?;
        Ok(Self{db, read_only: false})
    }
    // Caller supplies an isolated diagnostic directory, never a session DB.
    pub fn create(path:&Path)->Result<Self,()>{
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600)
            .open(path).map_err(|_|())?;
        let mut a=Self::connect(path)?;
        a.db.batch_execute(include_str!("zfl-schema-v1.sql")).map_err(|_|())?;
        a.db.batch_execute(include_str!("zfl-nonce-v1.sql")).map_err(|_|())?;
        Ok(a)
    }
    pub fn reopen(path:&Path)->Result<Self,()>{
        if !path.symlink_metadata().map_err(|_|())?.file_type().is_file(){return Err(());}
        Self::connect(path)
    }
    fn connect(path:&Path)->Result<Self,()>{
        let mut db=SqliteConnection::establish(path.to_str().ok_or(())?).map_err(|_|())?;
        db.batch_execute("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA recursive_triggers=ON; PRAGMA foreign_keys=ON; PRAGMA cache_size=-512;").map_err(|_|())?;
        Ok(Self{db, read_only: false})
    }
    pub fn lookup(&mut self,route:&[u8;32],message:&[u8;32])->Result<Option<ArchiveRow>,()>{
        diesel::sql_query("SELECT timestamp,sealed FROM zfl_archive_v1 WHERE route_token=? AND message_token=? AND length(sealed) BETWEEN 29 AND 32768")
            .bind::<Binary,_>(route.as_slice()).bind::<Binary,_>(message.as_slice())
            .get_result::<ArchiveRow>(&mut self.db).optional().map_err(|_|())
    }
    // Own connection; no outer transaction. Commit before encrypting.
    fn reserve(&mut self,nonce:&[u8;12])->Result<(),()>{
        if self.read_only { return Err(()); }
        let n=diesel::sql_query("INSERT INTO zfl_nonce_v1(nonce) VALUES(?)")
            .bind::<Binary,_>(nonce.as_slice()).execute(&mut self.db).map_err(|_|())?;
        if n!=1{return Err(());} Ok(())
    }
    fn insert(&mut self,route:&[u8;32],message:&[u8;32],timestamp:i64,sealed:&[u8])->Result<(),()>{
        if self.read_only { return Err(()); }
        if sealed.len()<29||sealed.len()>32768||sealed[0]!=1{return Err(());}
        let n=diesel::sql_query("INSERT INTO zfl_archive_v1(route_token,message_token,timestamp,sealed) SELECT ?,?,?,? WHERE EXISTS(SELECT 1 FROM zfl_nonce_v1 WHERE nonce=?)")
            .bind::<Binary,_>(route.as_slice()).bind::<Binary,_>(message.as_slice())
            .bind::<BigInt,_>(timestamp).bind::<Binary,_>(sealed)
            .bind::<Binary,_>(&sealed[1..13]).execute(&mut self.db).map_err(|_|())?;
        if n!=1{return Err(());} Ok(())
    }
    // Single-owner writer: reserve and commit BEFORE invoking the one-shot
    // encryption callback. On any failure the nonce stays burned. No API
    // to insert ciphertext from a previous reservation, even after reopen.
    // Not rollback protection; restored backups must remain read-only.
    pub fn write_once<F>(&mut self,nonce:&[u8;12],route:&[u8;32],message:&[u8;32],
        timestamp:i64,seal:F)->Result<(),()>
    where F:FnOnce(&[u8;12])->Option<Vec<u8>> {
        if self.read_only { return Err(()); }
        if !(1..=4102444800).contains(&timestamp){return Err(());}
        self.reserve(nonce)?;
        let sealed=seal(nonce).ok_or(())?;
        if sealed.get(1..13)!=Some(nonce.as_slice()){return Err(());}
        self.insert(route,message,timestamp,&sealed)
    }
    // Global recent window for rebuilding the dialog list on reconnect.
    // The returned token is authenticated against the decrypted event.
    pub fn recent(&mut self,watermark:i64,before:(i64,i64),limit:u32)->Result<Vec<RecentArchiveRow>,()>{
        if watermark<0||before.0<1||before.0>4102444801||before.1<1||
            !(1..=32).contains(&limit){return Err(());}
        diesel::sql_query("SELECT seq,timestamp,route_token,message_token,sealed FROM zfl_archive_v1 WHERE seq<=? AND (timestamp,seq)<(?,?) ORDER BY timestamp DESC,seq DESC LIMIT ?")
            .bind::<BigInt,_>(watermark).bind::<BigInt,_>(before.0)
            .bind::<BigInt,_>(before.1).bind::<BigInt,_>(i64::from(limit))
            .load::<RecentArchiveRow>(&mut self.db).map_err(|_|())
    }
    // Latest message per distinct conversation at a stable watermark.
    // Reuse the route/time and recent indexes; no duplicate metadata table.
    pub fn dialogs(&mut self,watermark:i64,before:(i64,i64),limit:u32)->Result<Vec<RecentArchiveRow>,()>{
        if watermark<0||before.0<1||before.0>4102444801||before.1<1||
            !(1..=32).contains(&limit){return Err(());}
        diesel::sql_query(
            "WITH RECURSIVE routes(rt) AS (\
                SELECT (SELECT route_token FROM zfl_archive_v1 ORDER BY route_token ASC LIMIT 1) \
                UNION ALL \
                SELECT (SELECT route_token FROM zfl_archive_v1 WHERE route_token > routes.rt ORDER BY route_token ASC LIMIT 1) \
                FROM routes WHERE routes.rt IS NOT NULL\
            ), latest AS (\
                SELECT (SELECT b.seq FROM zfl_archive_v1 b WHERE b.route_token=r.rt AND b.seq<=?1 ORDER BY b.timestamp DESC,b.seq DESC LIMIT 1) AS latest_seq \
                FROM routes r WHERE r.rt IS NOT NULL\
            ) \
            SELECT a.seq,a.timestamp,a.route_token,a.message_token,a.sealed \
            FROM latest l JOIN zfl_archive_v1 a ON a.seq=l.latest_seq \
            WHERE (a.timestamp,a.seq)<(?2,?3) \
            ORDER BY a.timestamp DESC,a.seq DESC LIMIT ?4"
        )
            .bind::<BigInt,_>(watermark).bind::<BigInt,_>(before.0)
            .bind::<BigInt,_>(before.1)
            .bind::<BigInt,_>(i64::from(limit)).load::<RecentArchiveRow>(&mut self.db).map_err(|_|())
    }
    // A separate personal archive, never the existing diagnostic or session DB.
    // Explicit creation, same DDL and one additional recent-list index.
    pub fn create_personal(path:&Path,id:&[u8;32],tag:&[u8;32])->Result<Self,()>{
        personal_parent(path)?;
        if path.symlink_metadata().is_ok(){return Err(());}
        let mut a=Self::create(path)?;
        a.db.immediate_transaction::<_,diesel::result::Error,_>(|db|{
            db.batch_execute(include_str!("zfl-identity-v2.sql"))?;
            db.batch_execute("CREATE INDEX zfl_archive_recent_v1 ON zfl_archive_v1(timestamp DESC,seq DESC);")?;
            db.batch_execute(AUX_SCHEMA)?;
            db.batch_execute(AUX_WITNESS_SCHEMA)?;
            let n=diesel::sql_query("INSERT INTO zfl_identity_v1(slot,format,archive_id,tag) VALUES(1,2,?,?)")
                .bind::<Binary,_>(id.as_slice()).bind::<Binary,_>(tag.as_slice()).execute(db)?;
            if n!=1{return Err(diesel::result::Error::RollbackTransaction);}
            Ok(())
        }).map_err(|_|())?;
        Ok(a)
    }
    fn open_personal_ro_verified(path:&Path,check:impl FnOnce(&IdentityRecord)->bool)->Result<SqliteConnection,()>{
        use std::os::unix::fs::MetadataExt;
        let dir=personal_parent(path)?;
        let file=path.symlink_metadata().map_err(|_|())?;
        if !file.is_file()||file.mode()&0o7777!=0o600||file.nlink()!=1||file.uid()!=dir.uid(){return Err(());}
        let journal=path.with_file_name("archive.sqlite-journal");
        let wal=path.with_file_name("archive.sqlite-wal");
        let shm=path.with_file_name("archive.sqlite-shm");
        for side in [&journal,&wal,&shm]{
            if !matches!(side.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return Err(());}
        }
        let mut ro=SqliteConnection::establish(&identity_uri(path)?).map_err(|_|())?;
        ro.batch_execute("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA cache_size=-512;").map_err(|_|())?;
        let row=personal_identity(&mut ro)?;
        if !check(&row){return Err(());}
        Ok(ro)
    }
    // Restored backups / uncertain nonce state must remain read-only so no
    // previously committed nonce can ever be reused after rollback.
    pub fn reopen_personal_readonly(path:&Path,check:impl FnOnce(&IdentityRecord)->bool)->Result<Self,()>{
        let ro=Self::open_personal_ro_verified(path,check)?;
        Ok(Self{db:ro,read_only:true})
    }
    pub fn verify_personal_or_lab_readonly(path:&Path,check:impl FnOnce(&IdentityRecord)->bool)->Result<Self,()>{
        use std::os::unix::fs::MetadataExt;
        if !path.is_absolute()||path.components().any(|c|matches!(c,std::path::Component::ParentDir))||
            path.file_name().and_then(|n|n.to_str())!=Some("archive.sqlite"){return Err(());}
        let parent=path.parent().ok_or(())?;
        let pname=parent.file_name().and_then(|n|n.to_str());
        if !matches!(pname,Some("ZapFastArchiveV1")|Some("ZFLArchiveIdentityLabV1")){return Err(());}
        let dir=parent.symlink_metadata().map_err(|_|())?;
        if !dir.is_dir()||dir.mode()&0o7777!=0o700{return Err(());}
        let file=path.symlink_metadata().map_err(|_|())?;
        if !file.is_file()||file.mode()&0o7777!=0o600||file.nlink()!=1||file.uid()!=dir.uid()||file.len()==0{return Err(());}
        for side in ["archive.sqlite-journal","archive.sqlite-wal","archive.sqlite-shm"]{
            if !matches!(path.with_file_name(side).symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return Err(());}
        }
        let mut ro=SqliteConnection::establish(&identity_uri(path)?).map_err(|_|())?;
        ro.batch_execute("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA cache_size=-512;").map_err(|_|())?;
        let row=personal_identity(&mut ro)?;
        if !check(&row){return Err(());}
        let integ=diesel::sql_query("PRAGMA integrity_check(1)").load::<IntegrityRow>(&mut ro).map_err(|_|())?;
        if integ.len()!=1||integ[0].integrity_check!="ok"{return Err(());}
        Ok(Self{db:ro,read_only:true})
    }
    // No implicit creation. Verify account-bound header on a read-only
    // connection first. Unknown or interrupted state is left untouched.
    pub fn reopen_personal(path:&Path,check:impl FnOnce(&IdentityRecord)->bool)->Result<Self,()>{
        let ro=Self::open_personal_ro_verified(path,check)?;
        drop(ro);
        let mut db=SqliteConnection::establish(&identity_uri(path)?.replace("?mode=ro&","?mode=rw&")).map_err(|_|())?;
        db.batch_execute("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA recursive_triggers=ON; PRAGMA foreign_keys=ON; PRAGMA cache_size=-512;").map_err(|_|())?;
        Ok(Self{db, read_only: false})
    }
    pub fn ensure_aux_schema(&mut self)->Result<(),()>{
        if self.read_only {return Err(());}
        self.db.immediate_transaction::<_,diesel::result::Error,_>(|db|{
            db.batch_execute(AUX_SCHEMA)?;
            db.batch_execute(AUX_WITNESS_SCHEMA)
        }).map_err(|_|())
    }
    pub fn watermark(&mut self)->Result<i64,()>{
        diesel::sql_query("SELECT COALESCE(MAX(seq),0) AS n FROM zfl_archive_v1")
            .get_result::<Count>(&mut self.db).map(|row|row.n).map_err(|_|())
    }
    pub fn nonce_watermark(&mut self)->Result<i64,()>{
        diesel::sql_query("SELECT COALESCE(MAX(slot),0) AS n FROM zfl_nonce_v1")
            .get_result::<Count>(&mut self.db).map(|row|row.n).map_err(|_|())
    }
    pub fn has_nonce(&mut self,nonce:&[u8])->Result<bool,()>{
        if nonce.len()!=12 { return Err(()); }
        let c = diesel::sql_query("SELECT COUNT(*) AS n FROM zfl_nonce_v1 WHERE nonce=?")
            .bind::<Binary,_>(nonce)
            .get_result::<Count>(&mut self.db).map_err(|_|())?;
        Ok(c.n==1)
    }
    pub fn watermarks_and_tail(&mut self)->Result<(i64,i64,Option<RecentArchiveRow>),()>{
        let max_seq=self.watermark()?;
        let max_slot=self.nonce_watermark()?;
        let tail=if max_seq>0{
            diesel::sql_query("SELECT seq,timestamp,route_token,message_token,sealed FROM zfl_archive_v1 WHERE seq=? LIMIT 1")
                .bind::<BigInt,_>(max_seq)
                .load::<RecentArchiveRow>(&mut self.db).map_err(|_|())?
                .pop()
        }else{None};
        Ok((max_seq,max_slot,tail))
    }
    pub fn stream_rows_after(&mut self,after_seq:i64,limit:u32)->Result<Vec<RecentArchiveRow>,()>{
        if after_seq<0 || !(1..=64).contains(&limit){ return Err(()); }
        diesel::sql_query("SELECT seq,timestamp,route_token,message_token,sealed FROM zfl_archive_v1 WHERE seq>? ORDER BY seq ASC LIMIT ?")
            .bind::<BigInt,_>(after_seq).bind::<BigInt,_>(i64::from(limit))
            .load::<RecentArchiveRow>(&mut self.db).map_err(|_|())
    }
    pub fn stream_nonces_after(&mut self,after_slot:i64,limit:u32)->Result<Vec<NonceLedgerRow>,()>{
        if after_slot<0 || !(1..=64).contains(&limit){ return Err(()); }
        let query = if self.has_table("zfl_aux_witness_v1")? {
            "SELECT n.slot,n.nonce,w.seq AS aux_seq,w.aux_kind,w.timestamp AS aux_stamp,
                CASE WHEN w.slot IS NULL OR length(w.key_token)=32 THEN w.key_token ELSE X'' END AS aux_key,
                CASE WHEN w.slot IS NULL OR length(w.digest)=32 THEN w.digest ELSE X'' END AS aux_digest
             FROM zfl_nonce_v1 n LEFT JOIN zfl_aux_witness_v1 w ON w.slot=n.slot WHERE n.slot>? ORDER BY n.slot ASC LIMIT ?"
        } else {
            "SELECT slot,nonce,NULL AS aux_seq,NULL AS aux_kind,NULL AS aux_stamp,NULL AS aux_key,NULL AS aux_digest
             FROM zfl_nonce_v1 WHERE slot>? ORDER BY slot ASC LIMIT ?"
        };
        diesel::sql_query(query)
            .bind::<BigInt,_>(after_slot).bind::<BigInt,_>(i64::from(limit))
            .load::<NonceLedgerRow>(&mut self.db).map_err(|_|())
    }
    // One scoped page from the same insertion watermark; not a durable
    // snapshot of deletes or edits. No OFFSET and no second connection.
    pub fn page(&mut self,route:&[u8;32],watermark:i64,before:(i64,i64),limit:u32)->Result<Vec<ArchivePageRow>,()>{
        if watermark<0||before.0<1||before.0>4102444801||before.1<1||
            !(1..=32).contains(&limit){return Err(());}
        diesel::sql_query(include_str!("zfl-page-v1.sql"))
            .bind::<Binary,_>(route.as_slice()).bind::<BigInt,_>(watermark)
            .bind::<BigInt,_>(before.0).bind::<BigInt,_>(before.1)
            .bind::<BigInt,_>(i64::from(limit))
            .load::<ArchivePageRow>(&mut self.db).map_err(|_|())
    }
    pub fn export_page(&mut self,route:&[u8;32],watermark:i64,after:(i64,i64),limit:u32)->Result<Vec<ArchivePageRow>,()>{
        if watermark<0||after.0<0||after.1<0||!(1..=32).contains(&limit){return Err(());}
        diesel::sql_query("SELECT seq,timestamp,message_token,sealed FROM zfl_archive_v1 \
            WHERE route_token=? AND seq<=? AND (timestamp,seq)>(?,?) ORDER BY timestamp ASC,seq ASC LIMIT ?")
            .bind::<Binary,_>(route.as_slice()).bind::<BigInt,_>(watermark)
            .bind::<BigInt,_>(after.0).bind::<BigInt,_>(after.1).bind::<BigInt,_>(i64::from(limit))
            .load::<ArchivePageRow>(&mut self.db).map_err(|_|())
    }
    pub fn write_aux_once<F>(&mut self,nonce:&[u8;12],aux_kind:i64,key_token:&[u8;32],timestamp:i64,seal:F)->Result<i64,()>
    where F:FnOnce(&[u8;12])->Option<(Vec<u8>,[u8;32])> {
        if self.read_only || !(1..=32).contains(&aux_kind) || !(1..=4102444800).contains(&timestamp) { return Err(()); }
        self.reserve(nonce)?;
        let (sealed,digest)=seal(nonce).ok_or(())?;
        if sealed.len()<29||sealed.len()>65536||sealed[0]!=1||sealed.get(1..13)!=Some(nonce.as_slice()){return Err(());}
        self.db.immediate_transaction(|db| {
            let seq=diesel::sql_query(
                "INSERT INTO zfl_archive_aux_v2(aux_kind,key_token,timestamp,sealed) VALUES(?,?,?,?)
                 ON CONFLICT(aux_kind,key_token) DO UPDATE SET timestamp=excluded.timestamp,sealed=excluded.sealed RETURNING seq AS n"
            ).bind::<BigInt,_>(aux_kind).bind::<Binary,_>(key_token.as_slice())
                .bind::<BigInt,_>(timestamp).bind::<Binary,_>(&sealed)
                .get_result::<Count>(db)?.n;
            let n=diesel::sql_query(
                "INSERT INTO zfl_aux_witness_v1(slot,seq,aux_kind,key_token,timestamp,digest)
                 SELECT slot,?,?,?,?,? FROM zfl_nonce_v1 WHERE nonce=?"
            ).bind::<BigInt,_>(seq).bind::<BigInt,_>(aux_kind).bind::<Binary,_>(key_token.as_slice())
                .bind::<BigInt,_>(timestamp).bind::<Binary,_>(digest.as_slice())
                .bind::<Binary,_>(nonce.as_slice()).execute(db)?;
            if n!=1 { return Err(diesel::result::Error::RollbackTransaction); }
            Ok(seq)
        }).map_err(|_: diesel::result::Error| ())
    }
    pub fn next_aux_seq(&mut self,kind:i64,key:&[u8;32])->Result<i64,()>{
        diesel::sql_query(
            "SELECT COALESCE((SELECT seq FROM zfl_archive_aux_v2 WHERE aux_kind=? AND key_token=?),
                COALESCE((SELECT seq FROM sqlite_sequence WHERE name='zfl_archive_aux_v2'),0)+1) AS n"
        ).bind::<BigInt,_>(kind).bind::<Binary,_>(key.as_slice())
            .get_result::<Count>(&mut self.db).map_err(|_|()).and_then(|row| if row.n>0 {Ok(row.n)} else {Err(())})
    }
    fn has_table(&mut self,name:&str)->Result<bool,()>{
        diesel::sql_query("SELECT COUNT(*) AS n FROM sqlite_master WHERE type='table' AND name=?")
            .bind::<diesel::sql_types::Text,_>(name).get_result::<Count>(&mut self.db)
            .map(|c|c.n==1).map_err(|_|())
    }
    pub fn verify_aux_projection(&mut self, hash:impl Fn(&[u8])->[u8;32])->Result<(),()>{
        let has_rows=self.has_table("zfl_archive_aux_v2")?;
        let has_witnesses=self.has_table("zfl_aux_witness_v1")?;
        if !has_witnesses {
            if !has_rows { return Ok(()); }
            let present=diesel::sql_query("SELECT EXISTS(SELECT 1 FROM zfl_archive_aux_v2) AS n")
                .get_result::<Count>(&mut self.db).map_err(|_|())?.n;
            return if present==0 {Ok(())} else {Err(())};
        }
        if !has_rows { return Err(()); }
        let invalid=diesel::sql_query(
            "SELECT EXISTS(SELECT 1 FROM zfl_aux_witness_v1 w LEFT JOIN zfl_nonce_v1 n ON n.slot=w.slot WHERE n.slot IS NULL)
                OR EXISTS(SELECT 1 FROM zfl_archive_aux_v2 a WHERE NOT EXISTS(
                    SELECT 1 FROM zfl_aux_witness_v1 w WHERE w.aux_kind=a.aux_kind AND w.key_token=a.key_token)) AS n"
        ).get_result::<Count>(&mut self.db).map_err(|_|())?.n;
        if invalid!=0 { return Err(()); }
        let mut after=0;
        loop {
            let rows=diesel::sql_query(
                "SELECT w.slot,w.seq,w.timestamp,n.nonce,
                    CASE WHEN length(w.digest)=32 THEN w.digest ELSE X'' END AS digest,
                    a.seq AS row_seq,a.timestamp AS row_stamp,
                    CASE WHEN length(a.sealed)<=65536 THEN a.sealed ELSE X'' END AS sealed
                 FROM zfl_aux_witness_v1 w JOIN zfl_nonce_v1 n ON n.slot=w.slot
                 LEFT JOIN zfl_archive_aux_v2 a ON a.aux_kind=w.aux_kind AND a.key_token=w.key_token
                 WHERE w.slot>? AND w.slot=(SELECT MAX(t.slot) FROM zfl_aux_witness_v1 t
                       WHERE t.aux_kind=w.aux_kind AND t.key_token=w.key_token)
                 ORDER BY w.slot LIMIT 8"
            ).bind::<BigInt,_>(after).load::<AuxProjection>(&mut self.db).map_err(|_|())?;
            if rows.is_empty(){return Ok(());}
            for record in rows {
                let sealed=record.sealed.as_deref().ok_or(())?;
                if record.row_seq!=Some(record.seq) || record.row_stamp!=Some(record.timestamp)
                    || sealed.len()<29 || sealed[0]!=1 || sealed.get(1..13)!=Some(record.nonce.as_slice())
                    || hash(sealed).as_slice()!=record.digest.as_slice() {
                    return Err(());
                }
                after=record.slot;
            }
        }
    }
    pub fn read_aux(&mut self,aux_kind:i64,key_token:&[u8;32])->Result<Option<AuxArchiveRow>,()>{
        if !(1..=32).contains(&aux_kind){return Err(());}
        if !self.has_table("zfl_archive_aux_v2")?{return Ok(None);}
        diesel::sql_query("SELECT seq,aux_kind,key_token,timestamp,sealed FROM zfl_archive_aux_v2 WHERE aux_kind=? AND key_token=? AND length(sealed) BETWEEN 29 AND 65536")
            .bind::<BigInt,_>(aux_kind).bind::<Binary,_>(key_token.as_slice())
            .get_result::<AuxArchiveRow>(&mut self.db).optional().map_err(|_|())
    }
    pub fn page_aux(&mut self,aux_kind:i64,after_seq:i64,limit:u32)->Result<Vec<AuxArchiveRow>,()>{
        if !(1..=32).contains(&aux_kind)||after_seq<0||!(1..=64).contains(&limit){return Err(());}
        if !self.has_table("zfl_archive_aux_v2")?{return Ok(Vec::new());}
        diesel::sql_query("SELECT seq,aux_kind,key_token,timestamp,sealed FROM zfl_archive_aux_v2 WHERE aux_kind=? AND seq>? AND length(sealed) BETWEEN 29 AND 65536 ORDER BY seq ASC LIMIT ?")
            .bind::<BigInt,_>(aux_kind).bind::<BigInt,_>(after_seq).bind::<BigInt,_>(i64::from(limit))
            .load::<AuxArchiveRow>(&mut self.db).map_err(|_|())
    }
    // Synthetic fault only. Never used against an application archive.
    pub fn corrupt_page_fixture(&mut self,seq:i64)->Result<(),()>{
        if self.read_only { return Err(()); }
        let n=diesel::sql_query("UPDATE zfl_archive_v1 SET sealed=zeroblob(length(sealed)) WHERE seq=?")
            .bind::<BigInt,_>(seq).execute(&mut self.db).map_err(|_|())?;
        if n!=1{return Err(());} Ok(())
    }
    pub fn delete_row_fixture(&mut self,seq:i64)->Result<(),()>{
        if self.read_only { return Err(()); }
        let n=diesel::sql_query("DELETE FROM zfl_archive_v1 WHERE seq=?")
            .bind::<BigInt,_>(seq).execute(&mut self.db).map_err(|_|())?;
        if n!=1{return Err(());} Ok(())
    }
    pub fn substitute_row_fixture(&mut self,seq:i64,message:&[u8;32],timestamp:i64,sealed:&[u8])->Result<(),()>{
        if self.read_only { return Err(()); }
        let n=diesel::sql_query("UPDATE zfl_archive_v1 SET message_token=?,timestamp=?,sealed=? WHERE seq=?")
            .bind::<Binary,_>(message.as_slice())
            .bind::<BigInt,_>(timestamp)
            .bind::<Binary,_>(sealed)
            .bind::<BigInt,_>(seq)
            .execute(&mut self.db).map_err(|_|())?;
        if n!=1{return Err(());} Ok(())
    }
    pub fn counts(&mut self)->Result<(i64,i64),()>{
        let rows=diesel::sql_query("SELECT COUNT(*) AS n FROM zfl_archive_v1").get_result::<Count>(&mut self.db).map_err(|_|())?;
        let nonces=diesel::sql_query("SELECT COUNT(*) AS n FROM zfl_nonce_v1").get_result::<Count>(&mut self.db).map_err(|_|())?;
        Ok((rows.n,nonces.n))
    }
    pub fn fail_insert_fixture(&mut self,enabled:bool)->Result<(),()>{
        if self.read_only { return Err(()); }
        let sql=if enabled {"CREATE TEMP TRIGGER zfl_fixture_fail BEFORE INSERT ON zfl_archive_v1 BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;"}else{"DROP TRIGGER temp.zfl_fixture_fail;"};
        self.db.batch_execute(sql).map_err(|_|())
    }
}


// P6.9A: read-only identity probe, restricted to a synthetic lab directory.
// This is NOT a writer, migration, or a production archive opener.
#[derive(QueryableByName)]
pub struct IdentityRecord {
    #[diesel(sql_type=BigInt)]
    pub format:i64,
    #[diesel(sql_type=Binary)]
    pub archive_id:Vec<u8>,
    #[diesel(sql_type=Binary)]
    pub tag:Vec<u8>,
}

fn identity_uri(path:&Path)->Result<String,()>{
    if !path.is_absolute(){return Err(());}
    let raw=path.to_str().ok_or(())?;
    if raw.contains('\0'){return Err(());}
    // Encode every byte except URI unreserved characters and path separators.
    // In particular, '%' '?' and '#' cannot inject URI options.
    let mut uri=String::from("file:");
    for b in raw.bytes(){
        if b.is_ascii_alphanumeric()||matches!(b,b'/'|b'-'|b'_'|b'.'|b'~'){
            uri.push(char::from(b));
        }else{
            use std::fmt::Write;
            write!(&mut uri,"%{b:02X}").map_err(|_|())?;
        }
    }
    uri.push_str("?mode=ro&cache=private");
    Ok(uri)
}

#[cfg(unix)]
fn identity_lab_parent(path:&Path)->Result<(&Path,std::fs::Metadata),()>{
    use std::os::unix::fs::MetadataExt;
    if !path.is_absolute()||path.components().any(|c|matches!(c,std::path::Component::ParentDir))||
        path.file_name().and_then(|n|n.to_str())!=Some("archive.sqlite"){return Err(());}
    let parent=path.parent().ok_or(())?;
    if parent.file_name().and_then(|n|n.to_str())!=Some("ZFLArchiveIdentityLabV1"){return Err(());}
    let dir=parent.symlink_metadata().map_err(|_|())?;
    if !dir.is_dir()||dir.mode()&0o7777!=0o700{return Err(());}
    Ok((parent,dir))
}

#[cfg(unix)]
fn identity_inventory(path:&Path)->Result<(u64,u64,u64,u64),()>{
    use std::os::unix::fs::MetadataExt;
    let (parent,dir)=identity_lab_parent(path)?;
    let db=path.symlink_metadata().map_err(|_|())?;
    if !db.is_file()||db.mode()&0o7777!=0o600||db.nlink()!=1||
        db.uid()!=dir.uid()||db.len()==0||db.len()>1048576{return Err(());}
    // No implicit recovery: even a legitimate journal is a blocked state.
    let mut entries=std::fs::read_dir(parent).map_err(|_|())?;
    if entries.next().ok_or(())?.map_err(|_|())?.file_name()!="archive.sqlite"||
        entries.next().is_some(){return Err(());}
    Ok((dir.dev(),dir.ino(),db.dev(),db.ino()))
}

// Explicit create of a NEW synthetic laboratory archive only. Never called
// by the read-only probe; failures leave evidence in place, not a rollback
// that deletes an identity or a database.
#[cfg(unix)]
pub fn create_identity_lab(path:&Path,id:&[u8;32],tag:&[u8;32])->Result<(),()>{
    let (parent,_)=identity_lab_parent(path)?;
    if std::fs::read_dir(parent).map_err(|_|())?.next().is_some(){return Err(());}
    let mut a=FixtureArchive::create(path)?;
    a.db.immediate_transaction::<_,diesel::result::Error,_>(|db|{
        db.batch_execute(include_str!("zfl-identity-v2.sql"))?;
        let n=diesel::sql_query("INSERT INTO zfl_identity_v1(slot,format,archive_id,tag) VALUES(1,2,?,?)")
            .bind::<Binary,_>(id.as_slice()).bind::<Binary,_>(tag.as_slice())
            .execute(db)?;
        if n!=1{return Err(diesel::result::Error::RollbackTransaction);}
        Ok(())
    }).map_err(|_|())?;
    drop(a);
    identity_inventory(path)?;
    Ok(())
}

#[cfg(unix)]
pub fn probe_identity_lab(path:&Path)->Result<IdentityRecord,()>{
    let initial=identity_inventory(path)?;
    // Diesel 2.4 uses SQLITE_OPEN_URI; mode=ro overrides CREATE/READWRITE.
    // Never call FixtureArchive::connect or modify journal_mode here.
    let mut db=SqliteConnection::establish(&identity_uri(path)?).map_err(|_|())?;
    db.batch_execute("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY; PRAGMA cache_size=-512;").map_err(|_|())?;
    let version=diesel::sql_query("SELECT user_version AS n FROM pragma_user_version")
        .get_result::<Count>(&mut db).map_err(|_|())?;
    if version.n!=2{return Err(());}
    let shape=diesel::sql_query("SELECT COUNT(*) AS n FROM sqlite_schema WHERE name='zfl_identity_v1' AND type='table' AND sql LIKE 'CREATE TABLE %'")
        .get_result::<Count>(&mut db).map_err(|_|())?;
    if shape.n!=1{return Err(());}
    // Bound result allocation even if an untrusted schema contains oversized
    // values. No payload reads; reject a second identity instead of masking it.
    let mut records=diesel::sql_query("SELECT CASE WHEN typeof(format)='integer' THEN format ELSE -1 END AS format, CASE WHEN typeof(archive_id)='blob' AND length(archive_id)=32 THEN archive_id ELSE X'' END AS archive_id, CASE WHEN typeof(tag)='blob' AND length(tag)=32 THEN tag ELSE X'' END AS tag FROM zfl_identity_v1 LIMIT 2")
        .load::<IdentityRecord>(&mut db).map_err(|_|())?;
    if records.len()!=1{return Err(());}
    let row=records.pop().ok_or(())?;
    if row.format!=2||row.archive_id.len()!=32||row.tag.len()!=32{return Err(());}
    drop(db);
    if identity_inventory(path)?!=initial{return Err(());}
    Ok(row)
}


// P6.9C1: bounded read-only structural audit of the existing synthetic lab.
// No production writer, no repair, no journal recovery, no schema migration.
#[derive(QueryableByName,PartialEq,Eq)]
struct SchemaEntry {
    #[diesel(sql_type=diesel::sql_types::Text)]
    kind:String,
    #[diesel(sql_type=diesel::sql_types::Text)]
    name:String,
    #[diesel(sql_type=diesel::sql_types::Text)]
    owner:String,
    #[diesel(sql_type=diesel::sql_types::Nullable<diesel::sql_types::Text>)]
    definition:Option<String>,
}
#[derive(QueryableByName)]
struct IntegrityRow {
    #[diesel(sql_type=diesel::sql_types::Text)]
    integrity_check:String,
}
#[cfg(unix)]
pub fn audit_identity_lab(path:&Path)->Result<(i64,i64),()>{
    let initial=identity_inventory(path)?;
    let mut db=SqliteConnection::establish(&identity_uri(path)?).map_err(|_|())?;
    db.batch_execute("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY; PRAGMA cache_size=-512;").map_err(|_|())?;
    // Compare the entire schema against a reference built by this same engine
    // from the exact versioned DDL. Include internal indexes and sqlite_sequence.
    let mut reference=FixtureArchive::memory_fixture()?;
    reference.db.batch_execute(include_str!("zfl-identity-v2.sql")).map_err(|_|())?;
    let schema="SELECT type AS kind,name,tbl_name AS owner,sql AS definition FROM sqlite_schema ORDER BY type,name";
    let expected=diesel::sql_query(schema).load::<SchemaEntry>(&mut reference.db).map_err(|_|())?;
    let actual=diesel::sql_query(schema).load::<SchemaEntry>(&mut db).map_err(|_|())?;
    if actual!=expected{return Err(());}
    drop(reference);
    let version=diesel::sql_query("SELECT user_version AS n FROM pragma_user_version").get_result::<Count>(&mut db).map_err(|_|())?;
    if version.n!=2{return Err(());}
    // Limit error rows and avoid returning database contents or error strings.
    let integrity=diesel::sql_query("PRAGMA integrity_check(1)")
        .load::<IntegrityRow>(&mut db).map_err(|_|())?;
    if integrity.len()!=1||integrity[0].integrity_check!="ok"{return Err(());}
    // Burned reservations without messages are legitimate. Missing reservations
    // and repeated use of one nonce by distinct rows are never legitimate.
    let checks=[
        "SELECT COUNT(*) AS n FROM zfl_nonce_v1 WHERE typeof(nonce)<>'blob' OR length(nonce)<>12 OR slot<1 OR slot>1048576",
        "SELECT COUNT(*) AS n FROM zfl_archive_v1 WHERE typeof(sealed)<>'blob' OR length(sealed) NOT BETWEEN 29 AND 32768 OR substr(sealed,1,1)<>X'01' OR NOT EXISTS(SELECT 1 FROM zfl_nonce_v1 n WHERE n.nonce=substr(zfl_archive_v1.sealed,2,12))",
        "SELECT COUNT(*) AS n FROM (SELECT substr(sealed,2,12) FROM zfl_archive_v1 GROUP BY substr(sealed,2,12) HAVING COUNT(*)>1)",
        "SELECT COUNT(*) AS n FROM (SELECT slot,ROW_NUMBER() OVER(ORDER BY slot) AS expected FROM zfl_nonce_v1) WHERE slot<>expected",
        "SELECT COUNT(*) AS n FROM zfl_identity_v1 WHERE slot<>1 OR format<>2 OR typeof(archive_id)<>'blob' OR length(archive_id)<>32 OR typeof(tag)<>'blob' OR length(tag)<>32",
        "SELECT COUNT(*) AS n FROM sqlite_sequence WHERE name NOT IN ('zfl_nonce_v1','zfl_archive_v1') OR typeof(seq)<>'integer' OR seq<0",
        "SELECT COUNT(*) AS n FROM (SELECT name FROM sqlite_sequence GROUP BY name HAVING COUNT(*)<>1)",
        "SELECT CASE WHEN COALESCE((SELECT seq FROM sqlite_sequence WHERE name='zfl_nonce_v1'),0)=COALESCE((SELECT MAX(slot) FROM zfl_nonce_v1),0) THEN 0 ELSE 1 END AS n",
        "SELECT CASE WHEN COALESCE((SELECT seq FROM sqlite_sequence WHERE name='zfl_archive_v1'),0)>=COALESCE((SELECT MAX(seq) FROM zfl_archive_v1),0) THEN 0 ELSE 1 END AS n",
    ];
    for sql in checks {
        if diesel::sql_query(sql).get_result::<Count>(&mut db).map_err(|_|())?.n!=0{return Err(());}
    }
    let identities=diesel::sql_query("SELECT COUNT(*) AS n FROM zfl_identity_v1").get_result::<Count>(&mut db).map_err(|_|())?.n;
    let rows=diesel::sql_query("SELECT COUNT(*) AS n FROM zfl_archive_v1").get_result::<Count>(&mut db).map_err(|_|())?.n;
    let nonces=diesel::sql_query("SELECT COUNT(*) AS n FROM zfl_nonce_v1").get_result::<Count>(&mut db).map_err(|_|())?.n;
    if identities!=1||rows<0||nonces<rows||nonces>1048576{return Err(());}
    drop(db);
    if identity_inventory(path)?!=initial{return Err(());}
    Ok((rows,nonces))
}


fn personal_parent(path:&Path)->Result<std::fs::Metadata,()>{
    use std::os::unix::fs::MetadataExt;
    if !path.is_absolute()||path.components().any(|c|matches!(c,std::path::Component::ParentDir))||
        path.file_name().and_then(|n|n.to_str())!=Some("archive.sqlite"){return Err(());}
    let parent=path.parent().ok_or(())?;
    if parent.file_name().and_then(|n|n.to_str())!=Some("ZapFastArchiveV1"){return Err(());}
    let dir=parent.symlink_metadata().map_err(|_|())?;
    if !dir.is_dir()||dir.mode()&0o7777!=0o700{return Err(());}
    Ok(dir)
}
fn personal_identity(db:&mut SqliteConnection)->Result<IdentityRecord,()>{
    if diesel::sql_query("PRAGMA user_version").get_result::<PersonalVersion>(db).map_err(|_|())?.user_version!=2{return Err(());}
    let mut rows=diesel::sql_query("SELECT format,CASE WHEN typeof(archive_id)='blob' AND length(archive_id)=32 THEN archive_id ELSE X'' END AS archive_id,CASE WHEN typeof(tag)='blob' AND length(tag)=32 THEN tag ELSE X'' END AS tag FROM zfl_identity_v1 LIMIT 2")
        .load::<IdentityRecord>(db).map_err(|_|())?;
    if rows.len()!=1{return Err(());}
    let row=rows.pop().ok_or(())?;
    if row.format!=2||row.archive_id.len()!=32||row.tag.len()!=32{return Err(());}
    Ok(row)
}
#[derive(QueryableByName)]
struct PersonalVersion {
    #[diesel(sql_type=BigInt)]
    user_version:i64,
}

#[derive(QueryableByName, Clone, Debug)]
pub struct NonceLedgerRow {
    #[diesel(sql_type = BigInt)]
    pub slot: i64,
    #[diesel(sql_type = Binary)]
    pub nonce: Vec<u8>,
    #[diesel(sql_type = Nullable<BigInt>)]
    pub aux_seq: Option<i64>,
    #[diesel(sql_type = Nullable<BigInt>)]
    pub aux_kind: Option<i64>,
    #[diesel(sql_type = Nullable<BigInt>)]
    pub aux_stamp: Option<i64>,
    #[diesel(sql_type = Nullable<Binary>)]
    pub aux_key: Option<Vec<u8>>,
    #[diesel(sql_type = Nullable<Binary>)]
    pub aux_digest: Option<Vec<u8>>,
}

pub struct AuxWitness {
    pub seq: i64,
    pub kind: i64,
    pub timestamp: i64,
    pub key: [u8;32],
    pub digest: [u8;32],
}

impl NonceLedgerRow {
    pub fn aux_witness(&self)->Result<Option<AuxWitness>,()>{
        match (self.aux_seq,self.aux_kind,self.aux_stamp,&self.aux_key,&self.aux_digest) {
            (None,None,None,None,None) => Ok(None),
            (Some(seq),Some(kind),Some(timestamp),Some(key),Some(digest))
                if seq>0 && (1..=32).contains(&kind) && (1..=4102444800).contains(&timestamp) => {
                Ok(Some(AuxWitness {seq,kind,timestamp,
                    key:key.as_slice().try_into().map_err(|_|())?,
                    digest:digest.as_slice().try_into().map_err(|_|())?}))
            }
            _ => Err(()),
        }
    }
}

#[derive(QueryableByName)]
struct AuxProjection {
    #[diesel(sql_type=BigInt)] slot:i64,
    #[diesel(sql_type=BigInt)] seq:i64,
    #[diesel(sql_type=BigInt)] timestamp:i64,
    #[diesel(sql_type=Binary)] nonce:Vec<u8>,
    #[diesel(sql_type=Binary)] digest:Vec<u8>,
    #[diesel(sql_type=Nullable<BigInt>)] row_seq:Option<i64>,
    #[diesel(sql_type=Nullable<BigInt>)] row_stamp:Option<i64>,
    #[diesel(sql_type=Nullable<Binary>)] sealed:Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum SessionDbStatus {
    Missing = 0,
    Paired = 1,
    Unpaired = 2,
    Corrupt = -2,
}

#[derive(QueryableByName)]
struct QuickCheckRow {
    #[diesel(sql_type = diesel::sql_types::Text)]
    quick_check: String,
}

#[derive(QueryableByName)]
struct ProbeText {
    #[diesel(sql_type = diesel::sql_types::Text)]
    val: String,
}

fn session_ro_uri(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut encoded = String::with_capacity(raw.len() + 16);
    for ch in raw.chars() {
        match ch {
            '%' => encoded.push_str("%25"),
            '?' => encoded.push_str("%3F"),
            '#' => encoded.push_str("%23"),
            c => encoded.push(c),
        }
    }
    format!("file:{encoded}?mode=ro")
}

fn has_session_sidecars(path: &Path) -> bool {
    let base = path.as_os_str().to_string_lossy();
    ["-wal", "-shm", "-journal"]
        .iter()
        .any(|ext| Path::new(&format!("{base}{ext}")).symlink_metadata().is_ok())
}

/// Inspects a session SQLite file strictly read-only without creating files or
/// running migrations. Distinguishes missing, paired (`device.pn` non-empty),
/// incomplete/unpaired, and corrupt/orphaned-sidecar states.
pub fn probe_session_db_status(path: &Path) -> SessionDbStatus {
    probe_session_db_identity(path).0
}

pub fn probe_session_db_identity(path: &Path) -> (SessionDbStatus, Option<String>) {
    let Ok(meta) = path.symlink_metadata() else {
        return if has_session_sidecars(path) {
            (SessionDbStatus::Corrupt, None)
        } else {
            (SessionDbStatus::Missing, None)
        };
    };
    if !meta.file_type().is_file() || meta.len() == 0 {
        return (SessionDbStatus::Corrupt, None);
    }
    let uri = session_ro_uri(path);
    let Ok(mut db) = SqliteConnection::establish(&uri) else {
        return (SessionDbStatus::Corrupt, None);
    };
    let Ok(qc) = diesel::sql_query("PRAGMA quick_check(1)")
        .get_result::<QuickCheckRow>(&mut db)
    else {
        return (SessionDbStatus::Corrupt, None);
    };
    if qc.quick_check != "ok" {
        return (SessionDbStatus::Corrupt, None);
    }
    let has_device = diesel::sql_query(
        "SELECT name AS val FROM sqlite_master WHERE type='table' AND name='device' LIMIT 1",
    )
    .load::<ProbeText>(&mut db)
    .map(|rows| !rows.is_empty())
    .unwrap_or(false);
    if !has_device {
        return (SessionDbStatus::Unpaired, None);
    }
    let Ok(rows) = diesel::sql_query("SELECT COALESCE(pn,'') AS val FROM device ORDER BY id ASC LIMIT 1")
        .load::<ProbeText>(&mut db)
    else {
        return (SessionDbStatus::Corrupt, None);
    };
    match rows.first() {
        Some(row) if !row.val.trim().is_empty() => {
            (SessionDbStatus::Paired, Some(row.val.trim().to_owned()))
        }
        _ => (SessionDbStatus::Unpaired, None),
    }
}

#[cfg(test)]
mod agy_fix_01_db_tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static DB_CTR: AtomicUsize = AtomicUsize::new(0);

    fn temp_db_path(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "zfl_probe_db_{}_{}_{}",
            tag,
            std::process::id(),
            DB_CTR.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("zfl-session.sqlite")
    }

    #[test]
    fn probe_session_db_status_covers_missing_unpaired_paired_sidecar_and_corrupt() {
        use diesel::connection::SimpleConnection;

        // Missing file -> Missing (0)
        let missing = temp_db_path("missing");
        assert_eq!(probe_session_db_status(&missing), SessionDbStatus::Missing);
        let _ = fs::remove_dir_all(missing.parent().unwrap());

        // Created empty device row -> Unpaired (2)
        let db_path = temp_db_path("states");
        let mut conn = SqliteConnection::establish(db_path.to_str().unwrap()).unwrap();
        conn.batch_execute(
            "CREATE TABLE device (id INTEGER PRIMARY KEY, pn TEXT NOT NULL);
             INSERT INTO device (id, pn) VALUES (1, '');",
        )
        .unwrap();
        assert_eq!(probe_session_db_status(&db_path), SessionDbStatus::Unpaired);

        // Populated device.pn -> Paired (1)
        conn.batch_execute("UPDATE device SET pn = '15550100999@s.whatsapp.net' WHERE id = 1;")
            .unwrap();
        drop(conn);
        assert_eq!(probe_session_db_status(&db_path), SessionDbStatus::Paired);

        // Corrupt bytes -> Corrupt (-2)
        fs::write(&db_path, b"not a valid sqlite database header!!").unwrap();
        assert_eq!(probe_session_db_status(&db_path), SessionDbStatus::Corrupt);

        // Orphaned -wal sidecar without main DB -> Corrupt (-2)
        fs::remove_file(&db_path).unwrap();
        let wal = std::path::PathBuf::from(format!("{}-wal", db_path.display()));
        fs::write(&wal, b"orphan-wal").unwrap();
        assert_eq!(probe_session_db_status(&db_path), SessionDbStatus::Corrupt);
        fs::remove_file(&wal).unwrap();
        assert_eq!(probe_session_db_status(&db_path), SessionDbStatus::Missing);

        let _ = fs::remove_dir_all(db_path.parent().unwrap());
    }

    #[test]
    fn a07_001_dialogs_skew_pagination_and_watermark() {
        let db_path = temp_db_path("dialogs-skew");
        let mut arc = FixtureArchive::create(&db_path).unwrap();
        let dominant = [0x01u8; 32];
        // 40 messages on dominant route, 10 distinct other routes, equal timestamp ties & out-of-order ts
        for i in 1..=50i64 {
            let route = if i <= 40 {
                dominant
            } else {
                [(i - 39) as u8; 32]
            };
            let msg = {
                let mut m = [0u8; 32];
                m[..8].copy_from_slice(&i.to_le_bytes());
                m
            };
            let mut nonce = [0u8; 12];
            nonce[..8].copy_from_slice(&i.to_le_bytes());
            let ts = 1_700_000_000 + (i / 2);
            arc.write_once(&nonce, &route, &msg, ts, |n| {
                let mut v = vec![1u8];
                v.extend_from_slice(n);
                v.resize(40, 0x5au8);
                Some(v)
            })
            .unwrap();
        }
        let wm = 45i64;
        // Page 1 at wm=45 should contain 6 distinct routes (dominant + 5 others), newest first
        let p1 = arc.dialogs(wm, (4_102_444_801, i64::MAX), 4).unwrap();
        assert_eq!(p1.len(), 4);
        assert_eq!(p1[0].seq, 45);
        assert_eq!(p1[1].seq, 44);
        assert_eq!(p1[2].seq, 43);
        assert_eq!(p1[3].seq, 42);
        let p2 = arc.dialogs(wm, (p1[3].timestamp, p1[3].seq), 4).unwrap();
        assert_eq!(p2.len(), 2);
        assert_eq!(p2[0].seq, 41);
        assert_eq!(p2[1].seq, 40);
        let p3 = arc.dialogs(wm, (p2[1].timestamp, p2[1].seq), 4).unwrap();
        assert!(p3.is_empty());

        drop(arc);
        let _ = fs::remove_dir_all(db_path.parent().unwrap());
    }
}
