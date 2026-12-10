"""Independent bounded DPJ1 publication model; no Rust or power-loss acceptance.
Original wire encoding and certificates from SLR journal.rs. Public arithmetic.
"""
import os
import struct
import tempfile
from pathlib import Path
from math import gcd
from sympy import isprime


def u32(x): return struct.pack('>I', x)
def nat(x):
    b = x.to_bytes((x.bit_length()+7)//8, 'big')
    return u32(len(b))+b

def frame(b): return u32(len(b))+b

def snap(scope, nodes=(), decisions=()):
    b = b'DPR1'+b''.join(map(nat, scope))+u32(len(nodes))
    for n, factors in nodes:
        b += nat(n)+u32(len(factors))
        for j,e,a in factors: b += u32(j)+u32(e)+u32(a)
    b += u32(len(decisions))
    for k,n,v in decisions: b += u32(k)+nat(n)+(u32(v) if k==1 else nat(v))
    return b

class Reader:
    def __init__(self,b): self.b=b; self.i=0
    def take(self,n):
        if n<0 or self.i+n>len(self.b): raise ValueError('truncated')
        x=self.b[self.i:self.i+n]; self.i+=n; return x
    def u(self): return int.from_bytes(self.take(4),'big')
    def n(self):
        k=self.u()
        if k>512: raise ValueError('nat cap')
        b=self.take(k)
        if b[:1]==b'\0': raise ValueError('leading zero')
        return int.from_bytes(b,'big')
    def frame(self):
        k=self.u()
        if not 0<k<=4194304: raise ValueError('frame cap')
        return self.take(k)
    def done(self): return self.i==len(self.b)

def need(x):
    if not x: raise ValueError('invalid proof')

def decode(b,scope):
    r=Reader(b); need(r.take(4)==b'DPR1'); need(tuple(r.n() for _ in range(4))==scope)
    nodes=[]; count=r.u(); need(count<=512)
    for i in range(count):
        n=r.n(); nf=r.u(); need(n>=2 and nf<=64 and (not nodes or n>nodes[-1]))
        if n==2: need(i==0 and nf==0)
        else: need(n%2==1 and nf>0)
        last=-1; prod=1; remaining=n-1
        for _ in range(nf):
            j,e,a=r.u(),r.u(),r.u(); need(last<j<i and 0<e<=n.bit_length()); last=j
            p=nodes[j]; f=p**e; need(remaining%f==0); remaining//=f; prod*=f
            need(2<=a<n and pow(a,n-1,n)==1 and gcd(pow(a,(n-1)//p,n)-1,n)==1)
        need(n==2 or prod*prod>n); need(isprime(n)); nodes.append(n)
    ds=[]; count=r.u(); need(count<=8192)
    for _ in range(count):
        k,n=r.u(),r.n()
        if k==1: v=r.u(); need(v<len(nodes) and nodes[v]==n)
        elif k==2: v=r.n(); need(1<v<n and n%v==0)
        elif k==3:
            v=r.n(); need(n>=3 and n%2==1 and 1<v<n)
            d=n-1; s=0
            while d%2==0: d//=2; s+=1
            need(pow(v,d,n)!=1 and all(pow(v,d*2**j,n)!=n-1 for j in range(s)))
        else: raise ValueError('kind')
        need((k==1)==bool(isprime(n))); ds.append((n,k,v))
    need(r.done()); return nodes,ds

def replay(b,scope,floor=0):
    need(len(b)<=67108864); r=Reader(b); need(r.take(4)==b'DPJ1')
    need(decode(r.frame(),scope)==([],[])); q,a,lo,hi=scope; start=max(2,lo+1)
    nxt=start+(a-start)%q; ds=[]
    while not r.done():
        need(nxt<=hi and len(ds)<8192)
        _,one=decode(r.frame(),(q,a,nxt-1,nxt)); need(len(one)==1 and one[0][0]==nxt)
        ds.extend(one); nxt+=q
    need(len(ds)>=floor); return ds,nxt>hi

def attach(b,scope,anchor,floor):
    a,_=replay(anchor,scope,floor); need(b.startswith(anchor)); return replay(b,scope,len(a))

def accepts(f,*args):
    try: f(*args); return True
    except ValueError: return False

def fixtures():
    sc=(2,1,6,11); header=b'DPJ1'+frame(snap(sc))
    f7=snap((2,1,6,7),[(2,[]),(3,[(0,1,2)]),(7,[(1,1,2)])],[(1,7,2)])
    f9=snap((2,1,8,9),[],[(3,9,2)])
    alt=snap((2,1,8,9),[],[(2,9,3)])
    f11=snap((2,1,10,11),[(2,[]),(5,[(0,2,2)]),(11,[(1,1,2)])],[(1,11,2)])
    images=[header]
    for f in [f7,f9,f11]: images.append(images[-1]+frame(f))
    return sc,images,images[1]+frame(alt)+frame(f11)

def main():
    sc,images,alternate=fixtures(); whole=images[-1]; bounds={len(b) for b in images}
    assert replay(whole,sc,3)[1] and replay(alternate,sc,3)[1]
    assert [(n,k==1) for n,k,_ in replay(whole,sc)[0]]==[(n,k==1) for n,k,_ in replay(alternate,sc)[0]]
    assert not accepts(attach,alternate,sc,images[2],2)
    checks=0
    for i,anchor in enumerate(images):
        for n in range(len(whole)+1):
            assert accepts(attach,whole[:n],sc,anchor,i)==(n in bounds and n>=len(anchor)); checks+=1
    for i,b in enumerate(images):
        assert not accepts(attach,b,sc,b,i+1)
    assert not accepts(attach,whole,(2,1,6,13),images[0],0)
    # Every interruption uses a real child process and a real temp file.
    # This is NOT storage-device power loss or proof of hardware durability.
    stages=['before create','partial write','complete write','file fsync','rename','directory fsync']
    for i,stage in enumerate(stages):
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/'source.dpj1'; pending=Path(d)/'source.dpj1.pending'
            path.write_bytes(images[2]); pid=os.fork()
            if pid==0:
                try:
                    if i==0: os._exit(0)
                    with pending.open('xb') as f:
                        f.write(whole[:len(whole)//2] if i==1 else whole); f.flush()
                        if i==1 or i==2: os._exit(0)
                        os.fsync(f.fileno())
                    if i==3: os._exit(0)
                    os.replace(pending,path)
                    if i==4: os._exit(0)
                    fd=os.open(d,os.O_RDONLY); os.fsync(fd); os.close(fd); os._exit(0)
                except BaseException: os._exit(1)
            _,status=os.waitpid(pid,0); assert os.waitstatus_to_exitcode(status)==0
            got=path.read_bytes(); assert got==(images[2] if i<4 else whole)
            assert accepts(attach,got,sc,images[2],2)
            assert accepts(attach,got,sc,whole,3)==(i>=4)
            assert pending.exists()==(1<=i<=3)
    print('PASS',checks,'anchor/truncation checks;',len(stages),'actual process-stop stages; same-count substitution refused; bounds',sorted(bounds))

if __name__=='__main__': main()
