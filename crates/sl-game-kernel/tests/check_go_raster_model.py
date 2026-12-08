"""Independent DGR2 arithmetic/dirty support model, not GLSL or Rust execution."""
import numpy as np
rng=np.random.default_rng(369)
def heat(x):
 for _ in range(4):
  y=8*x.copy();y[1:,:]+=x[:-1,:]-x[1:,:];y[:-1,:]+=x[1:,:]-x[:-1,:]
  y[:,1:]+=x[:,:-1]-x[:,1:];y[:,:-1]+=x[:,1:]-x[:,:-1];x=y
 return x
def rgb(r,g,b):return np.uint32(r|(g<<8)|(b<<16)|0xff000000)
def descriptors(x):
 n=len(x);h=heat(x);out=[]
 for y in range(n):
  for i in range(n):
   v=int(h[y,i]);d=abs(v)*55//4096
   bg=rgb(205-d,165-d//2,103) if v>=0 else rgb(205,165+d//2,103+d)
   c=int(x[y,i]);stone=rgb(22,25,29) if c==1 else rgb(248,244,229) if c==-1 else 0
   flags=(i>0)+2*(i+1<n)+4*(y>0)+8*(y+1<n)+16*(c!=0)
   out.append((bg,rgb(90,64,37),stone,flags))
 return out
def tile(t):
 bg,grid,stone,f=t;y,x=np.indices((16,16));disk=(2*x-15)**2+(2*y-15)**2<=169
 line=((y==7)|(y==8))&(((x<=8)&bool(f&1))|((x>=7)&bool(f&2)))|((x==7)|(x==8))&(((y<=8)&bool(f&4))|((y>=7)&bool(f&8)))
 return np.where(disk&bool(f&16),stone,np.where(line,grid,bg)).astype(np.uint32)
def draw(ts,n):return np.concatenate([np.concatenate([tile(t) for t in ts[y*n:(y+1)*n]],axis=1) for y in range(n)],axis=0)
frames=pixels=0
for n in (3,9,19):
 x=np.zeros((n,n),dtype=np.int64);ts=descriptors(x);image=draw(ts,n)
 for _ in range(64):
  new=x.copy()
  for p in rng.choice(n*n,size=min(n*n,3),replace=False):new.flat[p]=rng.integers(-1,2)
  changed=np.flatnonzero(x.ravel()!=new.ravel());nt=descriptors(new)
  dirty=[i for i in range(n*n) if any(abs(i%n-p%n)+abs(i//n-p//n)<=4 for p in changed)]
  assert all(i in dirty for i in range(n*n) if nt[i]!=ts[i])
  for i in dirty:image[i//n*16:i//n*16+16,i%n*16:i%n*16+16]=tile(nt[i])
  assert np.array_equal(image,draw(nt,n));frames+=1;pixels+=image.size;x,ts=new,nt
print('DGR2 independent model',frames,'transitions',pixels,'pixel comparisons PASS')
