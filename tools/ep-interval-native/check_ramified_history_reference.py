import sympy as s
E=s.Matrix([[1,0,0,0,0,-1,0,0],[0,0,0,0,0,-1,1,0],[0,1,0,0,0,0,-1,-1],[0,0,0,0,0,0,-1,0],[0,0,1,0,-1,0,0,-1],[0,0,0,0,-1,1,0,0],[0,0,0,1,-1,0,-1,0],[0,0,0,0,-1,0,0,1]])
S=s.Matrix([[1,0,0,0,0,-1,0,0],[1,0,0,0,0,-2,1,0],[0,1,0,0,0,0,-1,-1],[0,1,0,0,0,0,-2,-1],[0,0,1,0,-1,0,0,-1],[0,0,1,0,-2,1,0,-1],[0,0,0,1,-1,0,-1,0],[0,0,0,1,-2,0,-1,1]])
W=s.diag(*([s.Matrix([[0,-1],[1,-1]])]*4));D=s.eye(8)-E.inv()*W*E; L=s.diag(*([s.Matrix([[0,1],[-3,3]])]*4));assert S*D==L*S
print('det',S.det(),'inverse',S.inv().tolist())
a,b,c,d,e,f,g,h=s.symbols('a b c d e f g h');xs=(a,b,c,d,e,f,g,h)
A=s.Matrix([a,a+d-h,a-c+2*d,a-c+d+e,a-c+d+f,f,g,a-b+d]).jacobian(xs)
B=s.Matrix([-a+b,-a+c,-a+d+h,-a+e+h,-a+f+h,-a+g+h,-a+h,-a+d]).jacobian(xs)
N=s.Matrix([-c+d+h,-b+d+h,-a+d+h,d,d-g,d-f,d-e,h]).jacobian(xs)
for i,X in enumerate([A,B,N,A.inv(),B.inv(),N.inv()]):
 T=S*X*S.inv();assert T*L==L*((2*s.eye(8)-L)*T if i in (2,5) else T); print(i,T.tolist())
from itertools import product
from random import Random
actors=[S*X*S.inv() for X in [A,B,N,A.inv(),B.inv(),N.inv()]]
T=2*s.eye(8)-L;assert T**6==s.eye(8)
M=[[[int(v) for v in row] for row in X.tolist()] for X in actors]
def mv(m,x):return tuple(sum(a*b for a,b in zip(row,x)) for row in m)
def add(a,b):return tuple(x+y for x,y in zip(a,b))
def split(x):
 d=tuple(x[i+1]%3 for i in range(0,8,2)); y=[]
 for i,t in enumerate(d):
  a,b=x[2*i:2*i+2];y.extend((a-t-b//3,a-t))
 return d,tuple(y)
def lift(d):return tuple(v for t in d for v in (t,t))
def lam(x):return tuple(v for a,b in zip(x[::2],x[1::2]) for v in (b,3*(b-a)))
def twist(x):return tuple(v for a,b in zip(x[::2],x[1::2]) for v in (2*a-b,3*a-b))
def decode(x,n):
 ds=[]
 for _ in range(n):d,x=split(x);ds.append(d)
 return ds,x
def reopen(ds,x):
 for d in reversed(ds):x=add(lift(d),lam(x))
 return x
def at(a,x,n):
 x=mv(M[a],x)
 if a in (2,5):
  for _ in range(n%6):x=twist(x)
 return x
def transport(a,ds,tail):
 c=(0,)*8;out=[]
 for i,d in enumerate(ds):
  e,c=split(add(c,at(a,lift(d),i)));out.append(e)
 return out,add(c,at(a,tail,len(ds)))
zero=(0,)*8; inv=[3,4,5,0,1,2];r=Random(369);q=0;checks=0
for a in range(6):
 assert len({transport(a,[d],zero)[0][0] for d in product(range(3),repeat=4)})==81;q+=81
 for n in (0,1,2,3,6,12,24,64):
  for k in range(32):
   x=tuple(r.randrange(-2**65,2**65) for _ in range(8));ds,t=decode(x,n);assert reopen(ds,t)==x
   y,u=transport(a,ds,t);assert (y,u)==decode(mv(M[a],x),n)
   assert transport(inv[a],y,u)==(ds,t)
   assert transport(a,ds,zero)[0]==y
   assert transport(a,ds[:n//2],zero)[0]==y[:n//2]
   checks+=1
print('PASS',q,'depth-one images;',checks,'signed roundtrip/carry/inverse/prefix cases')
