"""Comprehensive test suite for the native Rust-backed `psefo` Python bindings."""

from __future__ import annotations

import hashlib
import json
import unittest

import psefo

CITIES_VOCAB = """period y2026
  covers 2026
  name en "2026"

universe cities
  from "loans"
  key id
  label city
  size 4
  name en "cities"

measure reading
  from "loans"
  ratio readers / people
  unit "%"
  base "people of the city"
  during y2026
  name en "people who borrowed a book"
"""

CITIES_ROWS = [
    {"id": 1, "city": "Alfa", "people": 9000, "readers": 5500},
    {"id": 2, "city": "Beta", "people": 2000, "readers": 1240},
    {"id": 3, "city": "Gama", "people": 3000, "readers": 900},
    {"id": 4, "city": "Delta", "people": 1000, "readers": 100},
]

RANK_CLAIM = """claim beta.first
  "Beta" is 1st highest
  of 4 cities
  by reading
  without_ties
"""


class FakeDataFrame:
    """Minimal pandas-style duck-typed DataFrame for testing zero-dependency support."""

    def __init__(self, rows: list[dict]) -> None:
        self._rows = rows

    def to_dict(self, orient: str = "records") -> list[dict]:
        assert orient == "records"
        return list(self._rows)


class TestPsefoBindings(unittest.TestCase):
    def test_version_and_metadata(self) -> None:
        self.assertEqual(psefo.__version__, "0.10.0")
        c = psefo.codes()
        self.assertIn("E101", c)
        self.assertIn("E305", c)
        self.assertIn("E402", c)
        self.assertIn("E501", c)
        self.assertEqual(psefo.schema().get("$schema"), "https://json-schema.org/draft/2020-12/schema")
        self.assertEqual(psefo.check_schema().get("$schema"), "https://json-schema.org/draft/2020-12/schema")

    def test_check_ranking_and_prints(self) -> None:
        res = psefo.check(RANK_CLAIM, {"loans": CITIES_ROWS}, vocab=CITIES_VOCAB)
        self.assertTrue(res["ok"])
        self.assertEqual(res["verdicts"]["beta.first"]["verdict"], "true")
        prints = res["prints"]["beta.first"]
        for key in ("claim", "measures", "data", "proof"):
            self.assertEqual(len(prints[key]), 64)

    def test_ask_answers_with_a_proved_claim(self) -> None:
        text = """ask first
  ? is 1st highest of 4 cities by reading
"""
        res = psefo.ask(text, {"loans": CITIES_ROWS}, vocab=CITIES_VOCAB)
        self.assertEqual(res["first"]["answer"], "Beta")
        self.assertIn("is 1st highest", res["first"]["claim"])

    def test_check_dataframe_duck_typing(self) -> None:
        df = FakeDataFrame(CITIES_ROWS)
        res = psefo.check(RANK_CLAIM, {"loans": df}, vocab=CITIES_VOCAB)
        self.assertTrue(res["ok"])

    def test_exact_trillion_cents_no_float_drift(self) -> None:
        vocab = """period p
  covers 2026
  name en "2026"

universe items
  from "ledger"
  key id
  size 2
  name en "items"

measure amount
  from "ledger"
  sum cents
  unit "USD"
  during p
  name en "amount"
"""
        claim = """claim trillion.exact
  amount of all items is 999_999_999_999_999.03 exact
"""
        # Pass exact decimal strings so Python float never truncates past 2^53.
        rows = [{"id": 1, "cents": "999999999999999.01"}, {"id": 2, "cents": "0.02"}]
        res = psefo.check(claim, {"ledger": rows}, vocab=vocab)
        self.assertTrue(res["ok"])
        self.assertEqual(res["verdicts"]["trillion.exact"]["verdict"], "true")

    def test_prerounded_interval_returns_unproven(self) -> None:
        vocab = """period p
  covers 2026
  name en "2026"

universe funds
  from "rates"
  key id
  label fund
  size 2
  name en "funds"

measure irr
  from "rates"
  value irr
  unit "%"
  base "committed capital"
  during p
  rounded 1
  name en "irr"
"""
        claim = """claim b.above.a
  irr of "B" in funds
  is higher_than
  irr of "A" in funds
"""
        rows = [{"id": 1, "fund": "A", "irr": 12.4}, {"id": 2, "fund": "B", "irr": 12.5}]
        res = psefo.check(claim, {"rates": rows}, vocab=vocab)
        self.assertFalse(res["ok"])
        self.assertEqual(res["verdicts"]["b.above.a"]["verdict"], "unproven")

    def test_static_diagnose_catches_e101_without_data(self) -> None:
        bad = """claim missing.universe
  "Beta" is 1st highest
  by reading
  without_ties
"""
        diag = psefo.diagnose(bad, vocab=CITIES_VOCAB)
        self.assertFalse(diag["ok"])
        codes = {d["code"] for d in diag["diagnostics"]}
        self.assertIn("E101", codes)

    def test_format_and_tree_roundtrip(self) -> None:
        formatted = psefo.format(RANK_CLAIM, vocab=CITIES_VOCAB)
        self.assertIsInstance(formatted, dict)
        self.assertIn("claim beta.first", formatted["claim.psefo"])
        ast = psefo.tree(RANK_CLAIM, vocab=CITIES_VOCAB)
        self.assertEqual(ast["version"], "psefo/1")
        self.assertIn("beta.first", ast["numbers"])

    def test_recheck_clean_new_claim(self) -> None:
        report = psefo.recheck(RANK_CLAIM, {"loans": CITIES_ROWS}, vocab=CITIES_VOCAB)
        self.assertTrue(report["clean"])
        self.assertEqual(report["recheck"]["beta.first"]["status"], "new")

    def test_rlvr_oracle_single_and_batch(self) -> None:
        good = psefo.score_rlvr(RANK_CLAIM, CITIES_VOCAB, {"loans": CITIES_ROWS}, expected="true")
        self.assertTrue(good["parsed"])
        self.assertTrue(good["typed"])
        self.assertGreaterEqual(good["total"], 0.9)

        bad = "not_a_keyword ???"
        batch = psefo.score_rlvr_batch([RANK_CLAIM, bad], CITIES_VOCAB, {"loans": CITIES_ROWS}, expected="true")
        self.assertEqual(len(batch), 2)
        self.assertGreater(batch[0]["total"], batch[1]["total"])
        self.assertFalse(batch[1]["parsed"])

    def test_detect_audit_alignment_and_helpers(self) -> None:
        prose = "Beta ranked highest among 4 cities with 62% reading score. Today is sunny."
        spans = psefo.detect_claims(prose)
        self.assertGreaterEqual(len(spans), 1)
        audit = psefo.audit_prose(prose)
        self.assertGreaterEqual(audit["checkable_sentences"], 1)

        align = psefo.check_alignment("Beta is 1st highest of 4 cities by reading.", RANK_CLAIM, CITIES_VOCAB)
        self.assertTrue(align["aligned"])

        extracted = psefo.extract_block("Here is your claim:\n```psefo\nclaim a\n  1 is 1\n```\nDone.")
        self.assertEqual(extracted, "claim a\n  1 is 1")
        self.assertEqual(psefo.format_day("2026-11-18", "pt"), "18/11/2026")
        self.assertEqual(psefo.format_day("2026-11-18", "en"), "Nov. 18, 2026")
        self.assertEqual(psefo.day_in_full("2026-11-18", "pt"), "18 de novembro de 2026")

    def test_print_slot(self) -> None:
        entry = {"kind": "number", "value": 1_200_000_000, "decimals": 0}
        self.assertEqual(psefo.print_slot(entry, "in_billions 1", "pt"), "1,2 bilhão")
        with self.assertRaisesRegex(Exception, "E210"):
            psefo.print_slot(entry, "abs", "pt")

    def test_invalid_receipt_raises_psefo_error(self) -> None:
        with self.assertRaises(psefo.PsefoError):
            psefo.verify_receipt(json.dumps({"bad": "receipt"}))

    def test_v02_strict_sha_documentary_receipts_seal_and_diff(self) -> None:
        def sha256(s: str) -> str:
            return hashlib.sha256(s.encode("utf-8")).hexdigest()

        # 1 & 2: Strict dataset sha256 + non-SQL dataset
        jsonl = '{"id":1,"city":"Alfa","cases":12}\n{"id":2,"city":"Beta","cases":8}\n'
        doc_bad = f"""period y2025
  covers 2025
  name en "2025"

database "firestore-v1"
  frozen_on 2026-04-01

dataset "cases"
  source "Firestore"
  database "firestore-v1"
  rows 2
  sha256 "{"a" * 64}"
  collection "census_cases"
  rule "stage-rule-v2"

universe items
  from "cases"
  key id
  label city
  size 2
  name en "items"

measure cases
  from "cases"
  sum cases
  unit "cases"
  during y2025
  name en "cases"

claim total.cases
  cases of all items is 20
"""
        with self.assertRaises(psefo.PsefoError) as ctx:
            psefo.check(doc_bad, {"cases": jsonl})
        self.assertIn("E402", str(ctx.exception))

        # 3: Documentary claims
        filing = "Relato\u0301rio:\n  412   casos."
        doc_claims = f"""claim d.quote
  quote "Relatório: 412 casos."
  in "f1"
  text_sha256 "{sha256(filing)}"
  normalize
  offset 0

claim d.adj
  adjudication "stage-2"
  coders "alice", "bob"
  verdicts "yes", "yes"
  decision "yes"
  min_agreement 100%
"""
        res = psefo.check(doc_claims, {}, documents={"f1": filing})
        self.assertTrue(res["ok"])

        # 4: Build, sign, verify receipt
        sk = "33" * 32
        pk = psefo.derive_pubkey(sk)
        built = psefo.build_receipts(
            RANK_CLAIM,
            {"loans": CITIES_ROWS},
            vocab=CITIES_VOCAB,
            origin="baufaker.dev",
            timestamp="2026-04-01T12:00:00Z",
            secret_key_hex=sk,
        )
        rep = psefo.verify_receipt(built["receipts"]["beta.first"], pinned_pubkey=pk)
        self.assertTrue(rep["valid"])

        # 5: Seal + recheck_diff
        sealed = psefo.seal(RANK_CLAIM, {"loans": CITIES_ROWS}, vocab=CITIES_VOCAB, at="2026-04-01T12:00:00Z")
        rec = psefo.recheck(sealed["files"], {"loans": CITIES_ROWS})
        self.assertEqual(rec["recheck"]["beta.first"]["status"], "same")

        rows_v2 = [({**r, "readers": 200} if r["city"] == "Beta" else r) for r in CITIES_ROWS]
        diff = psefo.recheck_diff(RANK_CLAIM, {"loans": CITIES_ROWS}, RANK_CLAIM, {"loans": rows_v2}, vocab=CITIES_VOCAB)
        self.assertFalse(diff["clean"])
        self.assertEqual(diff["recheck"]["beta.first"]["status"], "broken")

        # 6: Hybrid PQC receipts (ML-DSA-65), PROV-DM/C2PA/Sigstore export, and alignment-gated RLVR
        hybrid = psefo.build_receipts(
            RANK_CLAIM,
            {"loans": CITIES_ROWS},
            vocab=CITIES_VOCAB,
            origin="psefia.com/py-pqc",
            timestamp="2026-12-21T09:00:00Z",
            secret_key_hex=sk,
            pq_algorithm="ml-dsa-65",
        )
        h_rec = hybrid["receipts"]["beta.first"]
        h_rep = psefo.verify_receipt(h_rec, pinned_pubkey=pk)
        self.assertTrue(h_rep["valid"])
        self.assertEqual(h_rep["pq_algorithm"], "ml-dsa-65")
        self.assertTrue(h_rep["pq_signature_valid"])
        self.assertEqual(psefo.export_receipt(h_rec, "prov-dm")["prefix"]["prov"], "http://www.w3.org/ns/prov#")
        self.assertEqual(psefo.export_receipt(h_rec, "sigstore")["kind"], "hashedrekord")

        ok_rlvr = psefo.score_rlvr_aligned(
            RANK_CLAIM, CITIES_VOCAB, "Beta is 1st highest among 4 cities without ties.", {"loans": CITIES_ROWS}
        )
        self.assertFalse(ok_rlvr["reward_hacked"])
        bad_rlvr = psefo.score_rlvr_aligned(
            RANK_CLAIM, CITIES_VOCAB, "Beta is the lowest ranked city.", {"loans": CITIES_ROWS}
        )
        self.assertTrue(bad_rlvr["reward_hacked"])
        self.assertLess(bad_rlvr["total"], 0.5)

        # 7: Multi-source Belnap FOUR adjudication + .psefo join + DerivedOp::Plus
        j_vocab = """period p
  covers 2026

universe cities
  from "c"
  join "s" on st = code prefix "st_"
  key id
  label st_name
  size 1

measure v
  from "c"
  value v
  unit "pts"
  during p

measure dv
  is v + v
  unit "pts"
"""
        j_claim = 'claim c1\n  dv of "Salvador" in cities is 20\n'
        ms = psefo.check_multi_source(
            j_claim,
            {
                "ibge": {"c": [{"id": 1, "st": "BA", "v": 10}], "s": [{"code": "BA", "name": "Salvador"}]},
                "tse": {"c": [{"id": 1, "st": "BA", "v": 25}], "s": [{"code": "BA", "name": "Salvador"}]},
            },
            vocab=j_vocab,
        )
        self.assertFalse(ms["ok"])
        self.assertEqual(ms["verdicts"]["c1"]["verdict4"], "both")

        # 8: Whole-book tables (order by + total), figures, and parametric dossiers
        book_src = """psefo report

  table of all cities order by reading desc as ranking
    en "Cities ranked"
    words city en "City"
    column reading decimals 1 en "Share"
    with total en "Total"

  figure shows reading by city as diverging
    en "City shares"
    words city en "City"

  dossier of all cities order by reading desc
    en "City profiles"
    first "Beta"
    words city en "City"
    field reading decimals 1 en "Share"

  en
    See every city.
"""
        tbls = psefo.read_tables(book_src, {"loans": CITIES_ROWS}, vocab=CITIES_VOCAB)
        self.assertEqual(len(tbls["report"][0]), 5)
        self.assertEqual(tbls["report"][0][0]["name"], "Beta")
        self.assertTrue(tbls["report"][0][4]["total"])

        figs = psefo.read_figures(book_src, {"loans": CITIES_ROWS}, vocab=CITIES_VOCAB)
        self.assertEqual(len(figs["report"][0]), 4)

        doss = psefo.read_dossiers(book_src, {"loans": CITIES_ROWS}, vocab=CITIES_VOCAB)
        self.assertEqual(len(doss["report"][0]), 4)
        self.assertEqual(doss["report"][0][0]["name"], "Beta")


if __name__ == "__main__":
    unittest.main()
