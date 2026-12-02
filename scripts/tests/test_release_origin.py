"""Run the release trust gate against real local Git histories and remotes."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "check-release-origin.mjs"


class ReleaseOriginTests(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.addCleanup(self.work.cleanup)
        self.root = Path(self.work.name) / "checkout"
        self.root.mkdir()
        self.remote = Path(self.work.name) / "origin.git"
        self.git("init", "--bare", str(self.remote))
        self.git("init", "-b", "main")
        self.git("config", "user.email", "fixture@example.invalid")
        self.git("config", "user.name", "Release Fixture")
        (self.root / "package.json").write_text(json.dumps({"version": "1.2.3"}))
        self.git("add", "package.json")
        self.git("commit", "-m", "main fixture")
        self.main = self.git("rev-parse", "HEAD")
        self.git("tag", "v1.2.3")
        self.git("remote", "add", "origin", str(self.remote))
        self.git("push", "origin", "main", "refs/tags/v1.2.3")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root,
                                       stderr=subprocess.DEVNULL, text=True).strip()

    def gate(self, ref="refs/heads/main", repository="JasperPengC/pp-clash", sha=None, event="workflow_dispatch"):
        env = dict(os.environ, GITHUB_REPOSITORY=repository, GITHUB_REF=ref,
                   GITHUB_SHA=sha or self.git("rev-parse", "HEAD"), GITHUB_EVENT_NAME=event)
        return subprocess.run(["node", str(SCRIPT)], cwd=self.root, env=env,
                              capture_output=True, text=True)

    def test_accepts_original_repository_main_and_matching_version_tag(self):
        for ref, event in [("refs/heads/main", "workflow_dispatch"),
                           ("refs/tags/v1.2.3", "workflow_dispatch"),
                           ("refs/tags/v1.2.3", "push")]:
            with self.subTest(ref=ref, event=event):
                result = self.gate(ref=ref, event=event)
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_rejects_a_fork_before_any_git_fetch(self):
        self.git("remote", "remove", "origin")
        result = self.gate(repository="someone/pp-clash")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("repository", result.stderr)
        self.assertNotIn("not appear to be a git repository", result.stderr)

    def test_rejects_feature_branch_wrong_tag_and_unapproved_events(self):
        for ref, event in [("refs/heads/feature", "workflow_dispatch"),
                           ("refs/tags/v1.2.2", "workflow_dispatch"),
                           ("refs/heads/main", "push"),
                           ("refs/heads/main", "pull_request_target")]:
            with self.subTest(ref=ref, event=event):
                result = self.gate(ref=ref, event=event)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("release origin", result.stderr)

    def test_rejects_a_matching_tag_that_is_not_in_origin_main_history(self):
        self.git("checkout", "--orphan", "untrusted")
        self.git("commit", "--allow-empty", "-m", "unrelated history")
        self.git("tag", "-f", "v1.2.3")
        result = self.gate(ref="refs/tags/v1.2.3")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("origin/main", result.stderr)

    def test_fetches_main_instead_of_trusting_a_stale_local_tracking_ref(self):
        self.git("checkout", "-b", "untrusted")
        (self.root / "untrusted.txt").write_text("not in remote main")
        self.git("add", ".")
        self.git("commit", "-m", "untrusted commit")
        self.git("tag", "-f", "v1.2.3")
        self.git("update-ref", "refs/remotes/origin/main", self.git("rev-parse", "HEAD"))
        result = self.gate(ref="refs/tags/v1.2.3")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("origin/main", result.stderr)

    def test_rejects_sha_or_checkout_that_does_not_match_the_requested_ref(self):
        result = self.gate(sha="0" * 40)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("commit", result.stderr)


if __name__ == "__main__":
    unittest.main()
