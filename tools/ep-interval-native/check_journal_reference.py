"""Original wire fixture; native parity when a built replay-journal binary is supplied."""
import argparse, hashlib, json, re, subprocess, sys
from pathlib import Path
from math import gcd, prod
from tempfile import TemporaryDirectory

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

def check_resident_output(stdout,q,bound,requested,projection,epochs):
    """Independent literal arithmetic on the actual exported unit chart.
    Epoch prime lists come from the original independent wire replay, not
    from the native CLI. This is not a separate field primality proof.
    """
    lines=stdout.splitlines()
    assert len(lines)==len(epochs)+2
    m=re.fullmatch(r'chart radix=(\[[^\]]*\]) generators=(\[[^\]]*\]) residues=(\[[^\]]*\])',lines[0])
    assert m is not None
    radix,generators,residues=map(json.loads,m.groups())
    assert len(radix)==len(generators)<=16
    assert all(type(x) is int and x>=2 for x in radix)
    assert prod(radix)==len(residues) and 1<=len(residues)<=q
    assert sorted(residues)==[a for a in range(q) if gcd(a,q)==1]
    for m,g in zip(radix,generators):
        assert 0<=g<q and gcd(g,q)==1 and pow(g,m,q)==1
    for i,a in enumerate(residues):
        value=1%q;j=i
        for m,g in zip(radix,generators):
            value=value*pow(g,j%m,q)%q;j//=m
        assert j==0 and value==a
    positions={a:i for i,a in enumerate(residues)}
    chart=None;prev_compiled=0
    for e,(line,(lo,hi,primes)) in enumerate(zip(lines[1:-1],epochs)):
        m=re.fullmatch(r'generation=(\d+) interval=\((\d+),(\d+)\] p=(\d+) order=(\d+) root=(\d+) modes=(\[[^\]]*\]) values=(\[[^\]]*\]) newly_paid=(\d+) compiled=(\d+) projection_q=(\d+) bins=(\[[^\]]*\])',line)
        assert m is not None
        gen,l,h,p,order,root,ks,vs,paid,compiled,d,fold=m.groups()
        gen,l,h,p,order,root,paid,compiled,d=map(int,(gen,l,h,p,order,root,paid,compiled,d))
        ks,vs,fold=map(json.loads,(ks,vs,fold))
        assert (gen,l,h,d)==(e,lo,hi,projection)
        assert ks==requested and len(vs)==len(ks)
        assert 0<=paid<=compiled and compiled>=prev_compiled
        prev_compiled=compiled
        assert 0<=len(primes)<=bound<p and 0<root<p and 1<=order<=4096
        if chart is None:
            chart=(p,order,root)
            assert (p-1)%order==0 and pow(root,order,p)==1
            assert all(pow(root,j,p)!=1 for j in range(1,order))
            assert all(order%m==0 for m in radix)
        assert chart==(p,order,root)
        for k,v in zip(ks,vs):
            assert 0<=k<len(residues) and 0<=v<p
            direct=0
            for n in primes:
                a=n%q
                if a not in positions:continue
                j,f=positions[a],k
                exponent=0
                for m in radix:
                    exponent+=(order//m)*(j%m)*(f%m)
                    j//=m;f//=m
                direct=(direct+pow(root,exponent%order,p))%p
            assert v==direct
        assert fold==[sum(n%projection==a for n in primes) for a in range(projection)]
    assert lines[-1].startswith('PASS original signed V3 replay and fresh whole-interval parity; independent direct character sums checked')


def check_output_fixture():
    # Synthetic scalar output is only a test of the external comparator.
    # Real native output is checked separately when --resident is supplied.
    raw=('chart radix=[2, 2] generators=[7, 5] residues=[1, 7, 5, 3]\n'
         'generation=0 interval=(1,3] p=17 order=2 root=16 modes=[0, 1] values=[1, 16] newly_paid=3 compiled=3 projection_q=2 bins=[1, 1]\n'
         'generation=1 interval=(1,5] p=17 order=2 root=16 modes=[0, 1] values=[2, 0] newly_paid=2 compiled=5 projection_q=2 bins=[1, 2]\n'
         'PASS original signed V3 replay and fresh whole-interval parity; independent direct character sums checked; no formal kernel or timing claim\n')
    args=(8,8,[0,1],2,[(1,3,[2,3]),(1,5,[2,3,5])])
    check_resident_output(raw,*args)
    controls=(('[1, 7, 5, 3]','[1, 5, 7, 3]'),
              ('root=16','root=1'),
              ('values=[1, 16]','values=[1, 15]'),
              ('bins=[1, 2]','bins=[0, 3]'),
              ('interval=(1,5]','interval=(1,6]'),
              ('generation=1','generation=2'))
    for old,new in controls:
        try:check_resident_output(raw.replace(old,new,1),*args)
        except AssertionError:pass
        else:raise AssertionError('accepted invalid external observation: '+old)
    print('PASS independent output-comparator fixture, 6 mutation refusals; not native output')


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('dashi',type=Path);p.add_argument('--binary',type=Path);p.add_argument('--resident',type=Path)
    a=p.parse_args();ref=a.dashi/'scripts/reference'
    check_output_fixture()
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

    hist_controls=mode_controls=projection_controls=0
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
            for d in range(1,q+1):
                if q%d:continue
                for a0 in range(d):
                    def fold(b):return sum(x for i,x in enumerate(b) if i%d==a0)
                    def unit(b):return sum(x for i,x in enumerate(b) if i%d==a0 and gcd(i,q)==1)
                    def sideband(b):return sum(x for i,x in enumerate(b) if i%d==a0 and gcd(i,q)!=1)
                    assert fold(whole)==fold(left)+fold(right)==unit(whole)+sideband(whole)==unit(left)+unit(right)+sideband(left)+sideband(right)
                    assert fold(whole)<p and fold(whole)%p==fold(whole)
                    projection_controls+=1
    print(f'PASS exhausted histogram squares={hist_controls} same-chart mode squares={mode_controls} divisor/sideband coordinates={projection_controls}')
    if a.resident:
        # Same bounded original-wire decisions. Explicitly mix snapshot
        # and journal, require exhausted scope and compare fresh whole.
        first=snapshot((1,0,1,3),small_nodes,small_decisions[:2])
        last=b'DPJ1'+frame(snapshot((1,0,3,5),[],[]))
        last+=frame(snapshot((1,0,3,4),[],[(2,4,2)]))
        last+=frame(snapshot((1,0,4,5),small_nodes,[(1,5,2)]))
        assert independent_replay(first,1,0,1,3)==(2,[2,3],True,[1,1])
        assert independent_journal_replay(last,1,0,3,5)==(2,[5],True,[2,1])
        with TemporaryDirectory() as td:
            root=Path(td);f=root/'first.dpr1';l=root/'last.dpj1'
            f.write_bytes(first);l.write_bytes(last)
            bad=root/'torn.dpj1';bad.write_bytes(last[:-1])
            def cli(q,bound,end,tail):
                return subprocess.run([str(a.resident.resolve()),str(q),str(bound),'1',str(end),
                    '0' if q<=2 else '0,1',str(q),'dpr1','3',str(f),'dpj1','5',str(tail)],
                    capture_output=True,text=True,timeout=90)
            for q in [1,2,8,49,121]:
                result=cli(q,8,5,l)
                assert result.returncode==0,result.stderr
                check_resident_output(result.stdout,q,8,[0] if q<=2 else [0,1],q,
                    [(1,3,[2,3]),(1,5,[2,3,5])])
            for bound,end,tail in [(2,5,l),(8,6,l),(8,5,bad)]:
                result=cli(8,bound,end,tail)
                assert result.returncode!=0 and not result.stdout
        print('PASS resident native CLI: 5 complete mixed-wire cases, 3 refusals')
    print('PASS original independent journal/snapshot parity,',len(data)+1-len(bounds),'torn-prefix refusals,',len(bounds),'valid boundaries; native executed:',bool(a.binary))

if __name__=='__main__':main()
