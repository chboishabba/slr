"""Local transport-integrity unit tests; no PG, Lean or authority required."""
import tempfile
import unittest
from pathlib import Path
from run_gwb_multiview_closure import (GOLDEN_TRANSPORT_FILES, check_transport,
                                      put, transport_digests)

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

if __name__=="__main__":
    unittest.main()
