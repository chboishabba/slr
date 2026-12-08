from itertools import product
from collections import Counter
from functools import lru_cache
C=Counter()
@lru_cache(None)
def adj(n,p):
    return tuple(q for q in range(n*n) if abs(p%n-q%n)+abs(p//n-q//n)==1)
def group(n,b,p):
    g={p}; todo=[p]
    while todo:
        for q in adj(n,todo.pop()):
            if b[q]==b[p] and q not in g:g.add(q);todo.append(q)
    return frozenset(g)
def rim(n,g):return frozenset(q for p in g for q in adj(n,p))-g
def free(n,b,g):return frozenset(q for q in rim(n,g) if b[q]==0)
def components(n,b,c):
    unseen={p for p,x in enumerate(b) if x==c};out=[]
    while unseen:
        g=group(n,b,min(unseen));unseen-=g;out.append(g)
    return out
def valid(n,b):return all(free(n,b,g) for c in (1,2) for g in components(n,b,c))
def move(n,b,c,p):
    if b[p]:return None
    a=list(b);a[p]=c;captured=frozenset().union(*(g for g in components(n,a,3-c) if not free(n,a,g)))
    for q in captured:a[q]=0
    if not free(n,a,group(n,a,p)):return None
    return tuple(a),captured
def cert(n,b,c):
    gs=components(n,b,c);rs=[r for r in components(n,b,0) if rim(n,r) and all(b[q]==c for q in rim(n,r))]
    active=set(range(len(gs)))
    while True:
        support=frozenset().union(*(gs[i] for i in active))
        rs=[r for r in rs if rim(n,r)<=support]
        nxt={i for i in active if sum(r<=free(n,b,gs[i]) for r in rs)>=2}
        if nxt==active:break
        active=nxt
    return [gs[i] for i in active],[r for r in rs if any(r<=free(n,b,gs[i]) for i in active)]
def check_residual(n,b,c,gs,rs):
    support=frozenset().union(*gs);invader=3-c
    # Every possible interior occupancy with nonempty residual, even if not reachable.
    points=sorted(frozenset().union(*rs))
    for occupancy in product((0,invader),repeat=len(points)):
        a=list(b)
        for p,x in zip(points,occupancy):a[p]=x
        a=tuple(a)
        if not all(any(a[p]==0 for p in r) for r in rs) or not valid(n,a):continue
        C['residual_states']+=1
        for p,x in enumerate(a):
            if x:continue
            C['attack_candidates']+=1
            z=move(n,a,invader,p)
            if z is None:
                if any(p in r and sum(a[q]==0 for q in r)==1 for r in rs):C['last_fill_rejections']+=1
                continue
            nxt,cap=z
            assert not cap&support and all(nxt[q]==c for q in support)
            assert all(any(nxt[q]==0 for q in r) for r in rs)
            C['legal_attack_steps']+=1
for b in product((0,1,2),repeat=9):
    if not valid(3,b):continue
    C['valid_3x3']+=1
    for c in (1,2):
        gs,rs=cert(3,b,c)
        if gs:
            C['certificates']+=1
            if any(len(r)>1 for r in rs):C['multi_point_certificates']+=1
            check_residual(3,b,c,gs,rs)
        for p,x in enumerate(b):
            if x:continue
            z=move(3,b,c,p)
            if z is None:continue
            a,cap=z
            for g in components(3,b,3-c):
                if g&cap:
                    assert g<=cap and free(3,b,g)=={p}
                    assert all(a[q]==c for q in free(3,b,g))
                    C['capture_boundary_checks']+=1
# Reachable 7x7 multi-point-eye position, defender places while attacker passes.
n=7;eyes={8,9,11,12};b=(0,)*(n*n);history={b}
for p in range(n*n):
    if p in eyes:continue
    z=move(n,b,1,p);assert z is not None;b=z[0];assert b not in history;history.add(b)
gs,rs=cert(n,b,1);assert len(gs)==1 and sorted(map(len,rs))==[2,2]
assert sum(all(q in gs[0] for q in adj(n,p)) for p in eyes)==0
check_residual(n,b,1,gs,rs)
print(dict(C));print('reachable 7x7 two multi-point eyes PASS')
