"""Independent finite locked-pawn and threshold proof model; no Rust receipt."""
from collections import deque
import random
W=frozenset([24,26,28,30,17,19,21,23]); B=frozenset([32,34,36,38,25,27,29,31])
def king(p):
    return {y*8+x for y in range(max(0,p//8-1),min(8,p//8+2)) for x in range(max(0,p%8-1),min(8,p%8+2)) if y*8+x!=p}
def pawn(p,sign):
    return {p+8*sign+d for d in (-1,1) if 0<=p%8+d<8 and 0<=p+8*sign+d<64}
def attacks(ps,sign):return set().union(*(pawn(p,sign) for p in ps))
wa,ba=attacks(W,1),attacks(B,-1)
root=(4,60,0); seen={root};q=deque([root]);edges=0
while q:
    wk,bk,turn=q.popleft(); own,opp=(W,B) if turn==0 else (B,W); k,o=(wk,bk) if turn==0 else (bk,wk); sign=1 if turn==0 else -1
    assert wk not in ba and bk not in wa and bk not in king(wk)
    occupied=own|opp|{k,o}
    for p in own:
        assert p+8*sign in occupied
        assert not (pawn(p,sign)&(opp|{o}))
    moves=[]
    for p in king(k)-own-{o}:
        remaining=opp-{p}
        if p in king(o) or p in attacks(remaining,-sign):continue
        assert p not in opp
        n=(p,bk,1) if turn==0 else (wk,p,0)
        moves.append(n)
    assert moves
    for n in moves:
        edges+=1
        if n not in seen:seen.add(n);q.append(n)
assert (len(seen),edges)==(768,3808)
print('locked-pawn closure',len(seen),edges)
r=random.Random(369); checked=forged=budget_refused=0
L=16
def tree(d):
    return r.randint(-L,L) if not d or r.random()<.15 else (bool(r.randrange(2)),[tree(d-1) for _ in range(r.randrange(1,5))])
def value(t):return t if isinstance(t,int) else (max if t[0] else min)(map(value,t[1]))
def prove(t,k,truth):
    if isinstance(t,int):return ('L',) if (t>=k)==truth else None
    if (k<=-L and truth) or (k>L and not truth):return ('L',)
    m,children=t
    if m==truth:
        for i,c in enumerate(children):
            p=prove(c,k,truth)
            if p is not None:return ('E',i,p)
        return None
    ps=[prove(c,k,truth) for c in children]
    return ('A',list(enumerate(ps))) if all(p is not None for p in ps) else None
def verify(t,k,truth,p,budget):
    if budget[0]==0:return False
    budget[0]-=1
    if isinstance(t,int):return p==('L',) and (t>=k)==truth
    if p[0]=='L':return (k<=-L and truth) or (k>L and not truth)
    m,cs=t
    if p[0]=='E':return m==truth and 0<=p[1]<len(cs) and verify(cs[p[1]],k,truth,p[2],budget)
    if p[0]=='A':
        edges=p[1]
        return m!=truth and sorted(i for i,_ in edges)==list(range(len(cs))) and all(verify(cs[i],k,truth,q,budget) for i,q in edges)
    return False
for _ in range(4096):
    t=tree(r.randrange(1,6));v=value(t);lo=prove(t,v,True);hi=prove(t,v+1,False)
    assert verify(t,v,True,lo,[100000]) and verify(t,v+1,False,hi,[100000]);checked+=1
    for bad in (v-1,v+1):
        assert not (verify(t,bad,True,lo,[100000]) and verify(t,bad+1,False,hi,[100000]));forged+=1
    assert not verify(t,v,True,lo,[0]);budget_refused+=1
print('threshold controls',checked,forged,budget_refused)
