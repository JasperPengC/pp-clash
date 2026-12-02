"""The remote-policy tool must remain a review/audit tool, never an apply tool."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts/check-github-release-policy.mjs"


class GitHubReleasePolicyTests(unittest.TestCase):
    def run_tool(self, *args, env=None):
        return subprocess.run(["node", str(SCRIPT), *args], cwd=ROOT, env=env,
                              capture_output=True, text=True)

    def test_default_prints_reviewable_operations_without_contacting_github(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            marker = root / "called"
            gh = root / "gh"
            gh.write_text(f"#!/bin/sh\n: > '{marker}'\nexit 98\n")
            gh.chmod(0o755)
            result = self.run_tool(env=dict(os.environ, PATH=f"{tmp}:{os.environ['PATH']}"))
            self.assertEqual(result.returncode, 0, result.stderr)
            plan = json.loads(result.stdout)
            self.assertEqual(plan["mode"], "dry-run")
            self.assertFalse(plan["applied"])
            self.assertFalse(marker.exists())
            self.assertTrue(any(op["path"].endswith("/environments/release") for op in plan["operations"]))
            self.assertTrue(any(op["body"].get("target") == "tag" for op in plan["operations"]))
            self.assertTrue(any(op["method"] == "PUT" and op["path"].endswith("/private-vulnerability-reporting") for op in plan["operations"]))

    def test_apply_is_refused_even_if_explicitly_requested(self):
        result = self.run_tool("--apply")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("does not apply", result.stderr)

    def test_offline_audit_reports_missing_server_controls(self):
        with tempfile.TemporaryDirectory() as tmp:
            snapshot = Path(tmp) / "snapshot.json"
            snapshot.write_text(json.dumps({
                "rulesets": [], "environment": None, "deploymentPolicies": [],
                "actions": {"enabled": True, "allowed_actions": "all", "sha_pinning_required": False},
                "workflowPermissions": {"default_workflow_permissions": "read", "can_approve_pull_request_reviews": False},
                "selectedActions": None,
                "privateVulnerabilityReporting": {"enabled": False},
            }))
            result = self.run_tool("--snapshot", str(snapshot))
            self.assertNotEqual(result.returncode, 0, result.stderr)
            audit = json.loads(result.stdout)
            self.assertFalse(audit["applied"])
            self.assertIn("actions", audit["drift"])
            self.assertIn("release environment", audit["drift"])
            self.assertIn("main", audit["drift"])
            self.assertNotIn("workflow permissions", audit["drift"])
            self.assertIn("private vulnerability reporting", audit["drift"])

    def test_unavailable_environment_or_selected_policy_is_not_reported_as_404_absence(self):
        with tempfile.TemporaryDirectory() as tmp:
            snapshot = Path(tmp) / "snapshot.json"
            snapshot.write_text(json.dumps({"rulesets": [], "environment": {"error": "403 Forbidden"}}))
            result = self.run_tool("--snapshot", str(snapshot))
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("403 Forbidden", result.stderr)

    def test_canonical_tag_update_response_is_accepted_but_missing_rule_or_bypass_is_rejected(self):
        policy = json.loads((ROOT / "scripts/github-release-policy.json").read_text())
        state = {
            "rulesets": json.loads(json.dumps(policy["rulesets"])),
            "environment": policy["environment"]["configuration"],
            "deploymentPolicies": policy["environment"]["deploymentPolicies"],
            "actions": policy["actions"], "selectedActions": policy["selectedActions"],
            "workflowPermissions": policy["workflowPermissions"],
            "privateVulnerabilityReporting": policy["privateVulnerabilityReporting"],
            "environmentSecretNames": policy["environment"]["secretNames"],
            "repositorySecretNames": [],
        }
        tag = next(rule for rule in state["rulesets"] if rule["name"] == "version-tag-immutability")
        # GitHub's tag rules omit the branch-only fetch/merge parameter.
        tag["rules"] = [{"type": "update"}, {"type": "deletion"}]
        with tempfile.TemporaryDirectory() as tmp:
            snapshot = Path(tmp) / "snapshot.json"
            snapshot.write_text(json.dumps(state))
            result = self.run_tool("--snapshot", str(snapshot))
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertTrue(json.loads(result.stdout)["compliant"])
            tag["rules"] = [{"type": "deletion"}]
            snapshot.write_text(json.dumps(state))
            result = self.run_tool("--snapshot", str(snapshot))
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("version-tag-immutability", json.loads(result.stdout)["drift"])
            tag["rules"] = [{"type": "update"}, {"type": "deletion"}]
            tag["bypass_actors"] = [{"actor_type": "RepositoryRole", "actor_id": 5, "bypass_mode": "always"}]
            snapshot.write_text(json.dumps(state))
            result = self.run_tool("--snapshot", str(snapshot))
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("version-tag-immutability", json.loads(result.stdout)["drift"])


if __name__ == "__main__":
    unittest.main()
