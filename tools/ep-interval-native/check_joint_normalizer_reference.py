"""Original E8 normalizer vs joint cubic census; exact source crosswalk.
Donors: T5E8DirectionalLatticeExact b998f387, T5E8NormalizerHistoryExact
2990316f, exceptional_e8_centralizer_transport.py 1d70c08b (50fbcea2).
Reference exact arithmetic, not kernel/native acceptance.
"""
import sympy as S
from itertools import product, permutations
E=S.Matrix([[1,0,0,0,0,-1,0,0],[0,0,0,0,0,-1,1,0],[0,1,0,0,0,0,-1,-1],[0,0,0,0,0,0,-1,0],[0,0,1,0,-1,0,0,-1],[0,0,0,0,-1,1,0,0],[0,0,0,1,-1,0,-1,0],[0,0,0,0,-1,0,0,1]])
a,b,c,d,e,f,g,h=S.symbols('a b c d e f g h');xs=(a,b,c,d,e,f,g,h)
A=S.Matrix([a,a+d-h,a-c+2*d,a-c+d+e,a-c+d+f,f,g,a-b+d]).jacobian(xs)
B=S.Matrix([-a+b,-a+c,-a+d+h,-a+e+h,-a+f+h,-a+g+h,-a+h,-a+d]).jacobian(xs)
N=S.Matrix([-c+d+h,-b+d+h,-a+d+h,d,d-g,d-f,d-e,h]).jacobian(xs)
P=list(product(range(3),repeat=2)); L=[(1,0),(0,1),(1,1),(1,2)]
def phase(l,x):return sum(a*b for a,b in zip(l,x))%3
F=S.Matrix([[1]*9]+[[int(phase(l,x)==k)-int(phase(l,x)==2) for x in P] for l in L for k in range(2)])
W=S.diag(*([S.Matrix([[0,-1],[1,-1]])]*4));D=S.eye(8)-W
G=S.diag(*([S.Matrix([[2,-1],[-1,2]])]*4));Q=2*S.eye(8)
for i,j in [(0,1),(1,2),(2,3),(3,4),(4,5),(5,6),(2,7)]:Q[i,j]=Q[j,i]=-1
W0=E.inv()*W*E
# P0 columns are the selected signed, ordered original root pairs.
P0=S.Matrix([[-2,0,1,0,-1,0,0,0],[-4,0,2,-1,-1,0,-1,0],[-6,1,4,-2,-1,0,-1,0],[-5,1,3,-2,-1,0,-1,1],[-4,1,2,-2,-1,0,0,0],[-3,1,1,-1,-1,1,0,0],[-2,1,0,0,0,0,0,0],[-3,1,2,-1,-1,0,-1,0]])
C=P0*D.inv(); J=C*D.inv()
code={(s,t,(s+t)%3,(s+2*t)%3) for s,t in product(range(3),repeat=2)}
def residue(v):return tuple(int(v[2*i]+v[2*i+1])%3 for i in range(4))
def integral(v):return all(x.q==1 for x in v)
def main():
 assert Q.det()==1 and P0.T*Q*P0==G and W0*P0==P0*W and abs(P0.det())==9
 # Complete Z basis generating the code preimage (redundant 10 generators).
 gens=[D[:,i] for i in range(8)]+[S.Matrix([s,0,t,0,(s+t)%3,0,(s+2*t)%3,0]) for s,t in [(1,0),(0,1)]]
 assert all(integral(C*v) for v in gens) and C.T*Q*C==G/3 and abs(C.det())==S.Rational(1,9)
 assert all(integral(C.inv()[:,i]) and residue(C.inv()[:,i]) in code for i in range(8))
 # Original root orbit, not a cardinality-only correspondence.
 rs=[tuple(S.eye(8)[:,0])];seen=set(rs)
 for r in rs:
  v=S.Matrix(r)
  for i in range(8):
   w=list(r);w[i]-=(Q*v)[i];w=tuple(w)
   if w not in seen:seen.add(w);rs.append(w)
 assert len(rs)==240
 roots=set();pairs=0
 for r in rs:
  v=C.inv()*S.Matrix(r)
  assert integral(v) and residue(v) in code and (v.T*G*v)[0]==6
  roots.add(tuple(v));pairs+=1
 assert len(roots)==240
 actions=0
 for name,X in [('centralA',A),('centralB',B),('normalizer',N),('inverseA',A.inv()),('inverseB',B.inv()),('inverseN',N.inv())]:
  raw=E*X*E.inv();raw_u=F.inv()*S.diag(1,raw)*F
  assert not integral(raw_u) and raw.T*G*raw!=G
  R=C.inv()*X*C;T=J.inv()*X*J;U=F.inv()*S.diag(1,T)*F
  assert X.T*Q*X==Q and R.T*G*R==G and T.T*G*T==G
  assert R*W==(W**2 if name in ('normalizer','inverseN') else W)*R
  assert all(integral(R*v) and residue(R*v) in code for v in gens)
  assert {tuple(R*S.Matrix(v)) for v in roots}==roots
  assert integral(9*U) and U.T*U==S.eye(9) and U*S.ones(9,1)==S.ones(9,1)
  assert not integral(U) and min(U)<0
  # No universal permutation, even restricted to mass divisible by 3.
  assert any(not integral(3*U[:,i]) for i in range(9))
  print(name,'9U=',(9*U).tolist(),flush=True);actions+=1
 # All affine phase relabels are genuine permutations, but only linear
 # relabels preserve a character (translations multiply its scalar).
 affine=0
 for a,b,c,d in product(range(3),repeat=4):
  if (a*d-b*c)%3==0:continue
  for s,t in P:
   image=[((a*x+b*y+s)%3,(c*x+d*y+t)%3) for x,y in P]
   assert len(set(image))==9;affine+=1
 assert affine==432
 print('PASS root images',pairs,'actor checks',actions,'affine relabels',affine,'; no kernel/native acceptance')
if __name__=='__main__':main()
