"""Original wire fixture; native parity when a built replay-journal binary is supplied."""
import argparse, hashlib, json, subprocess, sys
from pathlib import Path

def u32(n): return n.to_bytes(4,'big')
def nat(n):
    b=n.to_bytes((n.bit_length()+7)//8,'big')
    return u32(len(b))+b

def snapshot(scope,nodes,decisions):
    out=b'DPR1'+b''.join(map(nat,scope))+u32(len(nodes))
    for n,fs in nodes:
        out+=nat(n)+u32(len(fs))+b''.join(u32(i)+u32(e)+u32(w) for i,e,w in fs)
    out+=u32(len(decisions))
    for kind,n,v in decisions:
        out+=u32(kind)+nat(n)+(u32(v) if kind==1 else nat(v))
    return out

def frame(b): return u32(len(b))+b

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('dashi',type=Path);p.add_argument('--binary',type=Path)
    a=p.parse_args();ref=a.dashi/'scripts/reference'
    for name,sha in [('check_grh_ep_wide_handoff.py','4104eaf6f253a68f56e493cc79d0849c5141b379'),('grh_ep_interval.py','3772aca09b47ecf09deab3ccf078a3803a60abdf')]:
        data=(ref/name).read_bytes();assert hashlib.sha1(f'blob {len(data)}'.encode()+b'\0'+data).hexdigest()==sha
    sys.path.insert(0,str(ref))
    from check_grh_ep_wide_handoff import independent_replay,independent_journal_replay
    scope=(2,1,6,11)
    f7=snapshot((2,1,6,7),[(2,[]),(3,[(0,1,2)]),(7,[(1,1,2)])],[(1,7,2)])
    f9=snapshot((2,1,8,9),[],[(3,9,2)])
    f11=snapshot((2,1,10,11),[(2,[]),(5,[(0,2,2)]),(11,[(1,1,2)])],[(1,11,2)])
    data=b'DPJ1'+frame(snapshot(scope,[],[]));bounds=[len(data)]
    for f in (f7,f9,f11): data+=frame(f);bounds.append(len(data))
    def native(data,mode,expected,minimum=0):
        if not a.binary:return None
        return subprocess.run([str(a.binary.resolve()),mode,*map(str,expected),str(minimum)],input=data,capture_output=True,timeout=10)
    for i in range(len(data)+1):
        try: result=independent_journal_replay(data[:i],*scope);accepted=True
        except AssertionError:accepted=False
        assert accepted==(i in bounds)
        n=native(data[:i],'dpj1',scope)
        if n is not None: assert (n.returncode==0)==accepted
        if accepted:
            k=bounds.index(i);assert result==(k,[7,11][:int(k>0)+int(k>2)],k==3,[1,3,1][:k])
    nodes=[(2,[]),(3,[(0,1,2)]),(5,[(0,2,2)]),(7,[(1,1,2)]),(11,[(2,1,2)])]
    compact=snapshot(scope,nodes,[(1,7,3),(3,9,2),(1,11,4)])
    assert independent_replay(compact,*scope)==independent_journal_replay(data,*scope)==(3,[7,11],True,[1,3,1])
    for mode,b in [('dpj1',data),('dpr1',compact)]:
        n=native(b,mode,scope,3)
        if n is not None:
            assert n.returncode==0,n.stderr
            obj=json.loads(n.stdout);assert obj['primes']==[7,11] and obj['exact_count']==2 and obj['checked']==3
            if mode=='dpj1':assert obj['reused_nodes']==1 and obj['compact_bytes']==len(compact)
    # Exhausted original wire fixtures, including nonunit residues,
    # empty intervals, and seams immediately before/after a prime.
    small_nodes=[(2,[]),(3,[(0,1,2)]),(5,[(0,2,2)])]
    small_decisions=[(1,2,0),(1,3,1),(2,4,2),(1,5,2)]
    def census(q,a,l,h):
        scope=(q,a,l,h)
        ds=[d for d in small_decisions if l<d[1]<=h and d[1]%q==a]
        result=independent_replay(snapshot(scope,small_nodes,ds),*scope)
        assert result[2] and result[0]==len(ds)
        return result[1]

    def bins(q,l,h):
        direct=[0]*q
        for n in census(1,0,l,h):direct[n%q]+=1
        assert direct==[len(census(q,a,l,h)) for a in range(q)]
        return direct

    hist_controls=mode_controls=0
    for q,p,z in [(1,17,1),(2,17,16),(3,7,2),(4,17,4),(6,7,3),(8,17,2)]:
        # Tiny fixed-field reference only; no V3 admission inference.
        assert pow(z,q,p)==1 and all(pow(z,k,p)!=1 for k in range(1,q))
        whole=bins(q,1,5)
        assert sum(whole)==3
        for m in range(1,6):
            left,right=bins(q,1,m),bins(q,m,5)
            assert [x+y for x,y in zip(left,right)]==whole
            hist_controls+=1
            for k in range(q):
                read=lambda b:sum(x*pow(z,k*a,p) for a,x in enumerate(b))%p
                assert (read(left)+read(right))%p==read(whole)
                mode_controls+=1
    print(f'PASS exhausted histogram squares={hist_controls} same-chart mode squares={mode_controls}')
    print('PASS original independent journal/snapshot parity,',len(data)+1-len(bounds),'torn-prefix refusals,',len(bounds),'valid boundaries; native executed:',bool(a.binary))

if __name__=='__main__':main()
