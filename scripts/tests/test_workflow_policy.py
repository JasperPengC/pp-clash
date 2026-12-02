"""Mutate parsed workflows and run the production policy checker."""
import copy
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts/check-workflow-policy.mjs"
SHA = "a" * 40


class WorkflowPolicyTests(unittest.TestCase):
    def fixture(self):
        return {"name": "Fixture", "on": {"workflow_dispatch": None},
                "permissions": {"contents": "read"}, "jobs": {"check": {
                    "runs-on": "ubuntu-22.04", "timeout-minutes": 10,
                    "steps": [{"uses": f"actions/checkout@{SHA}",
                               "with": {"persist-credentials": False}},
                              {"run": "echo safe"}]}}}

    def check(self, workflows):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            for name, workflow in workflows.items():
                (directory / name).write_text(json.dumps(workflow))
            return subprocess.run(["node", str(SCRIPT), "--directory", str(directory)],
                                  cwd=ROOT, capture_output=True, text=True)

    def test_accepts_read_only_manually_invoked_pinned_workflow(self):
        result = self.check({"fixture.yml": self.fixture()})
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_rejects_floating_actions_at_both_job_and_step_boundaries(self):
        for location, ref in [("step", "v4"), ("step", "main"), ("step", "a" * 39),
                              ("job", "owner/repo/.github/workflows/reuse.yml@v1")]:
            with self.subTest(location=location, ref=ref):
                workflow = self.fixture()
                if location == "step":
                    workflow["jobs"]["check"]["steps"][0]["uses"] = f"actions/checkout@{ref}"
                else:
                    workflow["jobs"]["check"] = {"uses": ref}
                result = self.check({"fixture.yml": workflow})
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("full commit SHA", result.stderr)

    def test_rejects_dangerous_events_and_branch_pushes(self):
        for event in [{"pull_request_target": None}, {"workflow_run": None},
                      {"push": {"branches": ["main"]}}, {"schedule": [{"cron": "* * * * *"}]},
                      {"push": {"tags": ["*"]}}]:
            with self.subTest(event=event):
                workflow = self.fixture()
                workflow["on"] = event
                result = self.check({"release.yml": workflow})
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("event", result.stderr)

    def test_rejects_privilege_escalation_and_missing_timeouts(self):
        changes = [("default write", lambda w: w.update(permissions={"contents": "write"})),
                   ("all write", lambda w: w.update(permissions="write-all")),
                   ("build write", lambda w: w["jobs"]["check"].update(permissions={"contents": "write"})),
                   ("other write", lambda w: w["jobs"]["check"].update(permissions={"issues": "write"})),
                   ("timeout", lambda w: w["jobs"]["check"].pop("timeout-minutes")),
                   ("credentials", lambda w: w["jobs"]["check"]["steps"][0]["with"].clear())]
        for label, change in changes:
            with self.subTest(label=label):
                workflow = self.fixture()
                change(workflow)
                result = self.check({"fixture.yml": workflow})
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("workflow policy", result.stderr)

    def test_checks_reusable_workflow_runner_timeout_recursively(self):
        caller = self.fixture()
        caller["jobs"]["check"] = {"uses": "./.github/workflows/reuse.yml"}
        callee = self.fixture()
        callee["on"] = {"workflow_call": None}
        result = self.check({"fixture.yml": caller, "reuse.yml": callee})
        self.assertEqual(result.returncode, 0, result.stderr)
        del callee["jobs"]["check"]["timeout-minutes"]
        result = self.check({"fixture.yml": caller, "reuse.yml": callee})
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("timeout", result.stderr)

    def test_repository_workflows_and_security_mutations(self):
        parsed = subprocess.check_output(["node", "--input-type=module", "-e",
            "import fs from 'node:fs';import yaml from 'js-yaml';const p='.github/workflows/';"
            "console.log(JSON.stringify(Object.fromEntries(fs.readdirSync(p).filter(f=>f.endsWith('.yml'))"
            ".map(f=>[f,yaml.load(fs.readFileSync(p+f,'utf8'))]))));"], cwd=ROOT, text=True)
        workflows = json.loads(parsed)
        result = self.check(workflows)
        self.assertEqual(result.returncode, 0, result.stderr)
        for label, change in [
            ("manual application release", lambda w: w["release.yml"]["on"].update(workflow_dispatch=None)),
            ("reusable application release", lambda w: w["release.yml"]["on"].update(workflow_call=None)),
            ("tag trigger removed", lambda w: w["release.yml"]["on"].pop("push")),
            ("publish without tag push guard", lambda w: w["release.yml"]["jobs"]["publish"].update(
                {"if": "startsWith(github.ref, 'refs/tags/v')"})),
            ("release fork", lambda w: w["release.yml"]["jobs"]["preflight"].pop("if", None)),
            ("release shallow", lambda w: w["release.yml"]["jobs"]["preflight"]["steps"][0]["with"].pop("fetch-depth", None)),
            ("release bypass", lambda w: w["release.yml"]["jobs"]["publish"].pop("needs", None)),
            ("early signing", lambda w: w["release.yml"]["jobs"]["desktop"].update(env={"KEY": "${{ secrets.ANDROID_KEYSTORE_BASE64 }}"})),
            ("source missing", lambda w: w["release.yml"]["jobs"].pop("source", None)),
            ("source commit omitted", lambda w: next(step for step in w["release.yml"]["jobs"]["verify-artifacts"]["steps"] if step.get("name") == "Verify complete matching package set").update(run=next(step for step in w["release.yml"]["jobs"]["verify-artifacts"]["steps"] if step.get("name") == "Verify complete matching package set")["run"].replace('--source-commit "$GITHUB_SHA"', ''))),
            ("signing global", lambda w: w["android.yml"]["jobs"]["build"]["env"].update(PPCLASH_ANDROID_STORE_PASSWORD="${{ secrets.ANDROID_STORE_PASSWORD }}")),
            ("runtime fork", lambda w: w["android-runtime.yml"]["jobs"]["publish"].pop("if", None)),
            ("android bypass", lambda w: w["android.yml"]["jobs"]["build"].pop("needs", None)),
            ("debug credentials", lambda w: next(step for step in w["android.yml"]["jobs"]["build"]["steps"] if step.get("name") == "Build and verify Android artifacts")["env"].update(PPCLASH_ANDROID_STORE_PASSWORD="${{ secrets.ANDROID_STORE_PASSWORD }}")),
            ("unconditional signing", lambda w: next(step for step in w["android.yml"]["jobs"]["build"]["steps"] if step.get("name") == "Prepare and verify release signing").pop("if", None)),
            ("preparation with keys", lambda w: next(step for step in w["android.yml"]["jobs"]["build"]["steps"] if step.get("name") == "Build and verify Android artifacts").update(run='bash scripts/build-android.sh "$BUILD_MODE"')),
        ]:
            with self.subTest(label=label):
                mutated = copy.deepcopy(workflows)
                change(mutated)
                result = self.check(mutated)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("workflow policy", result.stderr)


if __name__ == "__main__":
    unittest.main()
