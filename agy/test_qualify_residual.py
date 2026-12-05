"""A missing, skipped or failing unittest must fail qualification."""
import io
import unittest

from qualify_residual import qualified


class Fixture(unittest.TestCase):
    def control_ok(self):
        self.assertTrue(True)

    def control_fail(self):
        self.fail("intentional fixture failure")

    @unittest.skip("intentional fixture skip")
    def control_skip(self):
        pass


class QualificationPolicy(unittest.TestCase):
    def test_fails_missing_skipped_or_failed(self):
        good = Fixture("control_ok")
        self.assertEqual(qualified(unittest.TestSuite([good]), (good.id(),), io.StringIO()), [good.id()])
        for name in ("control_fail", "control_skip"):
            fixture = Fixture(name)
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "did not pass exactly once"):
                qualified(unittest.TestSuite([fixture]), (fixture.id(),), io.StringIO())
        for suite, required in (([], (good.id(),)), ([good, good], (good.id(),)), ([], ())):
            with self.subTest(count=len(suite), required=required), self.assertRaises(ValueError):
                qualified(unittest.TestSuite(suite), required, io.StringIO())
