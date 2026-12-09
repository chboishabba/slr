"""Native candidate -> original actual-prime consumers; local qualification only.

No new primality logic: reuse both original independent receiver checkers.
Requires already-built SLR CLI and original DASHI fixed/wide executables.
"""
from pathlib import Path
from tempfile import TemporaryDirectory
from dataclasses import asdict
import hashlib
import json
import subprocess
import sys

PINS={
    'grh_ep_interval.py':'3772aca09b47ecf09deab3ccf078a3803a60abdf',
    'grh_ep_weighted_interval.py':'25d4da4a63c40fbde2b99c0acb3185afad46f8f7',
    'grh_ep_receipt_lean.py':'5d98807dcc88e8691f7b39184f99000230168a9c',
    'check_grh_ep_native_handoff.py':'b334ff3904005e11aaf4edaf1e73321847c55789',
    'check_grh_ep_wide_handoff.py':'4104eaf6f253a68f56e493cc79d0849c5141b379',
}

def git_blob(path):
    data=path.read_bytes()
    return hashlib.sha1(f'blob {len(data)}'.encode()+bytes([0])+data).hexdigest()

def main():
    if len(sys.argv)!=5:
        raise SystemExit('usage: check_consumer.py DASHI_ROOT SLR_CLI FIXED_BINARY WIDE_BINARY')
    ref,cli,fixed,wide=map(lambda x:Path(x).resolve(),sys.argv[1:])
    reference=ref/'scripts/reference'
    for name,blob in PINS.items():
        assert git_blob(reference/name)==blob, (name,'source mismatch')
    sys.path.insert(0,str(reference))
    import grh_ep_interval as ep
    from grh_ep_receipt_lean import read_receipt
    from check_grh_ep_native_handoff import run as fixed_run
    from check_grh_ep_wide_handoff import run as wide_run

    def native_receipt(q,a,lo,hi,leaves):
        args=[str(cli),*map(str,(q,a,lo,hi))]
        args += [','.join(map(str,ep.partition_points(x))) for x in leaves]
        data=json.loads(subprocess.check_output(args,text=True,timeout=90))
        rec=read_receipt(data)
        assert ep.verify(rec,q,a,lo,hi)
        return rec

    left=ep.certify(3,1,3,3145731,4)
    right=ep.certify(3,1,3145731,6291459,3)
    rec=native_receipt(3,1,3,6291459,[left,right])
    assert rec==ep.glue(left,right)
    scope=(rec.q,rec.a,rec.lo,rec.hi)
    status,ps,data=fixed_run(str(fixed),*scope,3,0)
    assert status=='INCOMPLETE' and not ps and not data['checked']
    status,ps,data=fixed_run(str(fixed),*scope,3,10000)
    assert status=='FOUND' and len(ps)==3
    # Zero analytical count must not be mistaken for certified exhaustion.
    short=native_receipt(3,1,3,5,[ep.certify(3,1,3,5,4)])
    assert short.count==0
    status,ps,data=fixed_run(str(fixed),short.q,short.a,short.lo,short.hi,1,0)
    assert status=='INCOMPLETE' and not data['checked']
    status,ps,data=fixed_run(str(fixed),short.q,short.a,short.lo,short.hi,1,10)
    assert status=='EXHAUSTED' and data['complete'] and not ps

    # Existing original wide fixture; no narrowing to u64.
    n=461168601842738790401
    seed=ep.search(3,n%3,n-3,n+10**16,2,64,4)
    assert seed and seed.count>=2 and seed.hi>2**64
    rec=native_receipt(seed.q,seed.a,seed.lo,seed.hi,[seed])
    scope=(rec.q,rec.a,rec.lo,rec.hi)
    with TemporaryDirectory() as d:
        path=Path(d)/'ep.dpj1'
        assert wide_run(str(wide),'journal-init',path,scope,2,0,0)[:4]==('INCOMPLETE',0,[],'BUDGET')
        before=path.read_bytes()
        assert wide_run(str(wide),'journal-resume',path,scope,2,1,0,witnesses=0)[:4]==('INCOMPLETE',0,[],'CERTIFICATE')
        assert path.read_bytes()==before
        assert wide_run(str(wide),'journal-resume',path,scope,2,1,0)[:4]==('INCOMPLETE',1,[n],'BUDGET')
        assert wide_run(str(wide),'journal-resume',path,scope,2,1,1)[:4]==('INCOMPLETE',2,[n],'BUDGET')
        assert wide_run(str(wide),'journal-resume',path,scope,1,0,2)[:4]==('FOUND',2,[n],'NONE')
    print('PASS actual original fixed and wide consumers, 9 status checks; no Lean acceptance')

if __name__=='__main__':
    main()
