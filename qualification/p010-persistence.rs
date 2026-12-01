// Synthetic qualification fragment for the pinned Oxidezap crate root.
// Not a shipping API. Integrate only after the P0.9 physical transport gate.
// Based on the public store contracts and file-reopen tests at
// oxidezap/whatsapp-rust c0d5bac823da23e23d0b749de947241fb5e67000 (MIT).
//
// Opaque session bytes exercise storage, NOT Signal encryption or its codec.
// No actual accounts, identifiers, secrets or production database access.
#[doc(hidden)]
async fn legacy_persistence_canary(path: &std::path::Path)
    -> Result<(), Box<dyn std::error::Error>>
{
    use crate::store::{SqliteDatabase, SqliteDatabaseConfig};
    use wacore::store::traits::{DeviceStore, ProtocolStore, SignalStore};

    // Require a new file within the caller's isolated diagnostic directory.
    std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    let url = path.to_str().ok_or("non-UTF8 fixture path")?;
    let config = || SqliteDatabaseConfig::default().with_read_pool_size(0);
    const ADDRESS: &str = "15550000001.1";
    const FIRST: &[u8] = b"synthetic-session-A";
    const SECOND: &[u8] = b"synthetic-session-B";

    eprintln!("P010 DB01 create isolated scopes");
    let (a_public, a_registration, b_public, b_registration, b_id) = {
        let db = SqliteDatabase::open(url, config()).await?;
        let a = db.provision_device(1).await?;
        let b = db.create_device().await?;
        let b_id = b.device_id();
        if b_id == 1 { return Err("duplicate device scope".into()); }
        let ad = a.load().await?.ok_or("scope A not provisioned")?;
        let bd = b.load().await?.ok_or("scope B not provisioned")?;
        if ad.identity_key.public_key == bd.identity_key.public_key {
            return Err("identities are not distinct".into());
        }
        a.put_session(ADDRESS, FIRST).await?;
        b.put_session(ADDRESS, SECOND).await?;
        a.put_identity(ADDRESS, [0xA5; 32]).await?;
        b.put_identity(ADDRESS, [0x5A; 32]).await?;
        if a.get_session(ADDRESS).await?.as_deref() != Some(FIRST)
            || b.get_session(ADDRESS).await?.as_deref() != Some(SECOND)
            || a.load_identity(ADDRESS).await? != Some([0xA5; 32])
            || b.load_identity(ADDRESS).await? != Some([0x5A; 32])
        {
            return Err("scope isolation failed before close".into());
        }
        eprintln!("P010 DB02 scope isolation PASS");
        (ad.identity_key.public_key, ad.registration_id,
         bd.identity_key.public_key, bd.registration_id, b_id)
        // All database and scoped handles go out of scope here.
    };

    eprintln!("P010 DB03 reopen database");
    let db = SqliteDatabase::open(url, config()).await?;
    let a = db.store(1);
    let b = db.store(b_id);
    let ad = a.load().await?.ok_or("scope A missing after reopen")?;
    let bd = b.load().await?.ok_or("scope B missing after reopen")?;
    if ad.identity_key.public_key != a_public || ad.registration_id != a_registration
        || bd.identity_key.public_key != b_public || bd.registration_id != b_registration
    {
        return Err("device identity changed after reopen".into());
    }
    if a.get_session(ADDRESS).await?.as_deref() != Some(FIRST)
        || b.get_session(ADDRESS).await?.as_deref() != Some(SECOND)
        || a.load_identity(ADDRESS).await? != Some([0xA5; 32])
        || b.load_identity(ADDRESS).await? != Some([0x5A; 32])
        || db.list_devices().await?.len() != 2
    {
        return Err("persistent state changed after reopen".into());
    }
    eprintln!("P010 DB04 identity and opaque session reopen PASS");
    // The existing canary owns fixture cleanup; do not delete arbitrary paths.
    Ok(())
}
