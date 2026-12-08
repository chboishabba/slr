"""Independent finite control of Go capture quotient, not Rust execution."""
from functools import lru_cache
from collections import defaultdict,Counter
import random
@lru_cache(None)
def adj(n,p):return tuple(q for q in range(n*n) if abs(q%n-p%n)+abs(q//n-p//n)==1)
def group(n,b,p):
 c=b[p];g={p};todo=[p]
 while todo:
  for q in adj(n,todo.pop()):
   if b[q]==c and q not in g:g.add(q);todo.append(q)
 return g
def libs(n,b,g):return {q for p in g for q in adj(n,p) if not b[q]}
def move(n,s,p):
 b,c,ps,H=s
 if ps==2:return None
 if p==-1:return b,-c,ps+1,H
 if b[p]:return None
 a=list(b);a[p]=c
 for q in adj(n,p):
  if a[q]==-c:
   g=group(n,a,q)
   if not libs(n,a,g):
    for t in g:a[t]=0
 if not libs(n,a,group(n,a,p)):return None
 a=tuple(a)
 if a in H:return None
 return a,-c,0,H|{a}
@lru_cache(None)
def tr(n,p,g):
 if p<0:return p
 x,y=p%n,p//n
 if g>=4:x=n-1-x
 for _ in range(g%4):x,y=n-1-y,x
 return y*n+x
@lru_cache(None)
def tb(n,b,g):
 a=[0]*len(b)
 for p,c in enumerate(b):a[tr(n,p,g)]=c
 return tuple(a)
def ts(n,s,g):
 b,c,ps,H=s;return tb(n,b,g),c,ps,frozenset(tb(n,x,g) for x in H)
@lru_cache(None)
def actions(n,s):return tuple((p,t) for p in range(-1,n*n) if (t:=move(n,s,p)) is not None)
def terminal(s,t,c,h):return 1 if s[0][t]!=c else 0 if s[2]==2 or h==0 else None
C=Counter()
@lru_cache(None)
def val(n,s,t,c,h):
 z=terminal(s,t,c,h)
 if z is not None:return z
 xs=[val(n,a,t,c,h-1) for _,a in actions(n,s)]
 return (max if s[1]!=c else min)(xs)
def partition(n,s,t,c,h):
 stab=[g for g in range(8) if tr(n,t,g)==t and ts(n,s,g)==s]
 assert 0 in stab
 boardstab=[g for g in range(8) if tr(n,t,g)==t and tb(n,s[0],g)==s[0]]
 if len(boardstab)>len(stab):C['history_refusals']+=1
 parts=defaultdict(list)
 for p,a in actions(n,s):
  z=terminal(a,t,c,h-1)
  key=('final',z) if z is not None else ('orbit',min(tr(n,p,g) for g in stab))
  parts[key].append((p,a))
 return parts,stab
@lru_cache(None)
def qval(n,s,t,c,h):
 z=terminal(s,t,c,h)
 if z is not None:return z
 parts,stab=partition(n,s,t,c,h)
 C['partitions']+=1;C['full_edges']+=sum(map(len,parts.values()));C['representatives']+=len(parts)
 for k,es in parts.items():
  rp,ra=es[0]
  for p,a in es:
   C['member_checks']+=1
   if k[0]=='final':assert terminal(a,t,c,h-1)==terminal(ra,t,c,h-1)==k[1];C['final_members']+=1
   else:assert any(tr(n,rp,g)==p and ts(n,ra,g)==a for g in stab);C['orbit_members']+=1
  if len(es)>1:C['merged_final' if k[0]=='final' else 'merged_orbit']+=len(es)-1
 return (max if s[1]!=c else min)(qval(n,es[0][1],t,c,h-1) for es in parts.values())
def init(n):
 b=(0,)*(n*n);return b,1,0,frozenset([b])
seen={init(2)};level=seen.copy()
for d in range(6):
 level={a for s in level for _,a in actions(2,s)}-seen;seen|=level
for s in seen:
 for t,c in enumerate(s[0]):
  if c:
   for h in (1,2,3):
    assert val(2,s,t,c,h)==qval(2,s,t,c,h);C['queries2']+=1
rng=random.Random(369);states=set()
for i in range(120):
 s=init(3)
 for _ in range(rng.randrange(2,12)):
  a=actions(3,s)
  if not a:break
  s=rng.choice(a)[1]
 states.add(s)
for s in states:
 for t,c in enumerate(s[0]):
  if c:
   for h in (1,2):
    assert val(3,s,t,c,h)==qval(3,s,t,c,h);C['queries3']+=1
print('2x2 states',len(seen),'3x3 sampled states',len(states));print(dict(C))
# Remote placement resets pass counter; pass terminates with one prior pass.
s=init(3);s=move(3,s,0);s=move(3,s,-1)
a=move(3,s,-1);b=move(3,s,8)
assert a[2]==2 and b[2]==0 and terminal(a,0,1,2)==0 and terminal(b,0,1,2) is None
print('remote/pass counterexample verified')
