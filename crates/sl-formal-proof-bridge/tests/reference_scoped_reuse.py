"""Finite independent comparison for SLR #85. Test-only; no native/PG authority."""
from itertools import product
import sqlite3

def test_qualification():
    counts = {"hold": 0, "warm": 0, "cold": 0}
    for e,p,f,current,auth,binding,locator,identity,legacy,committed,provider in product((False, True), repeat=11):
        mode, writes, calls, admitted = "hold", 0, 0, False
        if e == p and current and auth and binding and locator and identity and legacy:
            if e and committed:
                mode, calls, admitted = "warm", int(f), f and provider
            elif not e and f and committed:
                mode, writes, calls, admitted = "cold", 1, 1, provider
        warm = all((e,p,current,auth,binding,locator,identity,legacy,committed))
        cold = all((not e,not p,f,current,auth,binding,locator,identity,legacy,committed))
        assert (mode == "warm") == warm and (mode == "cold") == cold
        assert writes == int(cold)
        assert calls == int(f and (warm or cold))
        assert admitted == (f and provider and (warm or cold))
        counts[mode] += 1
    assert counts == {"hold": 2042, "warm": 4, "cold": 2}
    print("qualification states:", sum(counts.values()), counts)

def test_scoped_pages():
    with sqlite3.connect(":memory:") as db:
        db.execute("create table donor (ref text primary key, consumer text, route text, valid integer)")
        base = [("b02","A","proof",1),("b04","A","proof",0),("b06","A","proof",1),("b08","A","proof",1)]
        hidden = [(f"b{i:02d}x","B" if i%2 else "A","proof" if i%2 else "foreign",i%2) for i in range(1,9)]
        db.executemany("insert into donor values (?,?,?,?)",base)
        def pages(limit):
            cursor, result = "", []
            while True:
                rows = db.execute("select ref, valid from donor where consumer=? and route=? and ref>? order by ref collate binary limit ?",("A","proof",cursor,limit+1)).fetchall()
                page = rows[:limit]
                nxt = page[-1][0] if len(rows)>limit else None
                result.append((tuple(r for r,v in page if v),tuple(r for r,v in page if not v),len(page),nxt))
                if nxt is None:
                    return tuple(result)
                cursor = nxt
        baseline = {n:pages(n) for n in range(1,6)}
        comparisons = 0
        for bits in product((False,True),repeat=len(hidden)):
            db.execute("delete from donor")
            db.executemany("insert into donor values (?,?,?,?)",base+[r for r,b in zip(hidden,bits) if b])
            for n in baseline:
                assert pages(n) == baseline[n]
                comparisons += 1
        assert comparisons == 1280
        wrong = db.execute("select ref,consumer from donor where route=? order by ref limit 2",("proof",)).fetchall()
        assert any(c == "B" for _,c in wrong)
        print("scoped page transcripts:",comparisons,"negative control:",wrong)

if __name__ == "__main__":
    test_qualification()
    test_scoped_pages()
