-- Preproduction nonce reservation contract for one archive encryption key.
-- A successful reservation MUST COMMIT before encryption is attempted.
-- Never delete reservations, even on message deletion or failed encryption.
-- The caller uses SecRandomCopyBytes to generate a 12-byte candidate.
-- On conflict, discard the candidate without encrypting.
-- Limit is provisional: rotate the archive/key before exhaustion.
-- Database rollback/restore requires a new key; this is not rollback protection.
BEGIN IMMEDIATE;
CREATE TABLE IF NOT EXISTS zfl_nonce_v1 (
    slot INTEGER PRIMARY KEY AUTOINCREMENT CHECK(slot BETWEEN 1 AND 1048576),
    nonce BLOB NOT NULL UNIQUE CHECK(typeof(nonce)='blob' AND length(nonce)=12)
);
CREATE TRIGGER IF NOT EXISTS zfl_nonce_no_delete_v1
BEFORE DELETE ON zfl_nonce_v1 BEGIN
    SELECT RAISE(ABORT,'nonce reservation is immutable');
END;
CREATE TRIGGER IF NOT EXISTS zfl_nonce_no_update_v1
BEFORE UPDATE ON zfl_nonce_v1 BEGIN
    SELECT RAISE(ABORT,'nonce reservation is immutable');
END;
COMMIT;
