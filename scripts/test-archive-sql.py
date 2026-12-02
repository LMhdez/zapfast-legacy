#!/usr/bin/env python3
"""Offline SQL contract; synthetic opaque bytes only, no crypto claims."""
import sqlite3
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "native" / "archive"
SCHEMA = (ROOT / "schema-v1.sql").read_text()
PAGE = (ROOT / "page-v1.sql").read_text()
MAX_PAGE = 32
MAX_SEQ = 2**63 - 1
ROUTE_A, ROUTE_B = b"a"*32, b"b"*32
SEALED = b"x"*64

class Archive:
    """Reference SQL semantics, not an app API or encrypted implementation."""
    def __init__(self):
        self.db = sqlite3.connect(":memory:")
        self.db.executescript(SCHEMA)

    def put(self, route, token, ts, sealed=SEALED):
        with self.db:
            old = self.db.execute(
                "SELECT seq,timestamp,sealed FROM zfl_archive_v1 WHERE route_token=? AND message_token=?",
                (route,token)).fetchone()
            if old:
                if old[1:] != (ts,sealed):
                    raise ValueError("conflicting duplicate")
                return old[0]
            return self.db.execute(
                "INSERT INTO zfl_archive_v1(route_token,message_token,timestamp,sealed) VALUES(?,?,?,?)",
                (route,token,ts,sealed)).lastrowid

    def first(self, route, limit):
        watermark = self.db.execute("SELECT COALESCE(MAX(seq),0) FROM zfl_archive_v1").fetchone()[0]
        return self.page(route, watermark, (4102444801, MAX_SEQ), limit), watermark

    def page(self, route, watermark, before, limit):
        if not isinstance(route,bytes) or len(route)!=32 or type(limit)!=int or not 1<=limit<=MAX_PAGE:
            raise ValueError("invalid page")
        if type(watermark)!=int or not 0<=watermark<=MAX_SEQ:
            raise ValueError("invalid watermark")
        if len(before)!=2 or any(type(v)!=int for v in before):
            raise ValueError("invalid cursor")
        return self.db.execute(PAGE,dict(route=route,watermark=watermark,
            before_timestamp=before[0],before_seq=before[1],limit=limit)).fetchall()

class ArchiveTests(unittest.TestCase):
    def setUp(self):
        self.a=Archive()
    def tearDown(self):
        self.a.db.close()
    def put(self, n, ts=100, route=ROUTE_A):
        return self.a.put(route,n.to_bytes(32,"big"),ts)
    def test_scoped_identity(self):
        a=self.put(1)
        self.assertEqual(self.put(1),a)
        self.assertNotEqual(self.put(1,route=ROUTE_B),a)
        with self.assertRaises(ValueError):
            self.put(1,ts=101)
        self.assertEqual(self.a.first(ROUTE_A,32)[0][0][0],a)
    def test_equal_timestamp_keyset_and_insert_watermark(self):
        ids=[self.put(i) for i in range(70)]
        first,w=self.a.first(ROUTE_A,32)
        self.assertEqual([x[0] for x in first],ids[::-1][:32])
        self.put(100,ts=99)
        self.put(101,ts=101)
        self.put(102,ts=100)
        self.put(103,route=ROUTE_B)
        seen=list(first)
        while first:
            first=self.a.page(ROUTE_A,w,(first[-1][1],first[-1][0]),32)
            seen.extend(first)
        self.assertEqual([x[0] for x in seen],ids[::-1])
        self.assertEqual(len(self.a.first(ROUTE_B,32)[0]),1)
    def test_limits_and_types(self):
        for invalid in [0,33,-1,True,"32"]:
            with self.assertRaises(ValueError):
                self.a.first(ROUTE_A,invalid)
        for route,token,ts,sealed in [(b"",b"t"*32,100,SEALED),
            (ROUTE_A,b"x",100,SEALED),(ROUTE_A,b"t"*32,0,SEALED),
            (ROUTE_A,b"t"*32,100,b""),(ROUTE_A,b"t"*32,100,b"x"*32769),
            (ROUTE_A,b"t"*32,100,"not bytes")]:
            with self.assertRaises(sqlite3.IntegrityError):
                self.a.put(route,token,ts,sealed)
    def test_deleted_anchor_and_no_sequence_reuse(self):
        ids=[self.put(i) for i in range(3)]
        first,w=self.a.first(ROUTE_A,1)
        self.a.db.execute("DELETE FROM zfl_archive_v1 WHERE seq=?",(ids[-1],))
        self.a.db.commit()
        self.assertGreater(self.put(4),w)
        rest=self.a.page(ROUTE_A,w,(first[0][1],first[0][0]),32)
        self.assertEqual([r[0] for r in rest],ids[:2][::-1])
    def test_indexed_page(self):
        plan=self.a.db.execute("EXPLAIN QUERY PLAN "+PAGE,
            dict(route=ROUTE_A,watermark=MAX_SEQ,before_timestamp=4102444801,
                 before_seq=MAX_SEQ,limit=32)).fetchall()
        self.assertTrue(any("zfl_archive_page_v1" in p[3] for p in plan),plan)
        self.assertFalse(any("TEMP B-TREE" in p[3] for p in plan),plan)

class NonceLedgerTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.path=Path(self.temp.name)/"fixture.sqlite"
        self.db=self.connect()
        self.db.executescript((ROOT/"nonce-ledger-v1.sql").read_text())

    def connect(self):
        db=sqlite3.connect(self.path)
        db.execute("PRAGMA recursive_triggers=ON")
        db.execute("PRAGMA synchronous=FULL")
        return db

    def tearDown(self):
        self.db.close()
        self.temp.cleanup()

    def reserve(self, nonce):
        with self.db:
            self.db.execute("INSERT INTO zfl_nonce_v1(nonce) VALUES(?)",(nonce,))

    def test_committed_reservation_survives_reopen(self):
        self.reserve(b"a"*12)
        self.db.close()
        self.db=self.connect()
        with self.assertRaises(sqlite3.IntegrityError):
            self.reserve(b"a"*12)
        self.reserve(b"b"*12)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM zfl_nonce_v1").fetchone()[0],2)

    def test_reservation_immutable(self):
        self.reserve(b"a"*12)
        for sql in ["DELETE FROM zfl_nonce_v1",
                    "UPDATE zfl_nonce_v1 SET nonce=zeroblob(12)",
                    "INSERT OR REPLACE INTO zfl_nonce_v1(nonce) VALUES(x'616161616161616161616161')"]:
            with self.assertRaises(sqlite3.IntegrityError):
                with self.db:
                    self.db.execute(sql)

    def test_invalid_length_and_exhaustion(self):
        for candidate in [b"",b"x"*11,b"x"*13,"a"*12]:
            with self.assertRaises(sqlite3.IntegrityError):
                self.reserve(candidate)
        self.reserve(b"a"*12)
        # Fixture only: move sequence to the configured usage ceiling without
        # materializing a million rows.
        with self.db:
            self.db.execute("UPDATE sqlite_sequence SET seq=1048576 WHERE name='zfl_nonce_v1'")
        with self.assertRaises(sqlite3.IntegrityError):
            self.reserve(b"b"*12)

if __name__=="__main__":
    unittest.main(verbosity=2)
