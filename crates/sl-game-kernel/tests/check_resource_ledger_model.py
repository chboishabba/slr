"""Independent finite model control; not a native game implementation or Rust receipt."""
import collections
import random

r = random.Random(369)
ops = accepted = refused = removed = reservations = reuses = 0
for trial in range(256):
    cap = r.randrange(64, 2048)
    reserve = local = shared = peak = 0
    refs, owners = {}, {}
    next_owner = 0
    for j in range(256):
        op = r.randrange(4)
        old = (local, shared, reserve, peak, refs.copy(), owners.copy())
        if op < 2:
            addresses = r.sample(range(40), r.randrange(0, 7))
            alloc = {a: (refs[a][0] if a in refs else r.randrange(1, 129)) for a in addresses}
            own = r.randrange(1, 150)
            marginal = own + sum(v for a, v in alloc.items() if a not in refs)
            reference = reserve + sum(x[0] for x in owners.values()) + own + sum(
                (dict((a, v) for _, inv in owners.values() for a, v in inv.items()) | alloc).values()
            )
            assert (local + shared + reserve + marginal <= cap) == (reference <= cap)
            if reference <= cap:
                local += own
                for a, v in alloc.items():
                    if a in refs:
                        refs[a] = (v, refs[a][1] + 1)
                        reuses += 1
                    else:
                        refs[a] = (v, 1)
                        shared += v
                owners[next_owner] = (own, alloc)
                next_owner += 1
                accepted += 1
            else:
                refused += 1
                assert old == (local, shared, reserve, peak, refs, owners)
        elif op == 2 and owners:
            k = r.choice(list(owners))
            own, alloc = owners.pop(k)
            local -= own
            for a, v in alloc.items():
                n = refs[a][1] - 1
                if n:
                    refs[a] = (v, n)
                else:
                    del refs[a]
                    shared -= v
            removed += 1
        else:
            n = r.randrange(0, cap + 1)
            reservations += 1
            if n + local + shared <= cap:
                reserve = n
            else:
                refused += 1
                assert old == (local, shared, reserve, peak, refs, owners)
        peak = max(peak, local + shared + reserve)
        expect, counts = {}, collections.Counter()
        for own, inv in owners.values():
            for a, v in inv.items():
                if a in expect:
                    assert expect[a] == v
                expect[a] = v
                counts[a] += 1
        assert local == sum(x[0] for x in owners.values())
        assert shared == sum(expect.values())
        assert refs == {a: (v, counts[a]) for a, v in expect.items()}
        assert 0 <= local + shared + reserve <= peak <= cap
        ops += 1
print(dict(operations=ops, accepted_additions=accepted, refusals=refused,
           retirements=removed, reservation_attempts=reservations, shared_references=reuses))
