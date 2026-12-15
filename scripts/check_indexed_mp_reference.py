#!/usr/bin/env python3
"""Independent finite model of indexed MP support transport; not Rust/PG acceptance."""
from collections import Counter
from itertools import product

def rows(code):
    return {i: frozenset(j for j in range(3) if (v-1)>>j&1)
            for i,v in enumerate(code) if v}

def rebuild(r,cap):
    c=Counter(f for row in r.values() for f in row)
    cols=sorted((f for f in c if c[f]<len(r)),key=lambda f:(-c[f],f))
    return len(r),len(cols),cols[:cap],c,{
        (a,b):sum(a in row and b in row for row in r.values())
        for a in cols[:cap] for b in cols[:cap]}

def check(old,new,cap):
    n,e,cols,c,pairs=rebuild(old,cap)
    freq=Counter(c.values());freq[0]=len(c)
    delta=[(old.get(k),new.get(k)) for k in old.keys()|new.keys() if old.get(k)!=new.get(k)]
    n+=sum((b is not None)-(a is not None) for a,b in delta)
    signed=Counter()
    for a,b in delta:
        signed.subtract(a or ());signed.update(b or ())
    for f,d in signed.items():
        if not d:continue
        a=c[f];b=a+d
        assert 0<=b<=n
        if a:freq[a]-=1
        elif b:freq[0]+=1
        if b:c[f]=b;freq[b]+=1
        else:c.pop(f,None);freq[0]-=1
    eligible=freq[0]-(freq[n] if n else 0)
    selected=sorted((f for f in c if c[f]<n),key=lambda f:(-c[f],f))[:cap]
    out={}
    for a,b in product(selected,repeat=2):
        if a in cols and b in cols:
            out[a,b]=pairs[a,b]+sum((x is not None and a in x and b in x)-(y is not None and a in y and b in y) for y,x in delta)
        else:out[a,b]=sum(a in r and b in r for r in new.values())
    assert (n,eligible,selected,c,out)==rebuild(new,cap)

def main():
    states=[rows(c) for c in product(range(9),repeat=2)]
    count=0
    for old,new,cap in product(states,states,range(4)):
        check(old,new,cap);count+=1
    print(f'indexed support/frequency/pair parity: {count}/{count}')

if __name__=='__main__':main()
