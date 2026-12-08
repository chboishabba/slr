"""Independent DCD1 closure transport control, not Rust execution."""
from collections import deque
import struct
W=frozenset([24,26,28,30,17,19,21,23]); B=frozenset([32,34,36,38,25,27,29,31])
def king(p):
    return {y*8+x for y in range(max(0,p//8-1),min(8,p//8+2)) for x in range(max(0,p%8-1),min(8,p%8+2)) if y*8+x!=p}
def pawn(p,s):
    return {p+8*s+d for d in (-1,1) if 0<=p%8+d<8 and 0<=p+8*s+d<64}
def attacks(ps,s):return set().union(*(pawn(p,s) for p in ps))
wa,ba=attacks(W,1),attacks(B,-1)
def nexts(state):
    wk,bk,turn=state; own,opp=(W,B) if turn==0 else (B,W); k,o=(wk,bk) if turn==0 else (bk,wk); sign=1 if turn==0 else -1
    assert wk not in ba and bk not in wa and bk not in king(wk)
    occupied=own|opp|{k,o}
    for p in own:
        assert p+8*sign in occupied and not (pawn(p,sign)&(opp|{o}))
    for p in king(k)-own-{o}:
        if p in king(o) or p in attacks(opp-{p},-sign):continue
        assert p not in opp
        yield (p,bk,1) if turn==0 else (wk,p,0)
def key(state):
    wk,bk,t=state; out=bytearray(68)
    for p in W:out[p]=1
    for p in B:out[p]=7
    out[wk]=6;out[bk]=12;out[64]=t
    return bytes(out)
root=(4,60,0); seen={root};q=deque([root]);edges=0
while q:
    s=q.popleft()
    for n in nexts(s):
        edges+=1
        if n not in seen:seen.add(n);q.append(n)
keys=sorted(map(key,seen)); assert len(keys)==768 and edges==3808

def encode(ks):return b'DCD1'+key(root)+b'\0'+struct.pack('<I',len(ks))+b''.join(ks)
def verify(w,budget,start=root):
    if len(w)<77 or w[:4]!=b'DCD1' or w[4:72]!=key(start) or w[72]!=0:return False
    n=struct.unpack_from('<I',w,73)[0]
    if not 0<n<=100000 or n>budget or len(w)!=77+68*n:return False
    ks=[w[i:i+68] for i in range(77,len(w),68)]
    if ks!=sorted(set(ks)) or key(start) not in ks:return False
    ks=set(ks); budget-=n;seen={key(start)};q=[start]
    while q:
        s=q.pop();budget-=1
        if budget<0:return False
        for t in nexts(s):
            budget-=1
            if budget<0:return False
            k=key(t)
            if k not in ks:return False
            if k not in seen:seen.add(k);q.append(t)
    return seen==ks
w=encode(keys); assert verify(w,5344) and not verify(w,5343)
for i in range(len(keys)):assert not verify(encode(keys[:i]+keys[i+1:]),10000)
assert not verify(w[:-1],10000) and not verify(w+b'\0',10000)
assert not verify(encode(keys+[keys[-1]]),10000)
assert not verify(w,10000,start=(3,60,0))
print('DCD1',dict(states=len(keys),edges=edges,wire_bytes=len(w),omitted_member_refusals=len(keys),minimum_work=5344,other_refusals=5))
