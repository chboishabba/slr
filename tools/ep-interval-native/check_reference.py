"""Offline cross-repo parity: compare full exact receipts, not merely counts.
Usage: python check_reference.py /path/to/dashi_agda /path/to/slr-ep-interval
Reference checkout is pinned by caller to #1559 source 52988934 or a
reviewed descendant retaining the same scheduler. No CI or kernel claim.
"""
import importlib
import json
from pathlib import Path
import subprocess
import sys
from dataclasses import asdict
from functools import reduce
from math import gcd

def main():
    ref,exe=map(Path,sys.argv[1:])
    sys.path.insert(0,str(ref/'scripts/reference'))
    ep=importlib.import_module('grh_ep_interval')
    cases=[
        (3,1,(3,3145731,6291459),(4,3)),
        (3,1,(3,1000,100000,3145731,6291459),(4,4,4,4)),
        (7,-4,(100,10**8,10**9),(4,3)),
        (4097,1,(4097,10**12,10**16),(4,3)),
        (3,1,(3,4,5),(4,3)),
        (3,1,(3,2**4095+123),(1,)),
    ]
    for q,a,cuts,pieces in cases:
        leaves=[ep.certify(q,a,l,h,n) for l,h,n in zip(cuts,cuts[1:],pieces)]
        result=reduce(ep.glue,leaves) if len(leaves)>1 else ep.certify_partition(q,a,ep.partition_points(leaves[0]))
        want=asdict(result)
        want['lower']=list(result.lower.as_integer_ratio())
        want['points']=list(result.points)
        args=[str(exe.resolve()),str(q),str(a),str(cuts[0]),str(cuts[-1])]
        args+= [','.join(map(str,ep.partition_points(x))) for x in leaves]
        got=json.loads(subprocess.check_output(args,text=True,timeout=90))
        assert got==want, (q,'exact receipt mismatch')
        assert got['lower'][1]>0 and gcd(*got['lower'])==1
        print('PASS exact receipt parity',q,result.pieces,result.count.bit_length())
    for args in [['3','1','3','100','3,5,4,100'],
                 ['3','1','3','100','3,10','11,100'],
                 ['3','1','3','101','3,100'],
                 ['3','0','3','100','3,100']]:
        p=subprocess.run([str(exe.resolve()),*args],capture_output=True,timeout=90)
        assert p.returncode!=0 and not p.stdout, 'bad input emitted receipt'
    print('PASS six exact full-receipt cases, four CLI refusals; numerical only')

if __name__=='__main__':
    main()
