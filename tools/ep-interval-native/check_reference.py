"""Offline cross-repo parity: compare full exact receipts, not merely counts.
Usage: python check_reference.py /path/to/dashi_agda /path/to/slr-ep-interval
Reference checkout is pinned by caller to #1559 source 52988934 or a
reviewed descendant retaining the same scheduler. No CI or kernel claim.
"""
import hashlib
import importlib
import json
from pathlib import Path
import subprocess
import sys
from dataclasses import asdict
from functools import reduce
from math import gcd

REFERENCE_BLOB='3772aca09b47ecf09deab3ccf078a3803a60abdf'
VECTORS=[
    'c7f500fdd5885f03bc593e590b8b738f434498ef915e25259c2248e40a0df622',
    '4bed2527d4449f7cb036cedf2f9a945d4fcb7f222dfc300f7dc50a2d6486929f',
    '179dd1078d206121188947136a7cd7f57f1b4be0f34eb038ac752ecf5261c64e',
    '4bfa8131fdc0274ab3aa678a231ca09e6b63813dcef835bba9edb85e7e16163c',
    'c2afb81674cedbac71d19bb7fd1801ce565425aab433d5f748dfc9e52d3615b6',
    'c9d865e5d0a80b82f459bdae4c7ec3e0bfc995759be7f32f9d97887cefa60485',
]

def main():
    if len(sys.argv)!=3:
        raise SystemExit('usage: check_reference.py REFERENCE_ROOT NATIVE_BINARY|--reference-only')
    ref=Path(sys.argv[1])
    reference_only=sys.argv[2]=='--reference-only'
    exe=Path(sys.argv[2])
    source=ref/'scripts/reference/grh_ep_interval.py'
    data=source.read_bytes()
    blob=hashlib.sha1(f'blob {len(data)}'.encode()+bytes([0])+data).hexdigest()
    assert blob==REFERENCE_BLOB, 'reference scheduler blob mismatch'
    sys.path.insert(0,str(source.parent))
    ep=importlib.import_module('grh_ep_interval')
    cases=[
        (3,1,(3,3145731,6291459),(4,3)),
        (3,1,(3,1000,100000,3145731,6291459),(4,4,4,4)),
        (7,-4,(100,10**8,10**9),(4,3)),
        (4097,1,(4097,10**12,10**16),(4,3)),
        (3,1,(3,4,5),(4,3)),
        (3,1,(3,2**4095+123),(1,)),
    ]
    for (q,a,cuts,pieces),vector in zip(cases,VECTORS):
        leaves=[ep.certify(q,a,l,h,n) for l,h,n in zip(cuts,cuts[1:],pieces)]
        result=reduce(ep.glue,leaves) if len(leaves)>1 else ep.certify_partition(q,a,ep.partition_points(leaves[0]))
        want=asdict(result)
        want['lower']=list(result.lower.as_integer_ratio())
        want['points']=list(result.points)
        digest=hashlib.sha256(json.dumps(want,sort_keys=True,separators=(',',':')).encode()).hexdigest()
        assert digest==vector, 'pinned exact receipt vector mismatch'
        if reference_only:
            print('PASS reference vector',q,result.pieces,digest)
            continue
        args=[str(exe.resolve()),str(q),str(a),str(cuts[0]),str(cuts[-1])]
        args+= [','.join(map(str,ep.partition_points(x))) for x in leaves]
        got=json.loads(subprocess.check_output(args,text=True,timeout=90))
        assert got==want, (q,'exact receipt mismatch')
        assert got['lower'][1]>0 and gcd(*got['lower'])==1
        print('PASS exact receipt parity',q,result.pieces,result.count.bit_length())
    if reference_only:
        print('PASS six pinned reference vectors only; no native execution')
        return
    for args in [['3','1','3','100','3,5,4,100'],
                 ['3','1','3','100','3,10','11,100'],
                 ['3','1','3','101','3,100'],
                 ['3','0','3','100','3,100']]:
        p=subprocess.run([str(exe.resolve()),*args],capture_output=True,timeout=90)
        assert p.returncode!=0 and not p.stdout, 'bad input emitted receipt'
    print('PASS six exact full-receipt cases, four CLI refusals; numerical only')

if __name__=='__main__':
    main()
