#!/usr/bin/env python3
"""Checkpointed real-source multiview acceptance. No new semantic engine.

Default: export exactly one persisted parser run, reproject and kernel-check
all editions, reopen the candidate predicate and numeric plan. --commit
additionally publishes bounded numeric prefix packets and runs the existing
native family and context capsule owner. Missing proofs remain a HOLD (3).
"""
from __future__ import annotations
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys

from bind_gwb_native_receipt import bind
from gwb_office_attachment import attach, bind_family

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "artifacts/gwb/multiview-native"
ACQ = BASE / "acquired"
LIMIT = int(os.environ.get("GWB_TIMEOUT_SECONDS", "90"))
BIN = Path(os.environ.get("SLR_NATIVE_EXECUTABLE", str(ROOT / "target/debug/sensiblaw"))).resolve()

def load(p):
    return json.loads(p.read_bytes())

def put(p, data):
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(p.suffix + ".tmp")
    tmp.write_text(json.dumps(data, ensure_ascii=False, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    tmp.replace(p)

def require(ok, reason):
    if not ok:
        raise ValueError(reason)

def command(args, log, *, cwd=ROOT, timeout=LIMIT, env=None, allowed=(0,)):
    log.parent.mkdir(parents=True, exist_ok=True)
    try:
        p = subprocess.run([str(a) for a in args], cwd=cwd, env=env, capture_output=True, timeout=timeout)
        log.write_bytes(p.stdout)
        log.with_suffix(log.suffix + ".stderr").write_bytes(p.stderr)
    except subprocess.TimeoutExpired as exc:
        log.write_bytes(exc.stdout or b"")
        log.with_suffix(log.suffix + ".stderr").write_bytes(exc.stderr or b"")
        raise RuntimeError(f"timeout at {log.name}") from exc
    if p.returncode not in allowed:
        raise RuntimeError(f"exit {p.returncode}: {log.name}")
    return p

def native(args, path):
    p = command([BIN, *args], path)
    result = json.loads(p.stdout)
    require(isinstance(result, dict), "native owner did not return object")
    return result

def projection_module(lean):
    spec = importlib.util.spec_from_file_location("existing_gwb_projection", lean / "tools/gwb_article_proof.py")
    require(spec is not None and spec.loader is not None, "missing existing JMD projection")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module

def source_coordinates(v, manifest):
    matches = [s for s in manifest["sources"] if s["edition"] == v["edition"]]
    require(len(matches) == 1, "ambiguous source edition")
    s = matches[0]
    require(s["source_revision_ref"] == v["source_revision_ref"]
            and s["canonical_sha256"] == v["source_sha256"]
            and s["active_exact_parser_run_ref"] == v["parser_run_ref"],
            "source ledger / active parser coordinate mismatch")
    raw_path = ACQ / f"{v['edition']}-canonical.txt"
    raw = raw_path.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == v["source_sha256"], "canonical SHA mismatch")
    return s, raw_path, raw.decode("utf-8")

def export_view(v, manifest, module, out):
    edition = v["edition"]
    s, raw_path, text = source_coordinates(v, manifest)
    a = out / edition
    a.mkdir(parents=True, exist_ok=True)
    source = a / "slr-record.json"
    projection = a / "article-candidates.json"
    receipt = a / "indexed-world-fibre.json"
    receipt.unlink(missing_ok=True)
    (a / "golden-transport.json").unlink(missing_ok=True)
    source.unlink(missing_ok=True)
    projection.unlink(missing_ok=True)
    title, revid = s["source_ref"].split(":")[3], s["source_ref"].rsplit(":", 1)[1]
    command([sys.executable, ROOT / "tools/export_native_jmd_inputs.py",
             "--revision", v["source_revision_ref"], "--parser-run", v["parser_run_ref"],
             "--source", raw_path, "--output", source, "--language", edition, "--title", title,
             "--revid", revid], a / "export.log")
    record = load(source)
    require(record["parser_receipt"]["parser_run_ref"] == v["parser_run_ref"], "wrong parser export")
    old = load(ACQ / f"{edition}-article-candidates.json")
    require(old["source_text_sha256"] == v["source_sha256"], "section donor mismatch")
    projected = module.derive_projection(record, text, old["sections"])
    require(projected.get("projection_policy") == "native-multilingual-syntax-v2", "wrong projection policy")
    put(projection, projected)

def check_export(v, manifest, out):
    s, raw_path, text = source_coordinates(v, manifest)
    a = out / v["edition"]
    source, projection = a / "slr-record.json", a / "article-candidates.json"
    record, projected = load(source), load(projection)
    require(record["parser_receipt"]["parser_run_ref"] == v["parser_run_ref"]
            and record["revision_ref"] == v["source_revision_ref"]
            and record["manifestation"]["source_text_sha256"] == v["source_sha256"],
            "transferred source/parser coordinate mismatch")
    require(projected["projection_policy"] == "native-multilingual-syntax-v2"
            and projected["source_text_sha256"] == v["source_sha256"], "transferred projection mismatch")
    return s, raw_path, text, source, projection

GOLDEN_TRANSPORT_FILES = ("slr-record.json", "article-candidates.json",
                          "indexed-world-fibre.json", "lean.log", "wrong-edition.log.stderr")

def transport_digests(a):
    return {name: hashlib.sha256((a/name).read_bytes()).hexdigest()
            for name in GOLDEN_TRANSPORT_FILES}

def check_transport(a, v):
    t=load(a/"golden-transport.json")
    require(t["schema"]=="slr.gwb-golden-transport.v1"
            and t["edition"]==v["edition"] and t["source_sha256"]==v["source_sha256"]
            and t["parser_run_ref"]==v["parser_run_ref"]
            and t["source_revision_ref"]==v["source_revision_ref"]
            and t["files"]==transport_digests(a)
            and t["referee_authority_paid"] is False, "golden transport digest or scope mismatch")
    return t

def golden_view(v, manifest, lean, out):
    edition = v["edition"]
    s, raw_path, text, source, projection = check_export(v, manifest, out)
    a = out / edition
    receipt = a / "indexed-world-fibre.json"
    receipt.unlink(missing_ok=True)
    (a/"golden-transport.json").unlink(missing_ok=True)
    title = s["source_ref"].split(":")[3]
    p = command(["lake", "env", "lean", "--run", "tools/IndexedWorldFibreRunner.lean", "--edition", edition,
                 "Q207", title.replace("_", " "), raw_path, source, projection,
                 ACQ / "Q207-EntityData.json", receipt, ACQ / "properties.txt"],
                a / "lean.log", cwd=lean)
    require(b"INDEXED_WORLD_FIBRE_KERNEL_OK" in p.stdout, "missing kernel acceptance marker")
    require(load(receipt)["schema"] == "slr.jmd-indexed-world-fibre-receipt.v2", "expected edition-aware kernel receipt")
    wrong = a / "wrong-edition-receipt.json"
    wrong.unlink(missing_ok=True)
    control = command(["lake", "env", "lean", "--run", "tools/IndexedWorldFibreRunner.lean",
                       "--edition", "simple" if edition == "en" else "en", "Q207", title.replace("_", " "),
                       raw_path, source, projection, ACQ / "Q207-EntityData.json", wrong, ACQ / "properties.txt"],
                      a / "wrong-edition.log", cwd=lean, allowed=(1,))
    require(not wrong.exists() and b"INDEXED_WORLD_FIBRE_REJECTED" in control.stderr, "wrong-edition rejection not established")
    # Record the exact transferred bytes only after both controls succeed.
    # This is a transport integrity record, not referee authentication.
    lean_head=command(["git","rev-parse","HEAD"],a/"lean-head.log",cwd=lean).stdout.decode().strip()
    require(len(lean_head)==40 and all(ch in "0123456789abcdef" for ch in lean_head),"invalid golden checkout HEAD")
    put(a/"golden-transport.json",{"schema":"slr.gwb-golden-transport.v1",
        "edition":edition,"source_sha256":v["source_sha256"],"parser_run_ref":v["parser_run_ref"],
        "source_revision_ref":v["source_revision_ref"],"lean_head":lean_head,
        "files":transport_digests(a),"referee_authority_paid":False})
    return reopen_golden_view(v, manifest, out)

def reopen_golden_view(v, manifest, out):
    edition = v["edition"]
    _, _, text, source, projection = check_export(v, manifest, out)
    a = out / edition
    receipt = a / "indexed-world-fibre.json"
    check_transport(a,v)
    require(load(receipt)["schema"] == "slr.jmd-indexed-world-fibre-receipt.v2", "wrong golden receipt version")
    require(b"INDEXED_WORLD_FIBRE_KERNEL_OK" in (a / "lean.log").read_bytes(), "missing transferred kernel marker")
    require(not (a / "wrong-edition-receipt.json").exists()
            and b"INDEXED_WORLD_FIBRE_REJECTED" in (a / "wrong-edition.log.stderr").read_bytes(),
            "missing transferred edition negative control")
    bound = bind(edition, receipt, source_record=source, projection_record=projection)
    put(a / "bound-receipt.json", bound)
    # Transport readback is not a new independent verifier run.
    return (text, source, projection, receipt, bound)

def numeric_selected(v, text, out, commit, max_steps):
    """Native-only exact occurrence and chart; no indexed proof or family."""
    a,b = v["predicate_span"]
    literal = v["predicate"]
    require(0 <= a < b <= len(text) and text[a:b] == literal, "wrong original predicate span")
    if "clause_span" in v:
        c,d = v["clause_span"]
        require(0 <= c <= a < b <= d <= len(text) and text[c:d] == v["clause"], "wrong original clause inverse")
    rev, parser, sha = v["source_revision_ref"], v["parser_run_ref"], v["source_sha256"]
    inverse = native(["relational-family","discover-checked-predicate",rev,sha,str(a),str(b),literal,parser],
                     out / "checked-inverse.json")
    require(inverse.get("status") == "unique_checked_candidate" and inverse.get("truncated") is False
            and inverse.get("source_revision_ref") == rev and inverse.get("parser_run_constraint") == parser
            and inverse.get("source_sha256") == sha and inverse.get("source_start_char") == a
            and inverse.get("source_end_char") == b and inverse.get("literal") == literal
            and inverse.get("world_truth_paid") is False and inverse.get("writes_database") is False
            and len(inverse.get("candidates", [])) == 1, "checked inverse unavailable or misbound")
    cand = inverse["candidates"][0]
    require(cand["parser_run_ref"] == parser, "foreign candidate parser")
    plan = native(["numeric-pnf-native","plan",rev,parser], out / "numeric-plan.json")
    require(plan["source_revision_ref"] == rev and plan["original_parser_run_ref"] == parser
            and plan["canonical_source_sha256"] == sha and plan["document_ref"] == f"document:sha256:{sha}",
            "numeric plan binding mismatch")
    row = {"edition": v["edition"], "revision": rev, "parser_run_ref": parser, "run": plan["numeric_run_ref"],
           "document": plan["document_ref"], "batches": [cand["batch_ref"]],
           "snapshot": "native-numeric-chart:missing", "packet_digest": "native-numeric-chart:missing"}
    if not commit:
        return row
    publication = out / "packet-publication.json"
    # Reuse an existing exact publication only after native current readback.
    # A failed/truncated command log is a hold; no fabricated packet coordinates.
    if publication.exists():
        packet = load(publication)
    else:
        for step in range(max_steps):
            part = native(["numeric-pnf-native","compile-prefix",rev,parser,str(a),"64","--commit"],
                          out / f"numeric-step-{step:03d}.json")
            require(part["numeric_run_ref"] == row["run"] and part["original_source_sha256"] == sha
                    and part["original_source_revision_ref"] == rev and part["original_parser_run_ref"] == parser
                    and part["historical_truth_paid"] is False, "foreign numeric publication")
            if (part["sentence_jobs_remaining"] == 0 and part["exact_parser_sentence_receipts"]
                    and not any(x.startswith("original_numeric_parser_sentence_bootstrap_pending:") for x in part["residuals"])):
                break
        else:
            raise ValueError("bounded prefix compile still held; persisted steps can be reopened")
        # Write only a valid JSON native receipt to the reusable checkpoint.
        packet = native(["numeric-pnf-native","publish-relation-prefix",rev,parser,str(a),str(b),literal,"--commit"],
                        out / "packet-publication-attempt.json")
        put(publication,packet)
    require(packet["source_revision_ref"] == rev and packet["parser_run_ref"] == parser
            and packet["source_sha256"] == sha and packet["numeric_run_ref"] == row["run"]
            and packet["document_ref"] == row["document"] and packet["selected_span"] == [a,b]
            and packet["selected_literal"] == literal and packet["world_truth_paid"] is False,
            "packet publication binding mismatch")
    require(packet["selected_predicate_count"] > 0, "selected predicate absent from numeric grammar")
    row.update(snapshot=packet["snapshot_ref"], packet_digest=packet["packet_sha256"])
    reopened = native(["numeric-pnf-native","relation-reopen",row["run"],row["document"],
                       row["snapshot"],row["packet_digest"]], out / "packet-reopened.json")
    require(reopened["exact_persisted_packet_readback"] and reopened["writes_database"] is False
            and reopened["packet_sha256"] == row["packet_digest"]
            and reopened["packet"]["comparison"]["source_revision_ref"] == rev
            and reopened["packet"]["comparison"]["parser_run_ref"] == parser, "packet reopen mismatch")
    return row

def selected(v, view, out, commit, max_steps):
    text, source, projection, receipt, bound = view
    a,b = v["predicate_span"]
    literal = v["predicate"]
    matches = [e for e in bound["inventory"]["article_lanes"]["event_candidates"]
               if (e["predicate"]["start_char"], e["predicate"]["end_char"], e["predicate"]["surface"]) == (a,b,literal)]
    require(len(matches) == 1, f"indexed predicate multiplicity={len(matches)}")
    row = numeric_selected(v,text,out,commit,max_steps)
    row.update(receipt_path=str(receipt),source_record_path=str(source),
               projection_path=str(projection),indexed_member_ref=matches[0]["event_candidate_ref"])
    return row

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--lean-root", type=Path)
    ap.add_argument("--stage", choices=("full", "export", "golden", "numeric", "native"), default="full",
                    help="export on PG host, golden on Lean host, numeric independently on PG host, native joins both; transfer same --out directory")

    ap.add_argument("--out", type=Path, default=BASE / "office-multiview-local")
    ap.add_argument("--commit", action="store_true")
    ap.add_argument("--max-steps", type=int, default=32)
    args=ap.parse_args()
    require(1 <= args.max_steps <= 128, "invalid step limit")
    lean = args.lean_root.resolve() if args.lean_root else None
    out = args.out.resolve()
    require(args.stage in ("numeric","native") or lean is not None, "--lean-root required for this stage")
    require(not args.commit or args.stage in ("full","numeric","native"), "--commit only for numeric/native/full stage")
    if args.stage in ("full","numeric","native"):
        require(BIN.is_file(), "build native sensiblaw CLI first")
    if args.commit and args.stage in ("full","native"):
        for key in ("GWB_VIEW_CONSUMER_REF","GWB_VIEW_QUERY_REF","GWB_VIEW_ACCESS_REF"):
            require(os.environ.get(key), f"explicit {key} required")
    manifest=load(BASE / "native-acquisition-manifest-v1.json")
    cohort=load(BASE / "gwb-office-query-candidate-cohort-v1.json")
    negative=load(BASE / "gwb-native-view-inputs-v1.json")
    module=projection_module(lean) if args.stage in ("export","full") else None
    summary={"schema":"slr.gwb-multiview-local-campaign.v1","commit_requested":args.commit,
             "stage":args.stage,"views":[],"cohorts":{},"semantic_alignment_paid":False,"world_truth_paid":False}
    # Stage-specific receipt; a transferred run must not overwrite prior stage receipts.
    summary_path=out / ("campaign.json" if args.stage in ("full","native") else f"{args.stage}-campaign.json")
    if args.stage == "export":
        for v in cohort["views"]:
            row={"edition":v["edition"]}
            summary["views"].append(row)
            try:
                export_view(v,manifest,module,out/"views")
                check_export(v,manifest,out/"views")
                row["status"]="exact_export_ready"
            except (ValueError,RuntimeError,OSError,KeyError) as exc:
                row.update(status="held",reason=str(exc))
            put(summary_path,summary)
        print(json.dumps(summary,indent=2))
        return 0 if len(summary["views"])==3 and all(v["status"]=="exact_export_ready" for v in summary["views"]) else 3
    if args.stage=="numeric":
        # This lane is independent of Colab and does not construct a family.
        # Numeric and later native stage share exact publication checkpoints.
        summary.update(candidate_only=True,indexed_meet_paid=False,
                       referee_authority_paid=False,family_created=False)
        rows={"positive":[],"negative":[]}
        for v in cohort["views"]:
            edition=v["edition"]
            result={"edition":edition,"stages":{}}
            summary["views"].append(result)
            try:
                _,_,text=source_coordinates(v,manifest)
                old=next(x for x in negative if x["edition"]==edition)
                neg=dict(v,predicate=old["selected_literal"],predicate_span=old["selected_span"])
                neg.pop("clause",None);neg.pop("clause_span",None)
                for name,selection in (("positive",v),("negative",neg)):
                    try:
                        row=numeric_selected(selection,text,out/name/edition,args.commit,args.max_steps)
                        rows[name].append(row)
                        result["stages"][name]="packet_reopened" if args.commit else "checked_inverse_and_plan"
                    except (ValueError,RuntimeError,OSError,KeyError) as exc:
                        result["stages"][name]={"held":str(exc)}
                    put(summary_path,summary)
            except (ValueError,RuntimeError,OSError,KeyError,StopIteration) as exc:
                result["stages"]["source"]={"held":str(exc)}
            put(summary_path,summary)
        for name,members in rows.items():
            put(out/name/"numeric-view-inputs.json",members)
            summary["cohorts"][name]=("numeric_packets_reopened" if args.commit else "read_only_preflight_ready") if len(members)==3 else "held_incomplete_views"
        put(summary_path,summary)
        print(json.dumps(summary,indent=2))
        return 0 if all(len(members)==3 for members in rows.values()) else 3
    try:
        if args.stage in ("full","golden"):
            (out/"controlled-office.log").unlink(missing_ok=True)
            command(["lake", "env", "lean", "--run", "tools/GwbMultilingualOfficeRunner.lean",
                 *(ACQ / f"{e}-canonical.txt" for e in ("en", "simple", "es"))],
                out / "controlled-office.log", cwd=lean)
        evaluation=load(out/"controlled-office.log")
        require(evaluation["schema"]=="slr.gwb-controlled-office-evaluation.v1"
                and evaluation["bounded_rule_only"] is True and evaluation["world_truth_paid"] is False
                and evaluation["referee_authority_paid"] is False, "invalid controlled office receipt")
        summary["controlled_office_rule"] = "bounded_rule_evaluated_no_referee_authority"
    except (ValueError, RuntimeError, OSError, KeyError) as exc:
        summary["controlled_office_rule"] = {"held": str(exc)}
    try:
        command([sys.executable, ROOT / "tools/inspect_abstract_constructor.py"],
                out / "abstract-constructor.json")
        summary["abstract_constructor"] = "structural_inventory_only_signature_interpretation_held"
    except (ValueError, RuntimeError, OSError, KeyError) as exc:
        summary["abstract_constructor"] = {"held": str(exc)}
    if args.stage=="golden":
        for v in cohort["views"]:
            row={"edition":v["edition"]}
            summary["views"].append(row)
            try:
                golden_view(v,manifest,lean,out/"views")
                row["status"]="kernel_accepted"
            except (ValueError,RuntimeError,OSError,KeyError) as exc:
                row.update(status="held",reason=str(exc))
            put(summary_path,summary)
        print(json.dumps(summary,indent=2))
        return 0 if len(summary["views"])==3 and all(v["status"]=="kernel_accepted" for v in summary["views"]) and isinstance(summary["controlled_office_rule"],str) else 3
    attachments=[]
    (out/"positive"/"referee-handoff.json").unlink(missing_ok=True)
    for v in cohort["views"]:
        (out/"positive"/v["edition"]/"office-attachment.json").unlink(missing_ok=True)
    # Always emit the per-view failures, even if another edition is held.
    rows={"positive":[], "negative":[]}
    for v in cohort["views"]:
        edition=v["edition"]
        result={"edition":edition,"stages":{}}
        summary["views"].append(result)
        try:
            if args.stage=="full":
                export_view(v,manifest,module,out/"views")
                view=golden_view(v,manifest,lean,out/"views")
            else:
                view=reopen_golden_view(v,manifest,out/"views")
            result["stages"]["projection"]="kernel_accepted" if args.stage=="full" else "kernel_receipt_reopened"
        except (ValueError, RuntimeError, OSError, KeyError) as exc:
            result["stages"]["projection"]={"held":str(exc)}
            put(summary_path,summary)
            continue
        old=next(x for x in negative if x["edition"]==edition)
        neg=dict(v,predicate=old["selected_literal"],predicate_span=old["selected_span"])
        neg.pop("clause",None); neg.pop("clause_span",None)
        for name,selection in (("positive",v),("negative",neg)):
            try:
                row=selected(selection,view,out/name/edition,args.commit,args.max_steps)
                rows[name].append(row)
                result["stages"][name]="packet_reopened" if args.commit else "checked_inverse_and_plan"
                if name=="positive":
                    # A semantic attachment hold must not suppress the native
                    # comparison family or its candidate context capsule.
                    try:
                        evaluation_path=out/"controlled-office.log"
                        attached=attach(v,row,load(evaluation_path),load(out/name/edition/"checked-inverse.json"),
                                        load(Path(row["receipt_path"])),evaluation_path)
                        put(out/name/edition/"office-attachment.json",attached)
                        attachments.append(attached)
                        result["stages"]["office_attachment"]="candidate_ready"
                    except (ValueError,RuntimeError,OSError,KeyError) as exc:
                        result["stages"]["office_attachment"]={"held":str(exc)}
            except (ValueError, RuntimeError, OSError, KeyError) as exc:
                result["stages"][name]={"held":str(exc)}
        put(summary_path,summary)
    for name,members in rows.items():
        target=out/name/"view-inputs.json"
        put(target,members)
        if len(members)!=3:
            summary["cohorts"][name]="held_incomplete_views"
        elif not args.commit:
            summary["cohorts"][name]="read_only_preflight_ready"
        else:
            env=dict(os.environ,GWB_NATIVE_VIEW_INPUTS_JSON=str(target),
                     GWB_MULTIVIEW_OUT=str(out/name/"family"))
            # Negative control must never consume the positive proof evidence.
            if name=="negative":
                env.pop("GWB_VIEW_PAIR_EVIDENCE_JSON",None)
                if os.environ.get("GWB_NEGATIVE_CONSUMER_REF"):
                    env["GWB_VIEW_CONSUMER_REF"]=os.environ["GWB_NEGATIVE_CONSUMER_REF"]
                if os.environ.get("GWB_NEGATIVE_QUERY_REF"):
                    env["GWB_VIEW_QUERY_REF"]=os.environ["GWB_NEGATIVE_QUERY_REF"]
            try:
                p=command(["bash",ROOT/"scripts/run_gwb_multiview_native.sh","--commit"],
                          out/name/"family.log",env=env,timeout=None,allowed=(0,3))
                if name=="negative" and p.returncode==0:
                    raise ValueError("negative control unexpectedly reported authenticated parity")
                summary["cohorts"][name]="bounded_parity_reported" if p.returncode==0 else "held_or_partial"
                journey_path=out/name/"family"/"journey.json"
                if journey_path.exists():
                    family=load(journey_path)["family"]
                    require(family["projection"]["consumer_ref"]==env["GWB_VIEW_CONSUMER_REF"]
                            and len(family["projection"]["directed_comparisons"])==6,
                            "current cohort identity/comparison count mismatch")
                    summary.setdefault("native_families",{})[name]=family["family_ref"]
                if name=="positive" and journey_path.exists():
                    if len(attachments)==3:
                        handoff=bind_family(family,attachments)
                        put(out/name/"referee-handoff.json",handoff)
                        summary["referee_handoff"]="candidate_ready"
                    else:
                        summary["referee_handoff"]={"held":"incomplete office attachments","count":len(attachments)}
            except (ValueError,RuntimeError,OSError) as exc:
                summary["cohorts"][name]={"held":str(exc)}
        put(summary_path,summary)
    print(json.dumps(summary,indent=2))
    # This is an implementation/acceptance campaign, not a historical proof.
    # Abstract acquisition is an independent campaign, never a gate on
    # ordinary prose/KB native source preflight.
    return 0 if not args.commit and all(x=="read_only_preflight_ready" for x in summary["cohorts"].values()) else 3

if __name__=="__main__":
    raise SystemExit(main())
