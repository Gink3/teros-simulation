"""Comparison gates verify semantic state and compressed evidence independently."""
import base64
import gzip
import hashlib
import json
import unittest
from compare_worlds import normalize
from compare_reference import differences


def block(rows, level):
    raw = json.dumps(rows, separators=(",", ":")).encode()
    packed = base64.b64encode(gzip.compress(raw, compresslevel=level, mtime=0)).decode()
    return {"count": len(rows), "bytes": len(raw), "sha256": hashlib.sha256(raw).hexdigest(),
            "payload_sha256": hashlib.sha256(packed.encode()).hexdigest(), "payload": packed}


class ComparisonChecks(unittest.TestCase):
    def test_compression_variations_preserve_the_same_evidence(self):
        rows = [{"person": "Pax", "food": 4}]
        first = block(rows, 0)
        second = block(rows, 9)
        second["bytes"] = float(second["bytes"])
        self.assertEqual(normalize(first), normalize(second))

    def test_corrupt_compressed_evidence_is_rejected(self):
        original = block([{"id": 1}], 6)
        for key, bad in [("payload", "bad"), ("sha256", "0" * 64), ("bytes", 1), ("count", 2)]:
            changed = dict(original)
            changed[key] = bad
            with self.subTest(key=key), self.assertRaises(ValueError):
                normalize(changed)

    def test_numeric_compatibility_does_not_confuse_boolean_types(self):
        self.assertEqual(list(differences(1, 1.0)), [])
        self.assertTrue(list(differences(True, 1)))
        self.assertTrue(list(differences(False, 0)))


if __name__ == "__main__":
    unittest.main(verbosity=2)
