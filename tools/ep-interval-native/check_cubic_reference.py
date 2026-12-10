"""Independent public arithmetic controls for selected order-three fibres.
No Rust/V3/Lean acceptance or field selection claim.
"""
from itertools import product
from math import gcd, isqrt, lcm, prod


def chart(q, radices, generators):
    rows = {}
    for digits in product(*(range(m) for m in radices)):
        a = prod(pow(g, j, q) for g, j in zip(generators, digits)) % q
        assert a not in rows
        rows[a] = digits
    assert set(rows) == {a for a in range(q) if gcd(a, q) == 1}
    return rows


def labels(q, radices, rows, k):
    L = lcm(*radices)
    if L % 3:
        return None
    exponents = {a: sum((L//m)*j*f for m, j, f in zip(radices, digits, k)) % L
                 for a, digits in rows.items()}
    if any(e % (L//3) for e in exponents.values()) or not any(exponents.values()):
        return None
    return tuple(exponents[a]//(L//3) if a in rows else 3 for a in range(q))


def bucket(primes, mapping):
    return tuple(sum(mapping[n % len(mapping)] == j for n in primes) for j in range(4))


def encode(b):
    p, n, t, side = b
    return (p+n+t, p-n, p-t, side)


def reopen(r):
    M, u, v, side = r
    assert (M+u+v) % 3 == 0
    p = (M+u+v)//3
    b = p, p-u, p-v, side
    assert min(b) >= 0 and encode(b) == r
    return b


def evaluate(r, z, p):
    _, u, v, _ = r
    return (v+(v-u)*z) % p


def add(a, b):
    return tuple(x+y for x, y in zip(a, b))


def root(p, L):
    return next(z for z in range(1, p) if pow(z, L, p) == 1
                and all(pow(z, j, p) != 1 for j in range(1, L)))


def main():
    primes = [n for n in range(2, 102) if all(n%d for d in range(2, isqrt(n)+1))]
    roundtrips = fields = seams = conjugates = reorders = refusals = 0
    for b in product(range(9), repeat=4):
        r = encode(b)
        assert reopen(r) == b
        assert encode((b[0], b[2], b[1], b[3])) == (r[0], r[2], r[1], r[3])
        roundtrips += 1
    for q, rs, gs in [(7,(6,),(3,)), (9,(6,),(2,)), (13,(12,),(2,)),
                      (21,(2,6),(8,10)), (63,(6,6),(29,10))]:
        rows = chart(q, rs, gs)
        L = lcm(*rs)
        for k in product(*(range(m) for m in rs)):
            lab = labels(q, rs, rows, k)
            if lab is None:
                refusals += 1
                continue
            b = bucket(primes, lab)
            r = encode(b)
            assert reopen(r) == b and sum(b) == len(primes)
            inverse = tuple((-x)%m for x,m in zip(k,rs))
            other = labels(q, rs, rows, inverse)
            assert other == tuple(3 if x==3 else (-x)%3 for x in lab)
            assert bucket(primes, other) == (b[0],b[2],b[1],b[3])
            conjugates += 1
            # Same residue labels across a different axis chart, not the
            # same array indices. Reverse axes and invert each generator.
            rs2 = rs[::-1]
            gs2 = tuple(pow(g,-1,q) for g in gs[::-1])
            rows2 = chart(q,rs2,gs2)
            k2 = tuple((-x)%m for x,m in zip(k[::-1],rs2))
            assert labels(q,rs2,rows2,k2) == lab
            reorders += 1
            for p in (37,73,109):
                z0 = root(p,L)
                z = pow(z0,L//3,p)
                assert z!=1 and (1+z+z*z)%p==0 and sum(b)<p
                expected = sum(pow(z0,sum((L//m)*j*f for m,j,f in zip(rs,rows[n%q],k))%L,p)
                               for n in primes if n%q in rows) % p
                assert evaluate(r,z,p) == expected
                assert evaluate(encode(bucket(primes,other)),z,p) == sum(b[j]*pow(z,(-j)%3,p) for j in range(3))%p
                fields += 1
                for m in (1,2,3,5,11,37,100,101):
                    left = encode(bucket([n for n in primes if n<=m],lab))
                    right = encode(bucket([n for n in primes if n>m],lab))
                    assert add(left,right)==r
                    assert (evaluate(left,z,p)+evaluate(right,z,p))%p==expected
                    seams += 1
    A,B = encode((0,3,0,2)), encode((2,0,1,2))
    assert evaluate(A,2,7)==evaluate(B,2,7)==6
    assert (evaluate(A,3,13),evaluate(B,3,13))==(9,11)
    assert encode((0,0,0,0))[1:3]==encode((1,1,1,0))[1:3]==(0,0)
    assert encode((0,0,0,0))[0]!=encode((1,1,1,0))[0]
    # Nonunit mass is insufficient for its individual residue bins.
    mapping = labels(21,(2,6),chart(21,(2,6),(8,10)),(0,2))
    assert bucket([3],mapping)==bucket([7],mapping)==(0,0,0,1)
    print(f'PASS roundtrips={roundtrips} field_observations={fields} seam_squares={seams} conjugates={conjugates} chart_transports={reorders} noncubic_refusals={refusals}')


if __name__ == '__main__':
    main()
