-- New archive laboratory schema extension only; not a migration.
-- Application supplies a 32-byte random ID and a 32-byte account-bound MAC.
-- Execute together with the identity INSERT inside an explicit transaction.
CREATE TABLE zfl_identity_v1 (
    slot INTEGER PRIMARY KEY CHECK(slot=1),
    format INTEGER NOT NULL CHECK(typeof(format)='integer' AND format=2),
    archive_id BLOB NOT NULL CHECK(typeof(archive_id)='blob' AND length(archive_id)=32),
    tag BLOB NOT NULL CHECK(typeof(tag)='blob' AND length(tag)=32)
);
CREATE TRIGGER zfl_identity_no_replace_v1
BEFORE INSERT ON zfl_identity_v1 WHEN EXISTS(SELECT 1 FROM zfl_identity_v1)
BEGIN SELECT RAISE(ABORT,'identity already exists'); END;
CREATE TRIGGER zfl_identity_no_update_v1
BEFORE UPDATE ON zfl_identity_v1
BEGIN SELECT RAISE(ABORT,'identity is immutable'); END;
CREATE TRIGGER zfl_identity_no_delete_v1
BEFORE DELETE ON zfl_identity_v1
BEGIN SELECT RAISE(ABORT,'identity is immutable'); END;
PRAGMA user_version=2;
