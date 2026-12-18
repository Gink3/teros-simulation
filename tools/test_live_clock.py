"""Live clock boundaries and worker lifecycle, without running unrelated worlds."""
import unittest
from unittest.mock import Mock, patch
import campaign
from live_worker import Worker


class LiveClockTest(unittest.TestCase):
    def test_action_time_and_restart(self):
        self.assertEqual(campaign.advance_clock({}, 28800, 28800), (0, 0))
        days, seconds = campaign.advance_clock({}, 32400, 28800)
        self.assertEqual((days, seconds), (0, 3600))
        prior = {"slot":"first", "clock":32400, "remainder":seconds}
        self.assertEqual(campaign.advance_clock(prior, 32400, 28800), (0, 3600))
        self.assertEqual(campaign.advance_clock(prior, 115199, 28800), (0, 86399))
        self.assertEqual(campaign.advance_clock(prior, 115200, 28800), (1, 0))
        self.assertEqual(campaign.advance_clock(prior, 28800+86400*9+6, 28800), (9, 6))
        with self.assertRaises(ValueError):
            campaign.advance_clock(prior, 0, 28800)

    @patch("live_worker.subprocess.Popen")
    def test_sleep_and_restart(self, popen):
        first, second = Mock(), Mock()
        first.stdout.readline.return_value = '{"ok":true,"day":6}\n'
        second.stdout.readline.return_value = '{"ok":true,"day":7}\n'
        first.poll.side_effect = [None, 1]
        popen.side_effect = [first, second]
        worker = Worker("engine")
        self.assertFalse(popen.called)
        for day in (6, 6, 7):
            self.assertEqual(worker.request(generation="current")["day"],day)
        self.assertEqual(popen.call_count, 2)
        first.stdin.close.assert_called_once()
        worker.close()
        second.stdin.close.assert_called_once()


if __name__ == "__main__":
    unittest.main()
