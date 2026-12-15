#!/usr/bin/env python3
"""Independent finite retrieval workset model. Not Rust/PG acceptance."""
from itertools import product
n=0
for pages in product(range(8),repeat=4):
    for seed in range(8):
        expected={('search',0),('search',1)} | {('entity',i) for i in range(3) if (seed|pages[0]|pages[1]|pages[2]|pages[3]) & (1<<i)}
        for crash in (False,True):
            pending={('search',0),('search',1)} | {('entity',i) for i in range(3) if seed & (1<<i)}
            done=set(); records={}; calls=0
            while pending:
                k=min(pending,key=lambda k:(k[0]!='search',k[1]))
                typ,i=k; terminal=2 if typ=='search' else 1
                prior=records.get(k,0)
                if prior<terminal:
                    records[k]=prior+1; calls+=1
                    if records[k]<terminal or crash: continue
                if typ=='search':
                    hits=pages[2*i]|pages[2*i+1]
                    pending|={('entity',j) for j in range(3) if hits&(1<<j) and ('entity',j) not in done}
                pending.remove(k);done.add(k)
                assert not pending & done
            assert done==expected
            assert calls==4+sum(k[0]=='entity' for k in expected)
            n+=1
print(f'{n:,}/{n:,} finite reference cases PASS')
