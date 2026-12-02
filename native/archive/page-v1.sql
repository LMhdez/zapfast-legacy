-- Keyset page, newest first. Bind parameters; never interpolate values.
-- Snapshot watermark is MAX(seq) from the first page transaction.
SELECT seq, timestamp, message_token, sealed
FROM zfl_archive_v1
WHERE route_token = :route
  AND seq <= :watermark
  AND (timestamp, seq) < (:before_timestamp, :before_seq)
ORDER BY timestamp DESC, seq DESC
LIMIT :limit;
