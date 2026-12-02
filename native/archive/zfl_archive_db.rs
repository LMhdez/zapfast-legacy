//! Offline archive qualification adapter inside pinned sqlite-storage.
use diesel::{Connection, OptionalExtension, QueryableByName, RunQueryDsl};
use diesel::connection::SimpleConnection;
use diesel::sqlite::SqliteConnection;
use diesel::sql_types::{BigInt,Binary};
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
struct Count {
    #[diesel(sql_type=BigInt)]
    n:i64,
}
pub struct FixtureArchive {db:SqliteConnection}
impl FixtureArchive {
    // Synthetic UI fixture only: never opens a file or session database.
    pub fn memory_fixture()->Result<Self,()>{
        let mut db=SqliteConnection::establish(":memory:").map_err(|_|())?;
        db.batch_execute("PRAGMA recursive_triggers=ON; PRAGMA foreign_keys=ON; PRAGMA cache_size=-512;").map_err(|_|())?;
        db.batch_execute(include_str!("zfl-schema-v1.sql")).map_err(|_|())?;
        db.batch_execute(include_str!("zfl-nonce-v1.sql")).map_err(|_|())?;
        Ok(Self{db})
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
        Ok(Self{db})
    }
    pub fn lookup(&mut self,route:&[u8;32],message:&[u8;32])->Result<Option<ArchiveRow>,()>{
        diesel::sql_query("SELECT timestamp,sealed FROM zfl_archive_v1 WHERE route_token=? AND message_token=? AND length(sealed) BETWEEN 29 AND 32768")
            .bind::<Binary,_>(route.as_slice()).bind::<Binary,_>(message.as_slice())
            .get_result::<ArchiveRow>(&mut self.db).optional().map_err(|_|())
    }
    // Own connection; no outer transaction. Commit before encrypting.
    pub fn reserve(&mut self,nonce:&[u8;12])->Result<(),()>{
        let n=diesel::sql_query("INSERT INTO zfl_nonce_v1(nonce) VALUES(?)")
            .bind::<Binary,_>(nonce.as_slice()).execute(&mut self.db).map_err(|_|())?;
        if n!=1{return Err(());} Ok(())
    }
    pub fn insert(&mut self,route:&[u8;32],message:&[u8;32],timestamp:i64,sealed:&[u8])->Result<(),()>{
        if sealed.len()<29||sealed.len()>32768||sealed[0]!=1{return Err(());}
        let n=diesel::sql_query("INSERT INTO zfl_archive_v1(route_token,message_token,timestamp,sealed) SELECT ?,?,?,? WHERE EXISTS(SELECT 1 FROM zfl_nonce_v1 WHERE nonce=?)")
            .bind::<Binary,_>(route.as_slice()).bind::<Binary,_>(message.as_slice())
            .bind::<BigInt,_>(timestamp).bind::<Binary,_>(sealed)
            .bind::<Binary,_>(&sealed[1..13]).execute(&mut self.db).map_err(|_|())?;
        if n!=1{return Err(());} Ok(())
    }
    pub fn watermark(&mut self)->Result<i64,()>{
        diesel::sql_query("SELECT COALESCE(MAX(seq),0) AS n FROM zfl_archive_v1")
            .get_result::<Count>(&mut self.db).map(|row|row.n).map_err(|_|())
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
    // Synthetic fault only. Never used against an application archive.
    pub fn corrupt_page_fixture(&mut self,seq:i64)->Result<(),()>{
        let n=diesel::sql_query("UPDATE zfl_archive_v1 SET sealed=zeroblob(length(sealed)) WHERE seq=?")
            .bind::<BigInt,_>(seq).execute(&mut self.db).map_err(|_|())?;
        if n!=1{return Err(());} Ok(())
    }
    pub fn counts(&mut self)->Result<(i64,i64),()>{
        let rows=diesel::sql_query("SELECT COUNT(*) AS n FROM zfl_archive_v1").get_result::<Count>(&mut self.db).map_err(|_|())?;
        let nonces=diesel::sql_query("SELECT COUNT(*) AS n FROM zfl_nonce_v1").get_result::<Count>(&mut self.db).map_err(|_|())?;
        Ok((rows.n,nonces.n))
    }
    pub fn fail_insert_fixture(&mut self,enabled:bool)->Result<(),()>{
        let sql=if enabled {"CREATE TEMP TRIGGER zfl_fixture_fail BEFORE INSERT ON zfl_archive_v1 BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;"}else{"DROP TRIGGER temp.zfl_fixture_fail;"};
        self.db.batch_execute(sql).map_err(|_|())
    }
}
