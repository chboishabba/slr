"""DASHI / SLR independent integer reference, not native/kernel acceptance.
Original frame and actors: check_joint_normalizer_reference.py f4d545ab,
T5E8RamifiedHistoryExact 88b4128f, T5E8NormalizerHistoryExact 2990316f.
Classical integer lattice, Fourier and congruence identities.
"""
from itertools import product
from math import gcd
import sympy as s

E=s.Matrix([[1,0,0,0,0,-1,0,0],[0,0,0,0,0,-1,1,0],[0,1,0,0,0,0,-1,-1],[0,0,0,0,0,0,-1,0],[0,0,1,0,-1,0,0,-1],[0,0,0,0,-1,1,0,0],[0,0,0,1,-1,0,-1,0],[0,0,0,0,-1,0,0,1]])
P=s.Matrix([[-2,0,1,0,-1,0,0,0],[-4,0,2,-1,-1,0,-1,0],[-6,1,4,-2,-1,0,-1,0],[-5,1,3,-2,-1,0,-1,1],[-4,1,2,-2,-1,0,0,0],[-3,1,1,-1,-1,1,0,0],[-2,1,0,0,0,0,0,0],[-3,1,2,-1,-1,0,-1,0]])
W=s.diag(*([s.Matrix([[0,-1],[1,-1]])]*4)); W0=E.inv()*W*E
D=s.eye(8)-W0; J=P*(s.eye(8)-W).inv()**2
pts=list(product(range(3),repeat=2)); lines=[(1,0),(0,1),(1,1),(1,2)]
def phase(l,x):return sum(a*b for a,b in zip(l,x))%3
F=s.Matrix([[1]*9]+[[int(phase(l,x)==k)-int(phase(l,x)==2) for x in pts] for l in lines for k in range(2)])
A=3*J*F[1:,:]; B=3*F.inv()[:,1:]*J.inv()
assert all(v.q==1 for v in A) and all(v.q==1 for v in B)
assert A*B==9*s.eye(8) and B*A==9*s.eye(9)-s.ones(9,9)
assert A*s.ones(9,1)==s.zeros(8,1) and s.ones(1,9)*B==s.zeros(1,8)
assert D**2==-3*W0 and D**4==9*W0**2
assert all(v%3==0 for v in B*D**2) and any(v%3 for v in B*D[:,0])
assert all(v%9==0 for v in B*D**4) and any(v%9 for v in B*(D**3)[:,0])
assert all((B[i,j]-B[0,j])%3==0 for i in range(9) for j in range(8))
a,b,c,d,e,f,g,h=s.symbols('a b c d e f g h'); xs=(a,b,c,d,e,f,g,h)
X=s.Matrix([a,a+d-h,a-c+2*d,a-c+d+e,a-c+d+f,f,g,a-b+d]).jacobian(xs)
Y=s.Matrix([-a+b,-a+c,-a+d+h,-a+e+h,-a+f+h,-a+g+h,-a+h,-a+d]).jacobian(xs)
N=s.Matrix([-c+d+h,-b+d+h,-a+d+h,d,d-g,d-f,d-e,h]).jacobian(xs)
actors=[X,Y,N,X.inv(),Y.inv(),N.inv()]; nums=[]
for T in actors:
    U=s.ones(9,9)+B*T*A
    assert U==9*F.inv()*s.diag(1,J.inv()*T*J)*F
    assert U.T*U==81*s.eye(9) and A*U==9*T*A
    assert all(v%3==1 for v in U)
    nums.append(U)
def rows(m):return tuple(tuple(int(v) for v in row) for row in m.tolist())
def mv(m,x):return tuple(sum(a*b for a,b in zip(row,x)) for row in m)
am,bm,um=rows(A),rows(B),list(map(rows,nums)); tested=0; actor_cases=0
for h in product(range(3),repeat=9):
    m=sum(h); z=mv(am,h)
    assert tuple(m+v for v in mv(bm,z))==tuple(9*v for v in h)
    assert all(v%3==0 for v in z)==(m%3==0)
    for u in um:
        n=mv(u,h)
        assert sum(n)==9*m and all(v%3==m%3 for v in n)
        if m%3:assert any(v%9 for v in n)
        actor_cases+=1
    tested+=1
h0=s.ones(9,1);h1=s.Matrix([1,0,2,0,2,1,2,1,0]);tail=s.Matrix([-1,-1,-1,-1,-1,-1,0,-1])
assert sum(h0)==sum(h1)==9 and A*h0==s.zeros(8,1) and A*h1==3*D*tail
assert nums[0]*h0==9*h0 and list(nums[0]*h1)==[12,3,12,12,12,3,12,21,-6]
# The same literal prime source used by the native journal regression.
# Independent CRT chart ordering: use discrete logs modulo 7 and 9/13.
charts=0; readouts=0
for q,r,g2 in [(63,9,2),(91,13,2)]:
    logs1={pow(3,k,7):k%3 for k in range(6)}
    logs2={pow(g2,k,r):k%3 for k in range(6 if r==9 else 12)}
    units=[a for a in range(q) if gcd(a,q)==1]
    base={a:(logs1[a%7],logs2[a%r]) for a in units}
    primes=[p for p in range(2,6) if s.isprime(p)]
    for a,b,c,d in product(range(3),repeat=4):
        if (a*d-b*c)%3==0:continue
        labels={v:((a*x+b*y)%3,(c*x+d*y)%3) for v,(x,y) in base.items()}
        assert len(set(labels.values()))==9
        h=[0]*9; side=0
        for p in primes:
            if p%q not in labels:side+=1;continue
            x,y=labels[p%q];h[3*x+y]+=1
        m=sum(h);z=mv(am,h)
        assert (m,side)==((2,1) if q==63 else (3,0))
        assert tuple(m+v for v in mv(bm,z))==tuple(9*v for v in h)
        for i,j in pts:
            p=73;root=8
            observed=sum(n*pow(root,(i*x+j*y)%3,p) for n,(x,y) in zip(h,pts))%p
            direct=sum(pow(root,(i*labels[v%q][0]+j*labels[v%q][1])%3,p) for v in primes if v%q in labels)%p
            assert observed==direct;readouts+=1
        charts+=1
assert (tested,actor_cases,charts,readouts)==(19683,118098,96,864)
print('PASS',tested,'all-mass roundtrips;',actor_cases,'actor congruences;',charts,'literal-source CRT basis pairs;',readouts,'field readouts; sharp depth witnesses')
