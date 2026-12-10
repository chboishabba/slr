"""Bounded public arithmetic checks for the source-preserving rechart.
Not Rust/V3 execution or a Lean kernel proof. No field selector here.
"""
from itertools import product
from math import gcd, isqrt


def census(primes, q):
    return [sum(n % q == a for n in primes) for a in range(q)]


def coarsen(bins, d):
    if d <= 0 or len(bins) % d:
        raise ValueError('not a divisor')
    out = [0] * d
    for a, n in enumerate(bins):
        out[a % d] += n
    return out


def join(a, b):
    assert len(a) == len(b)
    return [x + y for x, y in zip(a, b)]


def mode(h, root, p):
    return sum(n * pow(root, j, p) for j, n in enumerate(h)) % p


def main():
    primes = [n for n in range(2, 102)
              if all(n % d for d in range(2, isqrt(n) + 1))]
    folds = seams = nested = sidebands = refusals = collisions = 0
    for q in range(1, 129):
        whole = census(primes, q)
        assert sum(whole) == len(primes)
        ds = [d for d in range(1, q + 1) if q % d == 0]
        for d in ds:
            target = census(primes, d)
            assert coarsen(whole, d) == target
            folds += 1
            units = [n if gcd(i, q) == 1 else 0 for i, n in enumerate(whole)]
            nonunits = [n if gcd(i, q) != 1 else 0 for i, n in enumerate(whole)]
            assert join(coarsen(units, d), coarsen(nonunits, d)) == target
            sidebands += d
            for e in ds:
                if d % e == 0:
                    assert coarsen(coarsen(whole, d), e) == census(primes, e)
                    nested += 1
            for m in (1, 2, 3, 4, 11, 37, 100, 101):
                a = census([n for n in primes if n <= m], q)
                b = census([n for n in primes if n > m], q)
                assert coarsen(join(a, b), d) == join(coarsen(a, d), coarsen(b, d)) == target
                seams += 1
        for d in (0, -1, q + 1, 2*q):
            try:
                coarsen(whole, d)
            except ValueError:
                refusals += 1
            else:
                raise AssertionError('invalid rechart accepted')
    # Same mass, selected old phase order and old coefficient, distinct
    # new coefficient. Both roots have exact order 3, both fields > mass.
    A, B = (0, 3, 0), (2, 0, 1)
    assert sum(A) == sum(B) == 3 < 7 < 13
    for p, z in ((7, 2), (13, 3)):
        assert pow(z, 3, p) == 1 and z != 1 and pow(z, 2, p) != 1
    assert mode(A, 2, 7) == mode(B, 2, 7) == 6
    assert (mode(A, 3, 13), mode(B, 3, 13)) == (9, 11)
    states = [h for h in product(range(4), repeat=3) if sum(h) == 3]
    for i, a in enumerate(states):
        for b in states[i+1:]:
            if mode(a, 2, 7) == mode(b, 2, 7) and mode(a, 3, 13) != mode(b, 3, 13):
                collisions += 1
    assert collisions > 0
    # Fine nonunit 2 is a coarse unit mod 3. Cannot rechart unit-only data.
    h = census([2], 6)
    assert coarsen(h, 3) == [0, 0, 1]
    assert coarsen([n if gcd(i, 6) == 1 else 0 for i, n in enumerate(h)], 3) == [0, 0, 0]
    print(f'PASS divisor_folds={folds} seam_squares={seams} nested_squares={nested} sideband_coordinates={sidebands} refusals={refusals} equal_mass_cross_field_collisions={collisions}')


if __name__ == '__main__':
    main()
