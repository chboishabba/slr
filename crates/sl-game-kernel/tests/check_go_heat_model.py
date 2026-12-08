import numpy as np
from collections import Counter
import random,struct
C=Counter();rng=np.random.default_rng(369)
def step(x):
 y=8*x.copy()
 y[1:,:]+=x[:-1,:]-x[1:,:];y[:-1,:]+=x[1:,:]-x[:-1,:]
 y[:,1:]+=x[:,:-1]-x[:,1:];y[:,:-1]+=x[:,1:]-x[:,:-1]
 return y
def heat(x):
 for _ in range(4):x=step(x)
 return x
for n in range(2,20):
 k=np.arange(n);x=np.arange(n)
 D=np.cos(np.pi*(x[None,:]+.5)*k[:,None]/n)*np.sqrt(2/n);D[0]/=np.sqrt(2)
 lam=2-2*np.cos(np.pi*k/n);m=(1-(lam[:,None]+lam[None,:])/8)**4
 cols=[]
 for p in range(n*n):
  a=np.zeros((n,n),dtype=np.int64);a.flat[p]=1;b=heat(a)
  assert b.sum()==4096 and np.all(b>=0)
  for q in np.flatnonzero(b):assert abs(p%n-q%n)+abs(p//n-q//n)<=4
  cols.append(b);C['impulses']+=1
 for _ in range(50):
  a=rng.integers(-1,2,(n,n),dtype=np.int64);b=heat(a)
  assert np.max(np.abs(b))<=4096
  f=D@a@D.T;want=D.T@(m*f)@D
  assert np.max(np.abs(want-b/4096))<1e-12;C['dct_heat']+=1
  # reflection embedding of every row, correct phase for DCT-II
  mirrored=np.concatenate([a,a[:,::-1]],axis=1)
  spectrum=np.fft.fft(mirrored,axis=1)[:,:n]
  coefficients=(spectrum*np.exp(-1j*np.pi*k/(2*n))).real/2
  coefficients*=np.sqrt(2/n);coefficients[:,0]/=np.sqrt(2)
  assert np.max(np.abs(coefficients-a@D.T))<1e-12;C['reflected_fft_rows']+=n
  new=a.copy();delta=np.zeros_like(b)
  for p in rng.choice(n*n,size=min(n*n,5),replace=False):
   v=int(rng.integers(-1,2));delta+=(v-new.flat[p])*cols[p];new.flat[p]=v
  assert np.array_equal(b+delta,heat(new));C['sparse_deltas']+=1
  for d in (a,-a):
   z=heat(d);score=2*4096*d[d!=0].sum()+2*np.clip(4*z[d==0],-4096,4096).sum()
   assert abs(score)<=2*4096*n*n
  C['score_bounds']+=2
print(dict(C),'PASS')
# Wire reference lengths and coordinate mapping, not Rust codecs.
stream=bytes(range(16));log=[0,65535,8]
checkpoint=struct.pack('<4s16sQBiI',b'DGC1',stream,3,3,1,len(log))+struct.pack('<3H',*log)
assert len(checkpoint)==37+2*len(log)
assert struct.unpack_from('<4s16sQBiI',checkpoint)==(b'DGC1',stream,3,3,1,3)
event=struct.pack('<4s16sQH',b'DGG1',stream,4,65534);assert len(event)==30
proof=struct.pack('<4sBBiHHBI',b'DGP1',1,3,0,0,1,0,1)+struct.pack('<HB',0,0)
assert len(proof)==19+2+1
cols='ABCDEFGHJKLMNOPQRST';count=0
for n in range(2,20):
 for p in range(n*n):
  text=cols[p%n]+str(n-p//n);assert (n-int(text[1:]))*n+cols.index(text[0])==p;count+=1
print('wire lengths',len(checkpoint),len(event),len(proof),'GTP coordinate inversions',count,'PASS')
