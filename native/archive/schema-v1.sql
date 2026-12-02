-- P5.6 offline archive schema candidate.
-- Pagination inspired by crmne/zapfast src/archive.rs::messages,
-- MIT, c50a0d511930b4b56630b4deaa77449f8dc46d4c.
-- Tokens and sealed payload must be supplied by a future qualified
-- cryptographic adapter. This SQL does NOT provide encryption itself.
-- Separate database; never run against the Oxidezap session database.
PRAGMA foreign_keys=ON;
BEGIN IMMEDIATE;
CREATE TABLE IF NOT EXISTS zfl_archive_v1 (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    route_token BLOB NOT NULL CHECK(typeof(route_token)='blob' AND length(route_token)=32),
    message_token BLOB NOT NULL CHECK(typeof(message_token)='blob' AND length(message_token)=32),
    timestamp INTEGER NOT NULL CHECK(typeof(timestamp)='integer' AND timestamp BETWEEN 1 AND 4102444800),
    sealed BLOB NOT NULL CHECK(typeof(sealed)='blob' AND length(sealed) BETWEEN 29 AND 32768),
    UNIQUE(route_token,message_token)
);
CREATE INDEX IF NOT EXISTS zfl_archive_page_v1
    ON zfl_archive_v1(route_token,timestamp DESC,seq DESC);
PRAGMA user_version=1;
COMMIT;
