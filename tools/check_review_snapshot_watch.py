"""Bounded review-controller checks; no simulation documents or processes."""
import json
from pathlib import Path
import tempfile
import unittest

from review_snapshot_watch import bounded, digest, signature, verify_preparation, write_new


class ReviewControllerChecks(unittest.TestCase):
    def test_pinned_review_and_failure_evidence_cannot_change(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = ['original-reviewer.py', 'review_acceptance.py',
                     'test_review_graphs.py', 'original-failure.json']
            for name in files:
                (root / name).write_text(name)
            prep = {
                'original_source_sha256': digest(root / files[0]),
                'fixed_source_sha256': digest(root / files[1]),
                'test_source_sha256': digest(root / files[2]),
                'preserved': {str(root / files[3]): digest(root / files[3])},
            }
            registry = root / 'preparation.json'
            write_new(registry, prep)
            expected = digest(registry)
            self.assertEqual(verify_preparation(root, expected), prep)
            for name in files + ['preparation.json']:
                with self.subTest(name=name):
                    path = root / name
                    original = path.read_bytes()
                    path.write_bytes(original + b'changed')
                    with self.assertRaises(AssertionError):
                        verify_preparation(root, expected)
                    path.write_bytes(original)

    def test_completed_cases_and_terminal_status_trigger_review(self):
        states = {'pairs': {'status': 'running', 'cases': [
            {'name': 'annual', 'status': 'running', 'seconds': 3}]}}
        original = signature(states)
        states['pairs']['cases'][0]['seconds'] = 100
        self.assertEqual(signature(states), original)
        states['pairs']['cases'][0]['status'] = 'completed'
        completed = signature(states)
        self.assertNotEqual(completed, original)
        states['pairs']['status'] = 'completed'
        self.assertNotEqual(signature(states), completed)

    def test_snapshot_metadata_cannot_be_overwritten(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'receipt.json'
            write_new(path, {'status': 'failed'})
            with self.assertRaises(FileExistsError):
                write_new(path, {'status': 'passed'})
            self.assertEqual(bounded(path)[1], {'status': 'failed'})


if __name__ == '__main__':
    unittest.main()
