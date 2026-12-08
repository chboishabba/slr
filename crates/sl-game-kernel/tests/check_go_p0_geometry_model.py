from functools import lru_cache
from collections import Counter,defaultdict
import random
C=Counter()
@lru_cache(None)
def adj(n,p):return tuple(q for q in range(n*n) if abs(q%n-p%n)+abs(q//n-p//n)==1)
def group(n,b,p):
 g={p};todo=[p]
 while todo:
  for q in adj(n,todo.pop()):
   if b[q]==b[p] and q not in g:g.add(q);todo.append(q)
 return g
def libs(n,b,g):return {q for p in g for q in adj(n,p) if b[q]==0}
def move(n,s,p):
 b,c,ps,H=s
 if ps==2:return None
 if p==-1:return b,-c,ps+1,H
 if b[p]:return None
 a=list(b);a[p]=c
 captured=set()
 for q in adj(n,p):
  if a[q]==-c and q not in captured:
   g=group(n,a,q)
   if not libs(n,a,g):captured|=g
 for q in captured:a[q]=0
 if not libs(n,a,group(n,a,p)):return None
 a=tuple(a)
 if a in H:return None
 return a,-c,0,H|{a}
@lru_cache(None)
def acts(n,s):return tuple((p,t) for p in range(-1,n*n) if (t:=move(n,s,p)) is not None)
def turns(c,h,k):return h//2+(h%2 and c==k)
def project(s,h):
 b,c,ps,H=s
 return b,c,ps,frozenset(a for a in H if all(sum(x==k and y!=k for x,y in zip(a,b))<=turns(c,h,k) for k in (1,-1)))
def terminal(s,t,k,h):return 1 if s[0][t]!=k else 0 if s[2]==2 or not h else None
def cut(n,s,t,k,h):
 z=terminal(s,t,k,h)
 if z is not None:return z
 b,c,_,_=s;l=libs(n,b,group(n,b,t));a=turns(c,h,-k)
 if len(l)>a or not a:return 0
 if c==-k:
  p=next(iter(l)) if len(l)==1 else None
  child=move(n,s,p) if p is not None else None
  if child is not None and child[0][t]!=k:return 1
  if a==1:return 0
 return None
@lru_cache(None)
def val(n,s,t,k,h):
 z=terminal(s,t,k,h)
 if z is not None:return z
 return (max if s[1]!=k else min)(val(n,a,t,k,h-1) for _,a in acts(n,s))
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
 b,c,ps,H=s;return tb(n,b,g),c,ps,frozenset(tb(n,a,g) for a in H)
@lru_cache(None)
def qval(n,s,t,k,h):
 # s is already projected. This is a stronger test than the Rust producer,
 # which keeps full history for actual admission.
 z=cut(n,s,t,k,h)
 if z is not None:
  C['cut_nodes']+=1
  if terminal(s,t,k,h) is None:C['geometric_cuts']+=1
  return z
 stab=[g for g in range(8) if tr(n,t,g)==t and ts(n,s,g)==s]
 parts=defaultdict(list)
 for p,a in acts(n,s):
  a=project(a,h-1);v=cut(n,a,t,k,h-1)
  key=('cut',v) if v is not None else ('orbit',min(tr(n,p,g) for g in stab))
  parts[key].append((p,a))
 C['partitions']+=1;C['full_edges']+=sum(map(len,parts.values()));C['representatives']+=len(parts)
 for key,es in parts.items():
  rp,ra=es[0]
  for p,a in es:
   if key[0]=='cut':assert cut(n,a,t,k,h-1)==key[1]
   else:assert any(tr(n,rp,g)==p and ts(n,ra,g)==a for g in stab)
   C['class_members']+=1
 return (max if s[1]!=k else min)(qval(n,es[0][1],t,k,h-1) for es in parts.values())
def init(n):
 b=(0,)*(n*n);return b,1,0,frozenset([b])
def check(n,s,h):
 proj=project(s,h);C['hist_full']+=len(s[3]);C['hist_kept']+=len(proj[3]);C['history_queries']+=1
 if h and s[2]!=2:
  full=acts(n,s);short=acts(n,proj)
  assert [p for p,_ in full]==[p for p,_ in short]
  for (p,a),(_,b) in zip(full,short):
   assert project(a,h-1)==project(b,h-1);C['projection_steps']+=1
 for t,k in enumerate(s[0]):
  if not k:continue
  v=val(n,s,t,k,h);assert qval(n,proj,t,k,h)==v;C['queries']+=1
  z=cut(n,s,t,k,h)
  if z is not None:assert z==v;C['root_cuts']+=1
  fullstab=[g for g in range(8) if tr(n,t,g)==t and ts(n,s,g)==s]
  shortstab=[g for g in range(8) if tr(n,t,g)==t and ts(n,proj,g)==proj]
  if len(shortstab)>len(fullstab):C['reopened_symmetry']+=1
seen={init(2)};level=seen.copy()
for _ in range(7):
 level={a for s in level for _,a in acts(2,s)}-seen;seen|=level
for s in sorted(seen,key=repr):
 for h in range(1,5):check(2,s,h)
rng=random.Random(369);sample=[]
for _ in range(90):
 s=init(3)
 for _ in range(rng.randrange(2,12)):
  a=acts(3,s)
  if not a:break
  s=rng.choice(a)[1]
 sample.append(s)
for s in sample:
 for h in range(1,4):check(3,s,h)
print('reachable_2x2',len(seen),'sample_3x3',len(sample));print(dict(C));print('PASS')
@lru_cache(None)
def restricted(n,s,t,k,h,R,side):
 z=terminal(s,t,k,h)
 if z is not None:return z
 restrict=(s[1]!=k)==(side==1)
 xs=[restricted(n,a,t,k,h-1,R,side) for p,a in acts(n,s) if not restrict or p==-1 or p in R]
 return (max if s[1]!=k else min)(xs)
def hierarchy(n,b,t):
 R={t};seen=set();groups=[]
 for p,c in enumerate(b):
  if c and p not in seen:
   g=group(n,b,p);seen|=g;groups.append(g|{q for r in g for q in adj(n,r)})
 old=None
 while True:
  for g in groups:
   if g&R:R|=g
  r=frozenset(R)
  if r!=old:yield r;old=r
  if len(R)==n*n:return
  R|={q for p in R for q in adj(n,p)}
E=Counter()
def check_envelope(n,s,h):
 for t,k in enumerate(s[0]):
  if not k:continue
  v=val(n,s,t,k,h);lo,hi=0,1;closed=False
  for R in hierarchy(n,s[0],t):
   a=restricted(n,s,t,k,h,R,1);b=restricted(n,s,t,k,h,R,-1)
   assert lo<=a<=v<=b<=hi;lo,hi=a,b;E['region_checks']+=1
   if not closed and a==b:
    closed=True;E['resolved_queries']+=1
    if len(R)<n*n:E['closed_before_full']+=1
    E['first_closure_points']+=len(R);E['whole_points']+=n*n
  assert lo==hi==v
for s in seen:
 for h in (1,2,3):check_envelope(2,s,h)
for s in sample:
 for h in (1,2,3):check_envelope(3,s,h)
print('envelopes',dict(E),'PASS')
