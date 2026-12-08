"""Independent finite rule, life and geometric history controls; not Rust execution."""
from collections import Counter
from functools import lru_cache
from random import Random
C=Counter()
@lru_cache(None)
def adj(n,p):
    return tuple(q for q in (p-1,p+1,p-n,p+n) if 0<=q<n*n and abs(p%n-q%n)+abs(p//n-q//n)==1)
def flood(n,b,p):
    seen={p};todo=[p]
    while todo:
        for q in adj(n,todo.pop()):
            if b[q]==b[p] and q not in seen:seen.add(q);todo.append(q)
    return seen
def rim(n,g):return {q for p in g for q in adj(n,p)}-g
def free(n,b,g):return {q for q in rim(n,g) if b[q]==0}
def new(n):
    b=(0,)*(n*n);return b,1,0,frozenset([b])
def play(n,s,p,local):
    b,c,ps,H=s
    if ps==2:return 'terminal',None
    if p==-1:return 'ok',(b,3-c,ps+1,H)
    if b[p]:return 'occupied',None
    a=list(b);a[p]=c;seen=set();cap=set()
    for q in (adj(n,p) if local else range(n*n)):
        if a[q]!=3-c or q in seen:continue
        g=flood(n,a,q);seen|=g
        if not free(n,a,g):cap|=g
    for q in cap:a[q]=0
    if not free(n,a,flood(n,a,p)):return 'suicide',None
    a=tuple(a)
    if a in H:return 'repetition',None
    return 'ok',(a,3-c,0,H|{a})
def projected(s,h):
    b,c,ps,H=s
    return b,c,ps,frozenset(a for a in H if all(sum(x==k and y!=k for x,y in zip(a,b))<=(h+(c==k))//2 for k in (1,2)))
def point(n,p,g):
    x,y=p%n,p//n
    if g>=4:x=n-1-x
    for _ in range(g%4):x,y=n-1-y,x
    return y*n+x
def tb(n,b,g):
    a=[0]*len(b)
    for p,x in enumerate(b):a[point(n,p,g)]=x
    return tuple(a)
def ts(n,s,g):
    b,c,ps,H=s;return tb(n,b,g),c,ps,frozenset(tb(n,a,g) for a in H)
def groups(n,b):
    seen=set();out=[]
    for p,x in enumerate(b):
        if x and p not in seen:
            g=flood(n,b,p);seen|=g;out.append((x,frozenset(g),frozenset(rim(n,g)),frozenset(free(n,b,g))))
    return out
def life(n,b,k):
    gs=[g for c,g,_,_ in groups(n,b) if c==k];empty={p for p,x in enumerate(b) if not x};rs=[]
    while empty:
        r=flood(n,b,min(empty));empty-=r;bound=rim(n,r)
        if bound and all(b[q]==k for q in bound):
            enc={i for i,g in enumerate(gs) if g&bound};v={i for i,g in enumerate(gs) if r<=free(n,b,g)};rs.append((frozenset(r),enc,v))
    live=set(range(len(gs)))
    while True:
        rs=[(r,e,v) for r,e,v in rs if e<=live]
        dead={i for i in live if sum(i in v for _,_,v in rs)<2}
        if not dead:break
        live-=dead
    stones=frozenset().union(*(gs[i] for i in live));regions=[r for r,e,v in rs if v&live]
    return stones,regions
def verify_life(n,b,k,stones,regions):
    gs=[g for c,g,_,_ in groups(n,b) if g&stones]
    if any(not g<=stones or any(b[p]!=k for p in g) for g in gs):return False
    seen=set()
    for r in regions:
        if not r or r&seen or any(b[p] for p in r) or not rim(n,r) or not rim(n,r)<=stones or flood(n,b,min(r))!=r:return False
        if not any(r<=free(n,b,g) for g in gs):return False
        seen|=r
    return all(sum(r<=free(n,b,g) for r in regions)>=2 for g in gs)
def check(n,s,full=True):
    b,c,ps,H=s;old=groups(n,b);C['states']+=1
    for k in (1,2):
        stones,regions=life(n,b,k);assert verify_life(n,b,k,stones,regions);C['life_certificates']+=1
        if stones:
            C['nonempty_life']+=1
            for r in regions:
                if not verify_life(n,b,k,stones,[z for z in regions if z!=r]):C['region_mutations_rejected']+=1
    h=3;short=projected(s,h)
    for p in range(-1,n*n):
        a,t=play(n,s,p,False);aa,u=play(n,s,p,True);assert (a,t)==(aa,u);C['rule_comparisons']+=1
        ap,tp=play(n,short,p,False);assert a==ap
        if t is None:continue
        assert projected(t,h-1)==projected(tp,h-1);C['history_steps']+=1
        dirty={i for i,(x,y) in enumerate(zip(b,t[0])) if x!=y}
        if p==-1:assert not dirty
        else:assert p in dirty and t[0][p]==c and all(b[i]==3-c and t[0][i]==0 for i in dirty-{p})
        retained=[g for g in old if not (g[1]|g[2])&dirty]
        assert all(g in groups(n,t[0]) for g in retained);C['retained_group_checks']+=len(retained)
        if full:
            for g in range(8):
                v=ts(n,s,g);m=p if p==-1 else point(n,p,g)
                assert play(n,v,m,False)==('ok',ts(n,t,g));C['d4_steps']+=1
seen={new(2)};layer=seen.copy()
for _ in range(7):
    layer={t for s in layer for p in range(-1,4) for a,t in [play(2,s,p,False)] if t is not None}-seen;seen|=layer
for s in seen:check(2,s)
rng=Random(369)
for n,count in [(3,100),(5,40),(9,10),(19,2)]:
    for _ in range(count):
        s=new(n)
        for _ in range(rng.randrange(1,min(20,n*n+2))):
            ms=[t for p in range(-1,n*n) for a,t in [play(n,s,p,False)] if t is not None]
            if not ms:break
            s=rng.choice(ms)
        check(n,s,n<=5)
# Reachable two-eye witness: place all black chain stones, white passes.
# Test every opponent response recursively with owner passing.
s=new(5)
for p in [0,1,2,3,4,5,7,9,10,11,12,13,14]:
    if s[1]==2:s=play(5,s,-1,False)[1]
    s=play(5,s,p,False)[1];assert s is not None
stones,regions=life(5,s[0],1);assert 7 in stones and len(regions)>=2
assert verify_life(5,s[0],1,stones,regions)
assert not verify_life(5,s[0],1,stones,regions[:1])
visited=set()
def survival(s,depth):
    if (s,depth) in visited:return
    visited.add((s,depth));assert all(s[0][p]==1 for p in stones)
    if not depth or s[2]==2:return
    for p in ([-1] if s[1]==1 else range(-1,25)):
        _,t=play(5,s,p,False)
        if t is not None:survival(t,depth-1);C['life_strategy_edges']+=1
survival(s,5)
print(dict(C));print('pass-alive states',len(visited),'PASS')
