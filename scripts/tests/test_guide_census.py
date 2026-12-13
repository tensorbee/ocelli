"""The migration guide's census refuses what F-306's AC1 to AC3 name.

The inputs are written from the acceptance rows of
`.claude/plans/F-306-design.md`, not from the checker's code: an entry with
no call-map row, a duplicated row, a row with an empty Ocelli cell, a row
saying nothing without a reason, a checked name the built declarations do
not export, and a synthetic target with one extra `cs.getEnabledElement(...)`
call and one with `petWindow` removed.

The target cases build a small synthetic source tree shaped like the
migration target's wrapper and run it through `guide_census_ts.mjs`, so they
need Node and the workspace's `typescript`, which the `packages` gate has.
"""

from __future__ import annotations

import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import guide_census as g  # noqa: E402

ROW = "| {id} | {legacy} | {ocelli} | {names} |"


def guide(*rows: str) -> str:
    body = "\n".join(["| ID | Legacy | Ocelli | Checked names |", "|---|---|---|---|", *rows])
    return f"# Guide\n\n{g.MAP_START}\n\n{body}\n\n{g.MAP_END}\n"


def entry(ident: str, legacy: str, keys: list[str], evidence: str = "access") -> dict:
    return {"id": ident, "legacy": legacy, "kind": "call", "evidence": evidence, "keys": keys}


ENTRIES = [entry("C13", "cornerstone.enable", ["Cornerstone.enable"]),
           entry("C2", "external.cornerstone", ["WadoLoader.external.cornerstone"])]
GOOD_C13 = ROW.format(id="C13", legacy="`cornerstone.enable(el)`", ocelli="`createStackView`",
                      names="`createStackView`")
GOOD_C2 = ROW.format(id="C2", legacy="`external.cornerstone`",
                     ocelli="nothing, there is no wiring step", names="nothing")


class CallMap(unittest.TestCase):
    """AC1: one row per listed name, each naming a replacement or a reason."""

    def problems(self, *rows: str) -> list[str]:
        parsed, parse = g.call_map(guide(*rows))
        return parse + g.map_problems(ENTRIES, parsed)

    def test_every_entry_with_one_row_passes(self) -> None:
        self.assertEqual(self.problems(GOOD_C13, GOOD_C2), [])

    def test_an_entry_with_no_row_is_refused(self) -> None:
        self.assertEqual(self.problems(GOOD_C13),
                         ["C2 external.cornerstone: no row in the call map"])

    def test_a_duplicated_row_is_refused(self) -> None:
        self.assertEqual(self.problems(GOOD_C13, GOOD_C2, GOOD_C13),
                         ["C13 cornerstone.enable: 2 rows in the call map, not one"])

    def test_an_empty_ocelli_cell_is_refused(self) -> None:
        empty = ROW.format(id="C13", legacy="`cornerstone.enable(el)`", ocelli="",
                           names="`createStackView`")
        self.assertEqual(self.problems(empty, GOOD_C2),
                         ["C13 cornerstone.enable: the Ocelli cell is empty"])

    def test_nothing_without_a_reason_is_refused(self) -> None:
        bare = ROW.format(id="C2", legacy="`external.cornerstone`", ocelli="nothing", names="nothing")
        self.assertEqual(len(self.problems(GOOD_C13, bare)), 1)
        self.assertIn("does not say nothing with a reason", self.problems(GOOD_C13, bare)[0])

    def test_a_row_naming_neither_a_name_nor_nothing_is_refused(self) -> None:
        vague = ROW.format(id="C13", legacy="`cornerstone.enable(el)`", ocelli="the view",
                           names="see above")
        self.assertIn("no checked name", self.problems(vague, GOOD_C2)[0])

    def test_a_row_with_no_list_entry_is_refused(self) -> None:
        extra = ROW.format(id="C99", legacy="`cornerstone.x`", ocelli="`x`", names="`x`")
        self.assertEqual(self.problems(GOOD_C13, GOOD_C2, extra),
                         ["C99: a call-map row with no entry in the name list"])

    def test_a_row_for_another_legacy_name_is_refused(self) -> None:
        wrong = ROW.format(id="C13", legacy="`cornerstone.disable(el)`", ocelli="`x`", names="`x`")
        self.assertEqual(self.problems(wrong, GOOD_C2),
                         ["C13: the row's legacy cell does not name cornerstone.enable"])

    def test_a_guide_without_markers_is_refused(self) -> None:
        self.assertEqual(g.call_map("# Guide\n")[1],
                         ["the guide has no call map between its two markers"])


class Exports(unittest.TestCase):
    """AC2: every checked name is in the built declarations."""

    EXPORTS = {"createStackView": [], "StackView": ["show", "destroy"]}

    def rows(self, names: str) -> list[dict[str, str]]:
        return g.call_map(guide(ROW.format(id="C13", legacy="x", ocelli="y", names=names)))[0]

    def test_exported_names_and_members_pass(self) -> None:
        self.assertEqual(g.export_problems(self.rows("`createStackView`, `StackView.show`"),
                                           self.EXPORTS), [])

    def test_a_name_absent_from_dist_is_refused(self) -> None:
        self.assertEqual(g.export_problems(self.rows("`createStackViewport`"), self.EXPORTS),
                         ["C13: `createStackViewport` is not exported by the built "
                          "@ocelli/core or @ocelli/react declarations"])

    def test_a_member_absent_from_its_export_is_refused(self) -> None:
        self.assertEqual(g.export_problems(self.rows("`StackView.purge`"), self.EXPORTS),
                         ["C13: `StackView` has no member `purge` in the built declarations"])


class Anchors(unittest.TestCase):
    """AC4: an anchor the guide cites is text the worked example holds."""

    GUIDE = "<!-- example-anchor: openStackDecodePool( -->\n"

    def test_a_resolved_anchor_passes(self) -> None:
        self.assertEqual(g.anchor_problems(self.GUIDE, "const pool = openStackDecodePool(window)"), [])

    def test_an_unresolved_anchor_is_refused(self) -> None:
        self.assertIn("is not in", g.anchor_problems(self.GUIDE, "const pool = null")[0])

    def test_anchors_without_the_example_are_refused(self) -> None:
        self.assertIn("does not exist", g.anchor_problems(self.GUIDE, None)[0])

    def test_a_problem_names_the_example_path_the_run_read(self):
        outside = Path("/tmp/elsewhere/main.tsx")
        problem = g.anchor_problems(self.GUIDE, "const pool = null", outside)[0]
        self.assertIn(str(outside), problem)


WRAPPER = """\
export type CsImage = {
  imageId: string
  getPixelData?: () => ArrayLike<number>
  slope?: number
  data?: { string?: (tag: string) => string | undefined }
}
export function petWindow(img: CsImage): number | null {
  if ((img.data?.string?.('x00080060') ?? '') !== 'PT') return null
  const px = img.getPixelData?.()
  return px ? px[0] * (img.slope ?? 1) : null
}
export type Cornerstone = {
  imageCache: { purgeCache(): void }
  enable(el: HTMLElement): void
  getImage?(el: HTMLElement): { rows: number; columns: number } | undefined
}
type WadoLoader = { configure(options: object): void }
type Globals = { cornerstone?: Cornerstone; cornerstoneWADOImageLoader?: WadoLoader }
const g = (): Globals => window as unknown as Globals
export function start(): void {
  const cs = g().cornerstone
  g().cornerstoneWADOImageLoader?.configure({})
  cs?.imageCache.purgeCache()
}
export const idFor = (url: string): string => `wadouri:${url}`
"""
USER = """\
import { type Cornerstone } from './cornerstone'
export function show(cs: Cornerstone, el: HTMLElement): number {
  cs.enable(el)
  return cs.getImage?.(el)?.rows ?? 0
}
"""
TEST_ONLY = """\
import { type Cornerstone } from './cornerstone'
export const touch = (cs: Cornerstone, el: HTMLElement) => cs.enable(el)
"""
TYPES = ["Cornerstone", "WadoLoader", "CsImage", "Globals"]
SYNTHETIC = [
    entry("C1", "window.cornerstone", ["Globals.cornerstone", "Globals.cornerstoneWADOImageLoader"]),
    entry("C4", "configure", ["WadoLoader.configure"]),
    entry("C7", "purgeCache", ["Cornerstone.imageCache.purgeCache"]),
    entry("C12", "wadouri:", ["scheme:wadouri:"]),
    entry("C13", "enable", ["Cornerstone.enable"]),
    entry("C19", "getImage", ["Cornerstone.getImage"]),
    entry("F1", "getPixelData", ["CsImage.getPixelData"]),
    entry("F2", "slope", ["CsImage.slope"]),
    entry("F5", "data.string", ["CsImage.data.string"]),
    entry("F6", "imageId", ["CsImage.imageId"], evidence="declared"),
]


class Target(unittest.TestCase):
    """AC3: the list against a synthetic target's source, read only."""

    def census(self, wrapper: str = WRAPPER, user: str = USER) -> list[str]:
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "src"
            (src / "viewer").mkdir(parents=True)
            (src / "test").mkdir()
            (src / "viewer" / "cornerstone.ts").write_text(wrapper, encoding="utf-8")
            (src / "viewer" / "View.tsx").write_text(user, encoding="utf-8")
            (src / "viewer" / "View.test.tsx").write_text(TEST_ONLY.replace("enable", "disable"),
                                                         encoding="utf-8")
            (src / "test" / "server.ts").write_text(TEST_ONLY.replace("enable", "resize"),
                                                    encoding="utf-8")
            result = g._node("target", str(src), "viewer/cornerstone.ts", *TYPES)
        return g.target_problems(SYNTHETIC, result)

    def test_the_list_matches_its_source(self) -> None:
        self.assertEqual(self.census(), [])

    def test_an_extra_get_enabled_element_call_is_refused(self) -> None:
        user = USER.replace("cs.enable(el)", "cs.enable(el)\n  cs.getEnabledElement(el)")
        problems = self.census(user=user)
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("the target uses Cornerstone.getEnabledElement", problems[0])

    def test_pet_window_removed_is_refused(self) -> None:
        start = WRAPPER.index("export function petWindow")
        end = WRAPPER.index("export type Cornerstone")
        problems = self.census(wrapper=WRAPPER[:start] + WRAPPER[end:])
        self.assertEqual(sorted(problems), [
            "F1 CsImage.getPixelData: listed as accessed, the target only declares it",
            "F2 CsImage.slope: listed as accessed, the target only declares it",
            "F5 CsImage.data.string: listed as accessed, the target only declares it",
        ])

    def test_a_declared_only_name_now_read_is_refused(self) -> None:
        user = USER.replace("cs.enable(el)", "cs.enable(el)\n  void ({} as import('./cornerstone').CsImage).imageId")
        self.assertEqual(self.census(user=user),
                         ["F6 CsImage.imageId: listed as declared only, the target now uses it"])

    def test_test_files_are_not_read(self) -> None:
        # `disable` and `resize` appear only in a `.test.tsx` and under
        # `src/test/`, so the census reports neither as an extra name.
        self.assertFalse(any("disable" in p or "resize" in p for p in self.census()))


class Committed(unittest.TestCase):
    """The committed list and guide agree with each other."""

    def test_the_committed_list_is_well_formed(self) -> None:
        document = json.loads(g.NAMES.read_text(encoding="utf-8"))
        self.assertEqual(g.list_problems(document), [])

    def test_the_committed_guide_maps_every_listed_name(self) -> None:
        document = json.loads(g.NAMES.read_text(encoding="utf-8"))
        rows, parse = g.call_map(g.GUIDE.read_text(encoding="utf-8"))
        self.assertEqual(parse + g.map_problems(document["names"], rows), [])
        self.assertEqual(sorted(e["id"] for e in document["names"]), sorted(r["id"] for r in rows))

    def test_a_duplicated_list_id_is_refused(self) -> None:
        document = {"target": {"head": "h", "src": "src", "wrapper": "w", "types": []},
                    "names": [ENTRIES[0], ENTRIES[0]]}
        self.assertIn("C13: listed twice in the name list", g.list_problems(document))


class Pending(unittest.TestCase):
    """S1: any placeholder refuses the guide unless the gate allows it."""

    def test_every_placeholder_is_reported_whatever_it_names(self) -> None:
        text = ("<!-- pending: F-304 AC10. The observation. -->\n"
                "<!-- pending: F-301 AC24. The cine figure. -->\n")
        self.assertEqual(g.pending_problems(text), [
            "the guide still carries the placeholder `pending: F-304 AC10`",
            "the guide still carries the placeholder `pending: F-301 AC24`",
        ])

    def test_a_filled_guide_has_no_placeholder(self) -> None:
        self.assertEqual(g.pending_problems("# Guide\n\nPending work is done.\n"), [])

    def run_main(self, *extra: str) -> int:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "guide.md"
            path.write_text(g.GUIDE.read_text(encoding="utf-8")
                            + "\n<!-- pending: F-301 AC24. A figure. -->\n", encoding="utf-8")
            with contextlib.redirect_stdout(io.StringIO()):
                return g.main(["--guide", str(path), *extra])

    @unittest.skipUnless(all(p.is_file() for p in g.DECLARATIONS),
                         "needs the built declarations, which the packages gate builds")
    def test_main_refuses_a_placeholder_and_the_flag_allows_it(self) -> None:
        self.assertEqual(self.run_main(), 1)
        self.assertEqual(self.run_main("--allow-pending"), 0)


class AnchorsOnceTheExampleExists(unittest.TestCase):
    """S1 and AC4: a guide citing no anchor fails once the template is on disk."""

    def test_zero_anchors_with_the_example_present_is_refused(self) -> None:
        problems = g.anchor_problems("# Guide\n", "export {};\n")
        self.assertEqual(len(problems), 1)
        self.assertIn("cites no example anchor", problems[0])

    def test_zero_anchors_before_the_example_exists_passes(self) -> None:
        self.assertEqual(g.anchor_problems("# Guide\n", None), [])


class OcelliCellNames(unittest.TestCase):
    """S2 and AC2: a name in the Ocelli cell is closed against dist too."""

    EXPORTS = {"StackView": ["show", "setDisplay"], "StackViewOptions": ["frameBudgetBytes"],
               "createStackView": []}

    def problems(self, ocelli: str, names: str) -> list[str]:
        rows = g.call_map(guide(ROW.format(id="C15", legacy="x", ocelli=ocelli, names=names)))[0]
        return g.export_problems(rows, self.EXPORTS)

    def test_the_real_names_pass(self) -> None:
        self.assertEqual(self.problems("`view.show(index)` and `view.setDisplay(display)`",
                                       "`StackView.show`, `StackView.setDisplay`"), [])

    def test_a_renamed_call_in_the_ocelli_cell_is_refused(self) -> None:
        problems = self.problems("`view.display(index)` and `view.setViewport(display)`",
                                 "`StackView.show`, `StackView.setDisplay`")
        self.assertEqual(problems, [
            "C15: the Ocelli cell cites `view.display`, which the built declarations do not have",
            "C15: the Ocelli cell cites `view.setViewport`, which the built declarations do not have",
        ])

    def test_a_bare_export_absent_from_dist_is_refused(self) -> None:
        self.assertIn("`createStackViewport`",
                      self.problems("`createStackViewport(host)`", "`createStackView`")[0])

    def test_an_option_field_of_a_checked_type_passes(self) -> None:
        self.assertEqual(self.problems("`frameBudgetBytes` per view",
                                       "`StackViewOptions.frameBudgetBytes`"), [])

    def test_a_lower_case_span_is_not_an_api_name(self) -> None:
        self.assertEqual(self.problems("frames held as `f32`", "`createStackView`"), [])


class PlaceholderVariants(unittest.TestCase):
    """Review pass 2, S1: case, spacing and the visible paragraph alone."""

    def test_each_variant_is_refused(self) -> None:
        variants = [
            "<!-- Pending: F-304 AC10. x -->",
            "<!--  pending: F-304 AC10. x -->",
            "<!--pending: F-304 AC10. x -->",
            "<!-- pending:F-304 AC10. x -->",
            "**Pending F-304 AC10.** The observation is cited here later.",
        ]
        for variant in variants:
            with self.subTest(variant=variant):
                self.assertEqual(len(g.pending_problems(f"# Guide\n\n{variant}\n")), 1)

    def test_the_word_in_ordinary_prose_is_not_a_placeholder(self) -> None:
        self.assertEqual(g.pending_problems("A pending fetch resolves superseded.\n"), [])


class OcelliCellPaths(unittest.TestCase):
    """Review pass 2, S2: every identifier path in a cell's code spans resolves."""

    EXPORTS = {
        "StackView": {"facts": "FrameFacts", "defaultWindow": None, "show": None},
        "FrameFacts": {"kind": "FrameFacts.kind", "window": "FrameWindow"},
        "FrameFacts.kind": {"monochrome": "literal", "rgb": "literal"},
        "FrameWindow": {"source": "FrameWindow.source"},
        "FrameWindow.source": {"file": "literal", "auto": "literal", "range": "literal",
                               "percentile": "literal"},
        "StackWorkerOptions": {"modules": "StackModuleUrls", "decodeWorkers": None,
                               "ptWindow": None, "fetch": "StackFetchOptions"},
        "StackFetchOptions": {"cache": "StackFetchOptions.cache"},
        "StackFetchOptions.cache": {"no-store": "literal", "default": "literal"},
        "StackViewOptions": {"frameBudgetBytes": None},
        "INCUMBENT_PET_WINDOW": {}, "openStackDecodePool": {},
    }
    NAMES = ("`StackView.facts`, `FrameFacts.window`, `StackWorkerOptions.ptWindow`, "
             "`StackWorkerOptions.fetch`, `StackFetchOptions.cache`, "
             "`StackViewOptions.frameBudgetBytes`, `INCUMBENT_PET_WINDOW`, `openStackDecodePool`")

    def problems(self, ocelli: str) -> list[str]:
        rows = g.call_map(guide(ROW.format(id="C9", legacy="x", ocelli=ocelli, names=self.NAMES)))[0]
        return g.export_problems(rows, self.EXPORTS)

    def test_the_real_forms_pass(self) -> None:
        self.assertEqual(self.problems(
            '`ptWindow: INCUMBENT_PET_WINDOW`, `view.defaultWindow()`, `view.facts.kind === "rgb"`, '
            '`facts.window.source === "percentile"`, `openStackDecodePool(owner, { modules, decodeWorkers })`, '
            '`fetch: { cache: "no-store" }`, `frameBudgetBytes`, `f32`'), [])

    def test_each_invented_name_is_refused(self) -> None:
        for span, invented in [("`petWindow: INCUMBENT_PET_WINDOW`", "petWindow"),
                               ("`ptWindow: INCUMBENT_PT_WINDOW`", "INCUMBENT_PT_WINDOW"),
                               ("`StackView.defaultWin()`", "StackView.defaultWin"),
                               ("`view.facts.colour`", "view.facts.colour"),
                               ("`facts.window.origin`", "facts.window.origin"),
                               ("`openStackDecodePool(owner, { modules, decodeThreads })`",
                                "decodeThreads"),
                               ('`fetchOptions: { cache: "no-store" }`', "fetchOptions"),
                               ('`fetch: { cacheMode: "no-store" }`', "cacheMode"),
                               ("`framebudget`", "framebudget")]:
            with self.subTest(span=span):
                problems = self.problems(span)
                self.assertTrue(problems and f"`{invented}`" in problems[0], problems)


class CallArgumentsAndEvents(unittest.TestCase):
    """Review pass 3, S1: an argument is resolved unless it is a named placeholder."""

    EXPORTS = {
        "StackView": {"show": None, "releaseFrame": None},
        "useStackPixelMap": {}, "releaseFrame": {},
        "OCELLI_EVENTS": {"viewport.resized": None, "viewport.mounted": None},
    }
    NAMES = "`StackView.show`, `useStackPixelMap`, `releaseFrame`"

    def problems(self, ocelli: str) -> list[str]:
        rows = g.call_map(guide(ROW.format(id="C21", legacy="x", ocelli=ocelli, names=self.NAMES)))[0]
        return g.export_problems(rows, self.EXPORTS)

    def test_the_guides_spans_pass(self) -> None:
        self.assertEqual(self.problems(
            '`view.show(index)`, `useStackPixelMap(view)`, `releaseFrame(wasm, key)`, '
            '`"viewport.resized"`'), [])

    def test_an_invented_call_or_path_in_an_argument_is_refused(self) -> None:
        for span, invented in [("`view.show(makeFrame(index))`", "makeFrame"),
                               ("`useStackPixelMap(createPixelMapStore())`", "createPixelMapStore"),
                               ("`releaseFrame(wasm, frameKeyOf(entry))`", "frameKeyOf"),
                               ("`useStackPixelMap(createPixelMapStore)`", "createPixelMapStore")]:
            with self.subTest(span=span):
                self.assertTrue(any(f"`{invented}`" in p for p in self.problems(span)),
                                self.problems(span))

    def test_the_exemption_does_not_cover_a_dotted_argument(self) -> None:
        # Widening the placeholder skip to every token in parentheses turns
        # this green, so this bounds the exemption.
        self.assertEqual(self.problems("`useStackPixelMap(view.invented)`"),
                         ["C21: the Ocelli cell cites `view.invented`, which the built "
                          "declarations do not have"])

    def test_an_invented_event_is_refused(self) -> None:
        self.assertEqual(self.problems('`"viewport.refit"`'),
                         ["C21: the Ocelli cell names the event `viewport.refit`, which "
                          "`OCELLI_EVENTS` in the built declarations does not hold"])


class VisibleMarkerForms(unittest.TestCase):
    """Review pass 3, N1 and N2: every visible form, counted once per placeholder."""

    def test_each_form_is_refused(self) -> None:
        for form in ["- **Pending F-304.**", "| x | **Pending F-304** |", "__Pending F-304.__",
                     "*Pending F-304.*", "_Pending F-304._", "- Pending F-304.", "| Pending F-304 |"]:
            with self.subTest(form=form):
                self.assertEqual(len(g.pending_problems(f"# Guide\n\n{form}\n")), 1)

    def test_a_placeholder_is_counted_once(self) -> None:
        text = "<!-- pending: F-304. x -->\n\n**Pending F-304.** y\n"
        self.assertEqual(len(g.pending_problems(text)), 2)
        self.assertEqual(g.placeholder_count(text), 1)


class ExemptionEdges(unittest.TestCase):
    """Review pass 4, S1: each exemption's edge, so a widening goes red."""

    EXPORTS = {"StackView": {"release": None, "show": None},
               "StackViewOptions": {"frameBudgetBytes": None}}
    NAMES = "`StackView.release`, `StackViewOptions.frameBudgetBytes`"

    def problems(self, ocelli: str) -> list[str]:
        rows = g.call_map(guide(ROW.format(id="C7", legacy="x", ocelli=ocelli, names=self.NAMES)))[0]
        return g.export_problems(rows, self.EXPORTS)

    def test_each_edge_refuses(self) -> None:
        cases = [
            ("`view.release(scale.x)`", "`scale.x`", "a legacy term at depth"),
            ("`frameBudgetBytes.invented`", "`frameBudgetBytes.invented`", "a cited field at depth"),
            ("`view.release(key(entry))`", "`key`", "a placeholder called"),
            ("`view.release(-index)`", "`index`", "a placeholder after another token"),
            ("`indices`", "`indices`", "a placeholder outside a call"),
            ("`view.purge(f32)`", "`view.purge`", "a NOT_API span inside a longer one"),
        ]
        for span, named, edge in cases:
            with self.subTest(edge=edge):
                problems = self.problems(span)
                self.assertTrue(any(named in p for p in problems), problems)

    def test_the_exemption_sets_are_pinned(self) -> None:
        self.assertEqual(g.NOT_API, frozenset({
            "npm install", "@ocelli/wasm/dist", "vendor/", "f32", "_cb", "frame=N",
            "min(hardwareConcurrency or 1, 4)"}))
        self.assertEqual(g.PLACEHOLDERS, frozenset({
            "owner", "host", "index", "indices", "entries", "wasm", "key", "listener",
            "view", "display"}))
        self.assertEqual(g.LEGACY_TERMS, frozenset({"scale", "translation"}))
        self.assertEqual(g.LEGACY_TERM_ROWS, frozenset({"V1", "V2"}))

    def test_legacy_terms_pass_only_in_v1_and_v2(self) -> None:
        exports = {"StackView": {"release": None}}
        for ident, span, refused in [("C21", "`scale`", True), ("V4", "`translation`", True),
                                     ("V1", "`scale`", False), ("V2", "`translation`", False)]:
            with self.subTest(ident=ident, span=span):
                rows = g.call_map(guide(ROW.format(id=ident, legacy="x", ocelli=span,
                                                   names="`StackView.release`")))[0]
                problems = g.export_problems(rows, exports)
                self.assertEqual(any(span in p for p in problems), refused, problems)


class ValuesAndCheckedColumn(unittest.TestCase):
    """Review pass 4, S2: string values, bracket access and the checked column."""

    EXPORTS = OcelliCellPaths.EXPORTS | {"StackDisplay": {"invert": None}}

    def problems(self, ocelli: str, names: str = OcelliCellPaths.NAMES) -> list[str]:
        rows, parse = g.call_map(guide(ROW.format(id="F4", legacy="x", ocelli=ocelli, names=names)))
        entries = [entry("F4", "x", ["K.x"])]
        return parse + g.map_problems(entries, rows) + g.export_problems(rows, self.EXPORTS)

    def test_real_values_pass(self) -> None:
        self.assertEqual(self.problems('`view.facts.kind === "rgb"`, '
                                       '`facts.window.source === "percentile"`, '
                                       '`fetch: { cache: "no-store" }`'), [])

    def test_an_invented_value_is_refused(self) -> None:
        for span, value in [('`view.facts.kind === "colour"`', "colour"),
                            ('`facts.window.source === "percentiles"`', "percentiles"),
                            ('`fetch: { cache: "nostore" }`', "nostore")]:
            with self.subTest(span=span):
                self.assertIn(f"`{value}` is not one of", " ".join(self.problems(span)))

    def test_a_string_with_no_literal_type_is_refused(self) -> None:
        self.assertIn("is not compared with", self.problems('`view.show("rgb")`')[0])

    def test_a_string_compared_with_a_non_literal_member_is_refused(self) -> None:
        self.assertIn("is not compared with", " ".join(self.problems('`view.facts === "window"`')))

    def test_loose_equality_is_refused(self) -> None:
        for span in ['`view.facts.kind == "rgb"`', '`view.facts.kind != "rgb"`',
                     '`view.facts.kind = "rgb"`']:
            with self.subTest(span=span):
                self.assertIn("with `=`, `==` or `!=`", " ".join(self.problems(span)))
        self.assertEqual(self.problems('`view.facts.kind !== "rgb"`'), [])

    def test_bracket_access_is_refused(self) -> None:
        self.assertIn("bracket access", " ".join(self.problems('`view["purge"]()`')))

    def test_a_literal_value_is_not_a_member(self) -> None:
        self.assertIn("`view.facts.kind.rgb`", " ".join(self.problems("`view.facts.kind.rgb`")))

    def test_the_checked_column_refuses_other_forms(self) -> None:
        good = "`view.facts.kind`"
        for names, fragment in [("`StackView.facts`, `StackView.facts.windw`",
                                 "is not `Name` or `Name.member`"),
                                ("`StackView.facts`, `StackDisplay.inverted()`",
                                 "is not `Name` or `Name.member`"),
                                ("`StackDisplay.invert`, StackDisplay.inverted",
                                 "outside a code span")]:
            with self.subTest(names=names):
                self.assertIn(fragment, " ".join(self.problems(good, names)))


if __name__ == "__main__":
    unittest.main()
