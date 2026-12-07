"""Contract for turning parallel job intervals into workflow timing evidence."""

import unittest

from ci_timings import Run, RunRef


class HostedTimings(unittest.TestCase):
    def test_a_short_late_job_can_determine_workflow_wall_time(self) -> None:
        """Guards: A late short job can finish last while a parallel job uses more runner time.
        Kind: measurement
        Not a type: A Finished interval admits ordered timestamps. The host's actual
          scheduling, overlaps and skipped-job observations determine the workflow time.
        State: One in-memory GitHub response and no hosted jobs or network effects.
        Concurrency: The observation belongs to this test and no state is shared.
        """

        def job(name: str, start: str, end: str) -> dict:
            return {
                "name": name,
                "conclusion": "success",
                "steps": [],
                "startedAt": f"2026-12-05T12:{start}Z",
                "completedAt": f"2026-12-05T12:{end}Z",
            }

        run = Run.read(
            RunRef(42, 1),
            {
                "databaseId": 42,
                "attempt": 1,
                "status": "completed",
                "workflowDatabaseId": 1,
                "workflowName": "CI",
                "event": "push",
                "headBranch": "candidate/fixture",
                "headSha": "f" * 40,
                "conclusion": "success",
                "url": "https://example.com/42",
                "startedAt": "2026-12-05T12:00:00Z",
                "jobs": [
                    job("Compile", "00:00", "04:00"),
                    job("Gate", "04:00", "04:10"),
                    job("Parallel checks", "00:00", "03:00"),
                    {"conclusion": "skipped"},
                ],
            },
        )

        self.assertEqual(run.last_job.name, "Gate")
        self.assertEqual(run.wall.seconds, 250)
        self.assertEqual(sum(item.elapsed.seconds for item in run.jobs), 430)
