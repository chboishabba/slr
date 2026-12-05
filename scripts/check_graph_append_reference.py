#!/usr/bin/env python3
"""Independent finite reference model; not production semantics or Rust/PG acceptance."""
from itertools import combinations
from collections import defaultdict, deque

rows = [(str(i), a, b) for i, (a, b) in enumerate(combinations(range(4), 2))] + [('p', 0, 1)]

def reference(edges, root, hops):
    paths = {root: ((root,), ())}
    q = deque([root])
    while q:
        a = q.popleft()
        p, e = paths[a]
        if len(e) >= hops:
            continue
        ns = sorted((v if u == a else u, k) for k, u, v in edges if a in (u, v))
        for b, k in ns:
            if b not in paths:
                paths[b] = (p + (b,), e + (k,))
                q.append(b)
    return paths

def indexed(adj, root, hops):
    paths = {root: ((root,), ())}
    q = deque([root])
    while q:
        a = q.popleft()
        p, e = paths[a]
        if len(e) >= hops:
            continue
        for b, k in sorted(adj.get(a, ())):
            if b not in paths:
                paths[b] = (p + (b,), e + (k,))
                q.append(b)
    return paths

def main():
    transitions = routes = 0
    for m in range(1 << len(rows)):
        prior = [e for i, e in enumerate(rows) if m >> i & 1]
        for n in range(1 << len(rows)):
            delta = [e for i, e in enumerate(rows) if n >> i & 1]
            seen = {k: (u, v) for k, u, v in prior}
            adj = defaultdict(set)
            for k, u, v in prior:
                adj[u].add((v, k))
                adj[v].add((u, k))
            for k, u, v in reversed(delta):
                if k not in seen:
                    seen[k] = (u, v)
                    adj[u].add((v, k))
                    adj[v].add((u, k))
                else:
                    assert seen[k] == (u, v)
            combined = [(k, u, v) for k, (u, v) in seen.items()]
            for root in range(4):
                for h in range(5):
                    assert indexed(adj, root, h) == reference(combined, root, h)
                    routes += 1
            transitions += 1
    print(f'{transitions} append/replay transitions; {routes} bounded shortest-path checks PASS (independent Python model, not Rust)')

if __name__ == '__main__':
    main()
