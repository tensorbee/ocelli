"""F-262 controls for standing browser inventory, without opening a browser."""
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location(
    'workflow_commands', Path(__file__).with_name('workflow-commands.py'))
commands = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(commands)
SCRIPT = 'examples/folder-viewer/tests/browser/documents.mjs'


class InventoryTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.repo = Path(self.temp.name)
        self.driver = self.repo / 'bin/ocelli.sh'
        self.driver.parent.mkdir()
        script = self.repo / SCRIPT
        script.parent.mkdir(parents=True)
        script.write_text('')

    def actual_inventory(self, source):
        self.driver.write_text('\nviewer_browser_capture() {\n' + source + '\n}\n')
        return commands.inventory(self.repo)

    def test_continued_tier_environment_keeps_exact_document_invocation(self):
        entries = self.actual_inventory(
            f'  node {SCRIPT} &&\n'
            '  OCELLI_F258_TIER="${OCELLI_F258_TIER:-C}" \\\n'
            f'    node {SCRIPT} --volume-capture &&')
        self.assertEqual([row['invocation'] for row in entries],
                         ['documents/default', 'documents/volume-capture'])
        self.assertEqual(entries[1]['env']['OCELLI_F258_TIER'], '${OCELLI_F258_TIER:-C}')
        self.assertEqual(entries[1]['observation'], 'unverified')

    def test_fixed_dicomweb_overlay_is_distinct_from_configured_local_fusion(self):
        fusion = self.repo / 'examples/folder-viewer/tests/browser/fusion.mjs'
        fusion.write_text('')
        local = f'  F254_VIEWER_BINARY="$viewer_browser_binary" node {fusion.relative_to(self.repo)} "$fusion_browser_tier" &&'
        remote = f'  F254_VIEWER_BINARY="$viewer_browser_binary" node {fusion.relative_to(self.repo)} --direct-remote --tier-a &&'
        rows = self.actual_inventory(local + '\n' + remote)
        self.assertEqual([row['invocation'] for row in rows], ['fusion/configured-tier', 'fusion/direct-remote'])
        self.assertEqual(rows[0]['args'], ['$fusion_browser_tier'])
        self.assertEqual(rows[1]['args'], ['--direct-remote', '--tier-a'])
        self.assertEqual(rows[1]['env'], {'F254_VIEWER_BINARY': '$viewer_browser_binary'})
        self.assertEqual(rows[1]['observation'], 'unverified')
        with self.assertRaisesRegex(ValueError, 'fusion: command arguments need a named binding'):
            self.actual_inventory(local + '\n' + remote.replace('--tier-a', '--tier-b'))

    def test_only_the_raw_capture_function_supplies_registry_commands(self):
        self.actual_inventory(f'  node {SCRIPT} &&')
        unrelated = f'\nother() {{\n  node {SCRIPT} --other &&\n}}\n'
        self.driver.write_text(self.driver.read_text() + unrelated)
        self.assertEqual([row['invocation'] for row in commands.inventory(self.repo)],
                         ['documents/default'])
        self.driver.write_text(unrelated)
        with self.assertRaisesRegex(ValueError, 'missing standing viewer browser capture function'):
            commands.inventory(self.repo)

    def test_duplicate_and_missing_commands_refuse(self):
        line = f'  node {SCRIPT} &&'
        with self.assertRaisesRegex(ValueError, 'duplicate gate inventory'):
            self.actual_inventory(line + '\n' + line)
        with self.assertRaisesRegex(ValueError, 'missing gate script'):
            self.actual_inventory(line.replace('documents', 'missing'))

    def test_an_unrecognized_direct_invocation_cannot_disappear(self):
        with self.assertRaisesRegex(ValueError, 'unrecognized browser command'):
            self.actual_inventory(f'  node {SCRIPT}')

    def test_hosted_filter_preserves_registry_and_rejects_unreviewed_exclusion(self):
        bindings = {
            "documents/remote-volume-capture": "documents.mjs --remote-volume-capture",
            "slab/remote-four-blends": "slab.mjs --remote-four-blends",
            "segmentation/surface3d-tier-a": "segmentation.mjs --surface3d-tier-a",
            "prompted-segmentation/device": "prompted-segmentation.mjs --device",
            "segmentation/remote-segmentation": "segmentation.mjs --remote-segmentation",
            "fusion/direct-remote": "fusion.mjs --direct-remote --tier-a",
        }
        marker = "viewer_browser_device_case"
        folder = "examples/folder-viewer/tests/browser/"
        for args in bindings.values():
            (self.repo / folder / args.split()[0]).touch()
        base = f"  node {SCRIPT} &&"
        gpu = "\n".join(f"  {marker} {name} {folder}{args} &&" for name, args in bindings.items())
        all_cases = self.actual_inventory(base + "\n" + gpu)
        self.assertEqual([row["invocation"] for row in all_cases], ["documents/default", *bindings])
        self.assertEqual(commands.hosted_device_cases(self.repo), list(bindings))
        self.assertEqual(commands.hosted_inventory(self.repo), all_cases[:1])
        with self.assertRaisesRegex(ValueError, "invalid hosted device case binding"):
            self.actual_inventory(f"  {marker} documents/default {SCRIPT} &&")
        self.actual_inventory(base)
        with self.assertRaisesRegex(ValueError, "device case inventory changed"):
            commands.hosted_inventory(self.repo)

    def test_hosted_receipt_is_distinct_and_requires_its_full_cpu_scope(self):
        tree = "a" * 40
        receipt = self.repo / "receipt.json"
        log = self.repo / "case.log"
        log.write_text("completed")
        name = "documents/default"
        row = {"invocation": name, "status": "completed", "exit": 0, "log": log.name,
               "sha256": hashlib.sha256(log.read_bytes()).hexdigest()}
        pending = ["fusion/direct-remote"]
        value = {"tree": tree, "executionScope": "hosted-cpu", "deviceCasesPending": pending, "runs": [row]}
        receipt.write_text(json.dumps(value))
        self.assertEqual(commands.check([row], receipt, tree, hosted_pending=pending)["completed"], 1)
        with self.assertRaisesRegex(ValueError, "cannot certify the complete standing gate"):
            commands.check([row], receipt, tree)
        with self.assertRaisesRegex(ValueError, "another hosted CPU scope"):
            commands.check([row], receipt, tree, hosted_pending=[])
        value["runs"] = [{"invocation": name, "status": "unverified", "reason": "omitted"}]
        receipt.write_text(json.dumps(value))
        with self.assertRaisesRegex(ValueError, "hosted CPU case requires a direct result"):
            commands.check([row], receipt, tree, hosted_pending=pending)

    def test_equipped_registry_adds_only_exact_native_invocation(self):
        video = "examples/folder-viewer/tests/browser/video.mjs"
        (self.repo / video).write_text("")
        line = f"  node {video} --native-scrubber &&"
        portable = self.actual_inventory(f"  node {SCRIPT} &&\n{commands.EQUIPPED_GUARD}\n{line}\nfi")
        self.assertEqual([row["invocation"] for row in portable], ["documents/default"])
        equipped = commands.inventory(self.repo, commands.EQUIPPED)
        self.assertEqual(equipped[:-1], portable)
        self.assertEqual(equipped[-1]["invocation"], commands.NATIVE_CASE)
        self.assertEqual(equipped[-1]["observation"], "unverified")
        # F-310. An equipped host without a native backend registers the
        # portable commands alone, never the native Scrubber.
        self.assertEqual(commands.inventory(self.repo, commands.EQUIPPED_NO_NATIVE), portable)
        with self.assertRaisesRegex(ValueError, "unknown viewer browser profile"):
            commands.inventory(self.repo, "equipped-any")
        with self.assertRaisesRegex(ValueError, "equipped-only registration"):
            self.actual_inventory(f"  node {SCRIPT} &&\n{line}")
        with self.assertRaisesRegex(ValueError, "equipped-only registration"):
            self.actual_inventory(f"  node {SCRIPT} &&\n{commands.EQUIPPED_GUARD}\n{line}\n{line}\nfi")

    def test_equipped_receipt_needs_matching_profile_and_direct_native_exit(self):
        tree = "a" * 40
        receipt = self.repo / "receipt.json"
        rows = [{"invocation": commands.NATIVE_CASE}]
        value = {"tree": tree, "runs": [{"invocation": commands.NATIVE_CASE, "status": "unverified", "reason": "missing"}]}
        receipt.write_text(json.dumps(value))
        with self.assertRaisesRegex(ValueError, "another viewer browser profile"):
            commands.check(rows, receipt, tree, commands.EQUIPPED)
        value["profile"] = commands.EQUIPPED
        receipt.write_text(json.dumps(value))
        with self.assertRaisesRegex(ValueError, "requires a direct result"):
            commands.check(rows, receipt, tree, commands.EQUIPPED)


if __name__ == '__main__':
    unittest.main()
