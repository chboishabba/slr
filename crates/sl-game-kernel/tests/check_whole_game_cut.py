"""Independent finite controls, not Rust, Agda or GPU execution."""
import random
from collections import Counter, deque
r=random.Random(369)
L=16
N=3000
counts=Counter()
for k in range(N):
    depth=r.randrange(2,6); layers=[1]+[r.randrange(2,9) for _ in range(depth)]
    nodes=[[(bool(r.randrange(2)),[r.randrange(layers[d+1]) for _ in range(r.randrange(1,6))]) for _ in range(n)] for d,n in enumerate(layers[:-1])]
    leaves=[r.randint(-L,L) for _ in range(layers[-1])]
    truth=[None]*depth+[leaves]
    for d in range(depth-1,-1,-1):truth[d]=[(max if m else min)(truth[d+1][i] for i in es) for m,es in nodes[d]]
    def solve(threshold, proof_order=False):
        b={(0,0):(-L,L)}; edges={}; attached=set(); steps=0; leaf_obs=0; cost_visits=0
        while b[0,0][0]!=b[0,0][1]:
            root=b[0,0]; t=(root[0]+root[1]+1)//2; id=(0,0)
            costmemo={}; remaining=128
            def cost(c,level=32):
                nonlocal cost_visits,remaining
                lo,hi=b[c]
                if lo>=t:return (0,1000000)
                if hi<t:return (1000000,0)
                if c in costmemo:return costmemo[c]
                if c not in edges or level==0 or len(edges[c])>remaining:return (1,1)
                remaining-=len(edges[c]);cost_visits+=len(edges[c]);d,i=c;m,_=nodes[d][i]
                values=[cost(q,level-1) if (c,j) in attached else (2,2) for j,q in enumerate(edges[c])]
                v=(min(x[0] for x in values),min(1000000,sum(x[1] for x in values))) if m else (min(1000000,sum(x[0] for x in values)),min(x[1] for x in values))
                costmemo[c]=v;return v
            while id in edges:
                d,i=id; m,_=nodes[d][i]; lo,hi=b[id]
                def interval(j):return b[es[j]] if (id,j) in attached else (-L,L)
                es=edges[id]; ix=[j for j,c in enumerate(es) if interval(j)[0]!=interval(j)[1] and ((interval(j)[0]<t<=interval(j)[1]) if threshold else (interval(j)[1]>=lo if m else interval(j)[0]<=hi))]
                assert ix
                def priority(j):
                    v=interval(j); optimistic=v[1] if m else -v[0]
                    if proof_order:
                        c=cost(es[j]) if (id,j) in attached else (2,2)
                        return (-c[0 if m else 1],optimistic,-j)
                    return (optimistic,-j)
                j=max(ix,key=priority)
                c=es[j]
                if (id,j) not in attached:
                    attached.add((id,j));b.setdefault(c,(-L,L));steps+=1;break
                id=c
            else:
                d,i=id; steps+=1
                if d==depth:b[id]=(leaves[i],)*2;leaf_obs+=1
                else:edges[id]=[(d+1,j) for j in nodes[d][i][1]]
            for id in sorted(edges,reverse=True):
                d,i=id; m,_=nodes[d][i]; es=edges[id]; f=max if m else min
                new=tuple(f((b[c] if (id,k) in attached else (-L,L))[j] for k,c in enumerate(es)) for j in (0,1)); old=b[id]
                assert old[0]<=new[0]<=new[1]<=old[1]; b[id]=new
            for (d,i),(lo,hi) in b.items():assert lo<=truth[d][i]<=hi
            assert steps<10000
        assert b[0,0]==(truth[0][0],)*2
        return steps,leaf_obs,cost_visits
    a,al,_=solve(False); b,bl,_=solve(True); c,cl,cv=solve(True,True)
    counts.update(cases=1,old_steps=a,new_steps=b,old_leaves=al,new_leaves=bl,proof_steps=c,proof_leaves=cl,proof_cost_visits=cv)
    counts['improved' if b<a else 'regressed' if b>a else 'tied']+=1
    counts['proof_improved' if c<a else 'proof_regressed' if c>a else 'proof_tied']+=1
print('threshold',dict(counts))
M=[100,320,330,500,900,0]; C=[1,4,3,1,1,0]
def chi(m,x):return 1 if (m&x).bit_count()%2==0 else -1
def vec(i,p):
    if not p:return (0,)*7
    k=(p-1)%6;s=1 if p<=6 else -1;x,y=i%8,i//8
    return (s*M[k],*(s*C[k]*v for v in (1,chi(6,x),chi(5,x),chi(6,y),chi(5,y))),s*(y if p<=6 else 7-y) if k==0 else 0)
def obs(b):return tuple(map(sum,zip(*(vec(i,p) for i,p in enumerate(b)))))
def val(g):return sum(a*b for a,b in zip(g,[1,6,-2,-1,-2,-1,2]))
def direct(b):return sum((1 if p<=6 else -1)*(M[(p-1)%6]+2*C[(p-1)%6]*(min(i%8,7-i%8)+min(i//8,7-i//8))+(2*(i//8 if p<=6 else 7-i//8) if (p-1)%6==0 else 0)) for i,p in enumerate(b) if p)
b=[0]*64;g=obs(b);changes=0
for _ in range(8192):
    a=b.copy()
    for i in r.sample(range(64),r.randrange(1,7)):b[i]=r.randrange(13)
    for i in range(64):
        if a[i]!=b[i]:
            g=tuple(x-y+z for x,y,z in zip(g,vec(i,a[i]),vec(i,b[i])));changes+=1
    assert g==obs(b) and val(g)==direct(b)
    anti=[0 if p==0 else p+6 if p<=6 else p-6 for p in reversed(b)]
    assert val(obs(anti))==-val(g)
print('geometry',dict(transitions=8192,changed_squares=changes,dense_matches=8192,antipodal=8192))
r=random.Random(369)
def neighbors(p):
    x,y=p%8,p//8
    return [(y+dy)*8+x+dx for dx in (-1,0,1) for dy in (-1,0,1) if (dx or dy) and 0<=x+dx<8 and 0<=y+dy<8]
def adjacent(a,b):return max(abs(a%8-b%8),abs(a//8-b//8))<=1
q=deque([(4,60,0)]);seen=set(q);edges=0
while q:
    a,b,t=q.popleft()
    for p in neighbors(a if t==0 else b):
        if adjacent(p,b if t==0 else a):continue
        n=(p,b,1) if t==0 else (a,p,0)
        edges+=1
        if n not in seen:seen.add(n);q.append(n)
assert len(seen)==sum(not adjacent(a,b) for a in range(64) for b in range(64))*2
print('king_closure',len(seen),edges)
checks=0
for k in range(513):
    for h in range(150):
        old=150*(k+1)-h
        assert 150*(k+1)-(h+1)<old;checks+=1
        if k:assert 150*k<old;checks+=1
print('rank_checks',checks)
def pixel(t,x,y):
    bg,fg,mask=t
    return fg if 3<=x<13 and 1<=y<15 and mask>>(5*((y-1)//2)+4-(x-3)//2)&1 else bg
def shader(words,p,old):
    x,y=p%128,p//128;i=(7-y//16)*8+x//16
    if not (words[i//32]>>(i%32)&1):return old
    start=2+4*i;dx,dy=x%16,y%16;out=words[start]
    if 3<=dx<13 and 1<=dy<15:
        k=5*((dy-1)//2)+4-(dx-3)//2
        if words[start+2+k//32]>>(k%32)&1:out=words[start+1]
    return out
tiles=[(0,0,0)]*64;im=[0]*16384
for j in range(256):
    dirty=(1<<64)-1 if j==0 else sum(1<<i for i in r.sample(range(64),r.randrange(9)))
    for i in range(64):
        if dirty>>i&1:tiles[i]=(r.getrandbits(32),r.getrandbits(32),r.getrandbits(35))
    words=[dirty&0xffffffff,dirty>>32]+[v for bg,fg,m in tiles for v in (bg,fg,m&0xffffffff,m>>32)]
    im=[shader(words,p,old) for p,old in enumerate(im)]
    want=[pixel(tiles[(7-y//16)*8+x//16],x%16,y%16) for y in range(128) for x in range(128)]
    assert im==want
print('raster',256,256*16384)
