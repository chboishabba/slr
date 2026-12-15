#!/usr/bin/env python3
"""Independent finite graph witness check; not native implementation acceptance."""
from itertools import combinations
from collections import deque

edges = [(i,a,b) for i,(a,b) in enumerate(combinations(range(4),2))]+[(6,0,1)]

def paths(es,root,h):
    adj=[[] for _ in range(4)]
    for k,a,b in es:
        adj[a].append((b,k));adj[b].append((a,k))
    seen={root:((root,),())};q=deque([root])
    while q:
        a=q.popleft();ns,ks=seen[a]
        if len(ks)==h:continue
        for b,k in sorted(adj[a]):
            if b not in seen:
                seen[b]=(ns+(b,),ks+(k,));q.append(b)
    return seen

def main():
    count=0
    for mask in range(1<<len(edges)):
        es=[e for i,e in enumerate(edges) if mask>>i&1]
        for tmask in range(1,16):
            targets=[i for i in range(4) if tmask>>i&1]
            for h in range(5):
                visited=set(targets);front=set(targets);local=set()
                for _ in range(max(h,1)):
                    hit={e for e in es if e[1] in front or e[2] in front};local|=hit
                    new={v for _,a,b in hit for v in (a,b)}-visited;visited|=new;front=new
                for a in range(4):
                    full=paths(es,a,h);part=paths(local,a,h)
                    for t in targets:
                        f=full.get(t) if any(a in e[1:] for e in es) else None
                        p=part.get(t) if any(a in e[1:] for e in local) else None
                        assert f==p,(mask,tmask,h,a,t,f,p)
                        count+=1
    assert count==81920
    print("target-neighbourhood witness parity:",count)

if __name__=="__main__":
    main()
