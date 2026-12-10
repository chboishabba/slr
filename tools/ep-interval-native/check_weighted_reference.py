"""Exact EP3 native parity and endpoint-potential reference checks, offline only."""
from dataclasses import asdict
from fractions import Fraction as F
from pathlib import Path
from functools import reduce
from math import gcd
import hashlib
import json
import subprocess
import sys

PINS = {
    'grh_ep_interval.py': '3772aca09b47ecf09deab3ccf078a3803a60abdf',
    'grh_ep_weighted_interval.py': '25d4da4a63c40fbde2b99c0acb3185afad46f8f7',
}
CASES = [
    (49,2,(2,63,1000,10**10),'9d3a88c5d33f32d283ad73683ca646dd28dc7c336d14ca8b2f9ad979c2d71409'),
    (3,1,(3,393219,786435),'a0399fa3a44a833ee5c9c9b90e9b06bdc46b0ea7735e371ab7fcf686ef7e027f'),
    (3,1,(3,200000,400000,786435),'a0399fa3a44a833ee5c9c9b90e9b06bdc46b0ea7735e371ab7fcf686ef7e027f'),
    (7,-4,(100,100000,10**8),'705b4c65278d95e1239fcc2fc454f9a946d710b4549ab88741392fa32c215ad2'),
    (4097,1,(4097,10**12,10**16),'0780865e7c1e60843a7fd1a5b92d1810b8357c5dc2b053b1c7e7bb7848316554'),
    (3,1,(2,3,4),'e282558e0db70148178adfc0a07b0400eecc59781f9accce501653ce4a0a1a14'),
    (399999,1,(2,64),'79740dca53cfea02bfb395a3ad40e9beb458337b566e3a19a7fa1680d8946f60'),
    (400000,1,(2,64),'0ad0cc9b87ddcdd43617238f5ae5fd9b0be0791692752471d141457e737cdade'),
    (10**29-1,1,(2,64),'59493f1b575d98ff287919e5eaf96cd95c042e11192d43a461de6a3afcc4c5c8'),
    (10**29,1,(2,64),'cbc8d075b119a5e29f52e89cdc760a1a2bfb02544214bd12b6b187d1f6031386'),
    (3,1,(2,2**4095+123),'faf07dab1bcd7d38ce505c4c1c70f8e06671f07074c34690c087492114ecb277'),
]


def blob(path):
    data = path.read_bytes()
    return hashlib.sha1(f'blob {len(data)}'.encode()+bytes([0])+data).hexdigest()


def main():
    if len(sys.argv)!=3:
        raise SystemExit('usage: check_weighted_reference.py DASHI_ROOT EP3_BINARY|--reference-only')
    ref = Path(sys.argv[1])/'scripts/reference'
    reference_only = sys.argv[2]=='--reference-only'
    binary = Path(sys.argv[2]).resolve()
    for path,pin in PINS.items():
        assert blob(ref/path)==pin, ('reference blob mismatch',path)
    sys.path.insert(0,str(ref))
    import grh_ep_weighted_interval as ep
    from grh_ep_interval import log_bounds, phi_bounds, floor
    from functools import lru_cache
    from unittest.mock import patch

    @lru_cache(maxsize=64)
    def potential(x):
        return sum((F(ep.iroot(x,k)-1,k) for k in range(2,x.bit_length())),F(0))

    def leaf(q,a,l,h):
        return (q,a%q,l,h,F(h-l,phi_bounds(q)[1]),ep.weighted_error_upper(q,l),
                ep.weighted_error_upper(q,h),potential(l),potential(h),log_bounds(h))

    def join(A,B):
        q,a,l,m,M,e0,em,p0,pm,_=A
        qb,ab,mb,h,N,emb,e1,pmb,p1,L=B
        if (q,a,m,em,pm)!=(qb,ab,mb,emb,pmb):
            raise ValueError('incompatible weighted seam')
        return q,a,l,h,M+N,e0,e1,p0,p1,L

    def project(S):
        q,a,l,h,M,e0,e1,p0,p1,(Llo,Lhi)=S
        w,p=M-e0-e1,p1-p0
        v=w/(Lhi if w>=0 else Llo)-p
        return ep.WeightedIntervalBound(ep.SOURCE,q,a,l,h,w,p,v,max(0,floor(v)+1))

    # Independent all-integer-base census, not a prime-distribution estimate.
    powers=[(b**k,k) for b in range(2,33) for k in range(2,11) if b**k<=1024]
    controls=0
    for l in (2,3,7,15,31,63,127,255,511):
        for h in (l,l+1,min(1024,l+17),1024):
            want=sum((F(1,k) for x,k in powers if l<x<=h),F(0))
            assert ep.power_budget(l,h)==potential(h)-potential(l)==want
            m=(l+h)//2
            assert ep.power_budget(l,h)==ep.power_budget(l,m)+ep.power_budget(m,h)
            controls+=1

    # The second path reads child ledgers independently, corrects the
    # shared unsigned cap, and telescopes the signed power coordinate.
    # It does not apply signed log division or count projection to a child.
    def ledger(S):
        q,a,l,h,M,e0,e1,p0,p1,L=S
        return M-e0-e1,p1-p0,L

    def corrected(A,B):
        q,a,l,m,_,_,em,_,pm,_=A
        qb,ab,mb,h,_,emb,_,pmb,_,_=B
        if (q,a,m,em,pm)!=(qb,ab,mb,emb,pmb):
            raise ValueError('incompatible weighted seam')
        w,p,_=ledger(A)
        v,s,L=ledger(B)
        return w+v+2*em,p+s,L

    square_controls=sign_switches=0
    for q,a,cuts,_ in CASES:
        for m in cuts[1:-1]:
            A,B=leaf(q,a,cuts[0],m),leaf(q,a,m,cuts[-1])
            fine=corrected(A,B)
            assert ledger(join(A,B))==fine
            w,p,(l,L)=fine
            direct=ep.certify(q,a,cuts[0],cuts[-1])
            assert (w,p,w/(L if w>=0 else l)-p)==(direct.weighted_lower,direct.power_budget,direct.lower)
            if ledger(A)[0]<0 and ledger(B)[0]<0 and w>0:
                sign_switches+=1
                assert w/ledger(A)[2][1]-p != direct.lower
                assert w/l-p != direct.lower
            square_controls+=1
    assert sign_switches>0
    print(f'PASS corrected ledger square={square_controls} negative-child/positive-join={sign_switches}')

    negatives=positives=0
    for q,a,cuts,digest in CASES:
        want=ep.certify(q,a,cuts[0],cuts[-1])
        vals=[leaf(q,a,l,h) for l,h in zip(cuts,cuts[1:])]
        with patch.object(ep,'iroot',side_effect=AssertionError('root replay')), \
             patch.object(ep,'weighted_error_upper',side_effect=AssertionError('cap replay')), \
             patch.object(ep,'power_budget',side_effect=AssertionError('power replay')):
            result=project(reduce(join,vals))
        assert result==want
        negatives+=want.weighted_lower<0
        positives+=want.weighted_lower>=0
        data={k:list(v.as_integer_ratio()) if isinstance(v,F) else v for k,v in asdict(want).items()}
        assert hashlib.sha256(json.dumps(data,sort_keys=True,separators=(',',':')).encode()).hexdigest()==digest
        if not reference_only:
            args=[str(binary),str(q),str(a),str(cuts[0]),str(cuts[-1]),*map(str,cuts[1:-1])]
            got=json.loads(subprocess.check_output(args,text=True,timeout=90))
            assert got==data, ('native EP3 mismatch',q,cuts[0])
            for k in ('weighted_lower','power_budget','lower'):
                assert got[k][1]>0 and gcd(*got[k])==1
        print('PASS full weighted vector',q,'bits',cuts[-1].bit_length(),'count bits',want.count.bit_length())
    assert negatives and positives
    cuts=(3,1000,200000,400000,786435)
    A,B,C,D=[leaf(3,1,l,h) for l,h in zip(cuts,cuts[1:])]
    assert [project(s).count for s in (A,B,C,D)]==[0,0,0,0]
    folds=[join(join(join(A,B),C),D),join(join(A,join(B,C)),D),
           join(join(A,B),join(C,D)),join(A,join(join(B,C),D)),join(A,join(B,join(C,D)))]
    assert all(s==folds[0] for s in folds)
    assert project(folds[0])==ep.certify(3,1,3,786435) and project(folds[0]).count==7345
    refused=0
    for x,y in ((B,A),(A,C),(A,leaf(3,2,1000,200000))):
        try:join(x,y)
        except ValueError:refused+=1
        else:raise AssertionError('accepted incompatible seam')
    if not reference_only:
        for args in (['3','0','2','64'],['3','1','2','64','20','10'],
                     ['3','1','2','64','64'],['3','1','1','64']):
            p=subprocess.run([str(binary),*args],capture_output=True,timeout=90)
            assert p.returncode!=0 and not p.stdout
        print('PASS 4 native CLI refusals')
    print(f'PASS reference controls={controls} vectors={len(CASES)} signs={negatives}/{positives} parenthesizations=5 seam_refusals={refused}; native={not reference_only}')


if __name__=='__main__':
    main()
