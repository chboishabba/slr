"""Local transport-integrity unit tests; no PG, Lean or authority required."""
import tempfile
from unittest.mock import patch
import unittest
from pathlib import Path
from run_gwb_multiview_closure import (GOLDEN_TRANSPORT_FILES, check_transport,
                                      put, transport_digests, numeric_selected)

class TransportTests(unittest.TestCase):
    def test_exact_transfer_and_mutation(self):
        with tempfile.TemporaryDirectory() as d:
            a=Path(d)
            for name in GOLDEN_TRANSPORT_FILES:
                (a/name).write_text(name,encoding="utf-8")
            v={"edition":"en","source_sha256":"source","parser_run_ref":"parser",
               "source_revision_ref":"revision"}
            t=dict(v,schema="slr.gwb-golden-transport.v1",files=transport_digests(a),
                   referee_authority_paid=False)
            put(a/"golden-transport.json",t)
            self.assertEqual(check_transport(a,v),t)
            with self.assertRaises(ValueError):
                check_transport(a,dict(v,edition="es"))
            (a/"wrong-edition.log.stderr").write_text("foreign control",encoding="utf-8")
            with self.assertRaises(ValueError):
                check_transport(a,v)
            (a/"wrong-edition.log.stderr").unlink()
            with self.assertRaises(OSError):
                check_transport(a,v)

class NumericStageTests(unittest.TestCase):
    def test_preflight_does_not_need_golden_or_write(self):
        v={"edition":"en","predicate_span":[0,6],"predicate":"served",
           "source_revision_ref":"rev","parser_run_ref":"parser","source_sha256":"digest"}
        inverse={"status":"unique_checked_candidate","truncated":False,"source_revision_ref":"rev",
                 "parser_run_constraint":"parser","source_sha256":"digest","source_start_char":0,
                 "source_end_char":6,"literal":"served","world_truth_paid":False,"writes_database":False,
                 "candidates":[{"parser_run_ref":"parser","batch_ref":"batch"}]}
        plan={"source_revision_ref":"rev","original_parser_run_ref":"parser",
              "canonical_source_sha256":"digest","document_ref":"document:sha256:digest",
              "numeric_run_ref":"numeric"}
        with tempfile.TemporaryDirectory() as d:
            with patch("run_gwb_multiview_closure.native",side_effect=[inverse,plan]) as owner:
                row=numeric_selected(v,"served",Path(d),False,1)
                self.assertEqual(owner.call_count,2)
                self.assertEqual(row["run"],"numeric")
                self.assertNotIn("indexed_member_ref",row)
                self.assertEqual(row["packet_digest"],"native-numeric-chart:missing")
            with patch("run_gwb_multiview_closure.native") as owner:
                with self.assertRaises(ValueError):
                    numeric_selected(v,"wrong!",Path(d),False,1)
                owner.assert_not_called()

class FamilyHandoffTests(unittest.TestCase):
    def test_expected_provenance_extension_only(self):
        from gwb_office_attachment import bind_family
        attachments=[]
        sources=[]
        for i,e in enumerate(("en","simple","es")):
            o={"observation_ref":f"original:{i}","source_revision_ref":f"revision:{i}",
               "provenance_refs":["source"],"role_bindings":[]}
            a={"edition":e,"batch_ref":f"batch:{i}","observation":o}
            attachments.append(a)
            current=dict(o,observation_ref=f"checked-pnf-observation:sha256:{i}",
                         provenance_refs=[f"batch:{i}","native-pnf-existing-run","source"])
            sources.append({"selector_ref":f"selector:{i}","observation":current})
        family={"family_ref":"family","projection":{"consumer_ref":"consumer","sources":sources}}
        h=bind_family(family,attachments)
        self.assertEqual(h["views"][0]["discovery_observation_ref"],"original:0")
        self.assertEqual(h["views"][0]["observation"],sources[0]["observation"])
        sources[0]["observation"]["role_bindings"]=["mutated"]
        with self.assertRaises(ValueError):
            bind_family(family,attachments)

if __name__=="__main__":
    unittest.main()
