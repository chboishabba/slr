"""Independent finite reference for registered work -> factory; not native PG conformance."""
from itertools import product, permutations
import hashlib
import json
import sqlite3


def application_tests():
    # Domain policy and exact four-coordinate application selector. Pair route
    # has its own independent native reciprocal predicate, not a JMD downgrade.
    counts = {"hold": 0, "legacy": 0, "selected": 0, "pair": 0}
    for domain, selection, modern_row, exact_product, exact_candidate, exact_work, exact_readset, exact_premise, role, current, pair_anchor in product(
        range(3), *[(False, True)] * 10
    ):
        ready = exact_premise and role and current
        result = "hold"
        if ready:
            if domain == 0 and not selection and not modern_row:
                result = "legacy"
            if domain == 1 and selection and modern_row and all((exact_product, exact_candidate, exact_work, exact_readset)):
                result = "selected"
            if domain == 2 and not selection and pair_anchor:
                result = "pair"
        backward = {
            "legacy": ready and domain == 0 and not selection and not modern_row,
            "selected": ready and domain == 1 and selection and modern_row and exact_product and exact_candidate and exact_work and exact_readset,
            "pair": ready and domain == 2 and not selection and pair_anchor,
        }
        assert (result != "hold") == any(backward.values())
        assert all((result == k) == v for k, v in backward.items())
        assert not (domain == 1 and not selection and result != "hold")
        counts[result] += 1
    assert sum(counts.values()) == 3072
    return counts


def gate_tests():
    counts = {"hold": 0, "orient": 0, "admit": 0, "dispatch": 0}
    for gate, phase, campaign, scope, frontier, context, targets, key, proposal, admission in product(
        ("orient", "admit", "dispatch"), ("ready", "pending", "other"), *[(False, True)] * 8
    ):
        base = campaign and scope and frontier and context and targets
        passed = False
        if base:
            if gate == "orient":
                passed = phase == "ready"
            elif gate == "admit":
                passed = phase == "ready" and key
            else:
                passed = phase == "pending" and key and proposal and admission
        expected = (base and phase == "ready" and (gate == "orient" or (gate == "admit" and key))) or (
            base and gate == "dispatch" and phase == "pending" and key and proposal and admission)
        assert passed == expected
        assert not (gate == "dispatch" and phase != "pending" and passed)
        counts[gate if passed else "hold"] += 1
    assert sum(counts.values()) == 2304
    return counts


def incidence_tests():
    # A small SQL analogue of the existing sealed-view and demand join. All
    # deliberately foreign/closed/crossed pairs are outside the selected set.
    base = [
        ("w1", "A", "G", "O", "r1", "p1", 1),
        ("w2", "A", "G", "O", "r2", "p2", 1),
    ]
    hidden = [
        ("h1", "B", "G", "O", "r1", "p1", 1),
        ("h2", "A", "H", "O", "r1", "p1", 1),
        ("h3", "A", "G", "X", "r1", "p1", 1),
        ("h4", "A", "G", "O", "r1", "p2", 1),
        ("h5", "A", "G", "O", "r2", "p1", 1),
        ("h6", "A", "G", "O", "r1", "p1", 0),
        ("h7", "A", "G", "O", "r3", "p3", 1),
        ("h8", "A", "G", "O", "r4", "p4", 1),
    ]
    targets = [("r1", "p1"), ("r2", "p2")]
    def stamp(rows, frontier="frontier-1"):
        return hashlib.sha256(json.dumps(["A", "G", "O", frontier, sorted(rows)], separators=(",", ":")).encode()).hexdigest()
    with sqlite3.connect(":memory:") as db:
        db.execute("create table sealed(work text primary key, consumer text, campaign text, operation text, residual text, proposition text, is_open integer)")
        db.execute("create table targets(residual text, proposition text, primary key(residual, proposition))")
        db.executemany("insert into targets values (?,?)", targets)
        def query():
            return db.execute("select w.work,w.residual,w.proposition from sealed w join targets t on w.residual=t.residual and w.proposition=t.proposition where w.consumer='A' and w.campaign='G' and w.operation='O' and w.is_open=1 order by w.work").fetchall()
        expected = [("w1", "r1", "p1"), ("w2", "r2", "p2")]
        checks = 0
        for bits in product((False, True), repeat=len(hidden)):
            rows = base + [r for r,b in zip(hidden,bits) if b]
            for order in (rows, list(reversed(rows))):
                db.execute("delete from sealed")
                db.executemany("insert into sealed values (?,?,?,?,?,?,?)", order)
                actual = query()
                assert actual == expected and stamp(actual) == stamp(expected)
                checks += 1
        # Mutation of a selected work or frontier changes the projected input.
        db.execute("update sealed set is_open=0 where work='w1'")
        assert query() == [expected[1]] and stamp(query()) != stamp(expected)
        assert stamp(expected, "frontier-2") != stamp(expected)
        # Negative control: matching residual and proposition separately creates
        # crossed pairs absent from the original target relation.
        wrong = db.execute("select work from sealed where consumer='A' and campaign='G' and operation='O' and is_open=1 and residual in (select residual from targets) and proposition in (select proposition from targets) order by work").fetchall()
        assert ("h4",) in wrong and ("h5",) in wrong
    assert checks == 512
    return checks, wrong


if __name__ == "__main__":
    print("application states:", application_tests())
    print("factory gate states:", gate_tests())
    print("exact incidence transcript comparisons and crossed-pair negative control:", incidence_tests())
