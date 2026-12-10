"""Exact joint cubic census, ramified tetracode and E8 glue controls."""
from itertools import product, combinations
from fractions import Fraction
from math import gcd, isqrt
import sympy as S
from sympy.matrices.normalforms import smith_normal_form
from sympy.polys.domains import ZZ

P=list(product(range(3),repeat=2))
L=[(1,0),(0,1),(1,1),(1,2)]
def phase(l,x):return sum(a*b for a,b in zip(l,x))%3
def encode(h):
    M=sum(h); pairs=[]
    for l in L:
        b=[sum(n for x,n in zip(P,h) if phase(l,x)==j) for j in range(3)]
        pairs.append((b[0]-b[1],b[0]-b[2]))
    return M,pairs

def reopen(M,pairs):
    b=[]
    for u,v in pairs:
        assert (M+u+v)%3==0
        a=(M+u+v)//3;b.append((a,a-u,a-v))
    nums=[sum(b[i][phase(l,x)] for i,l in enumerate(L))-M for x in P]
    assert all(n%3==0 for n in nums)
    return tuple(n//3 for n in nums)

def coeff(pairs):return tuple(z for u,v in pairs for z in (v,v-u))
def decode_e8(x):
    a,b,c,d,e,f,g,h=x
    return (a-b-d,-b+c-2*d-f+h,-2*b-2*d+e-2*f+h,-b-2*d-f+g,-b-d-f,-b-d,-d,-b-d-f+h)
def encode_e8(x):
    a,b,c,d,e,f,g,h=x
    return (a-f,-f+g,b-g-h,-g,c-e-h,-e+f,d-e-g,-e+h)
def divided(pairs):
    out=[]
    for u,v in pairs:
        a,b=v,v-u
        assert (2*a-b)%3==0 and (a+b)%3==0
        out.append(((2*a-b)//3,(a+b)//3))
    return out

def main():
    F=S.Matrix([[1]*9]+[[int(phase(l,x)==0)-int(phase(l,x)==t) for x in P] for l in L for t in (1,2)])
    assert abs(F.det())==3**7
    assert [abs(smith_normal_form(F,domain=ZZ)[i,i]) for i in range(9)]==[1,1,1,3,3,3,3,3,9]
    roots=set();code=set();roundtrips=fields=seams=0
    for h in product(range(3),repeat=9):
        M,pairs=encode(h);assert reopen(M,pairs)==h
        assert encode_e8(decode_e8(coeff(pairs)))==coeff(pairs)
        roundtrips+=1
        if M%3==0:
            v=divided(pairs);c=tuple((a+b)%3 for a,b in v)
            s,t=c[:2];assert c==(s,t,(s+t)%3,(s+2*t)%3);code.add(c)
    assert len(code)==9
    # Actual norm-two vectors in A8 + its two index-three glue cosets.
    # Store 3*y so all checks are integral.
    for i in range(9):
        for j in range(9):
            if i!=j:roots.add(tuple(3*(k==i)-3*(k==j) for k in range(9)))
    for I in combinations(range(9),3):
        x=tuple(2 if k in I else -1 for k in range(9));roots.add(x);roots.add(tuple(-a for a in x))
    assert len(roots)==240
    images=set()
    for y3 in roots:
        assert sum(y3)==0 and sum(a*a for a in y3)==18
        x=tuple((a-y3[0])//3 for a in y3);assert all(3*b==a-y3[0] for a,b in zip(y3,x))
        M,pairs=encode(x);assert M%3==0
        v=divided(pairs);c=tuple((a+b)%3 for a,b in v);assert c in code
        assert sum(a*a-a*b+b*b for a,b in v)==3
        images.add(tuple(z for pair in v for z in pair))
    assert len(images)==240
    # Genuine independent order-three pair on U(63)=C6 x C6.
    lab={pow(29,i,63)*pow(10,j,63)%63:(i%3,j%3) for i in range(6) for j in range(6)}
    assert set(lab)=={i for i in range(63) if gcd(i,63)==1} and set(lab.values())==set(P)
    primes=[n for n in range(2,102) if all(n%d for d in range(2,isqrt(n)+1))]
    def census(ps):return tuple(sum(lab.get(n%63)==x for n in ps) for x in P)
    h=census(primes);M,pairs=encode(h)
    for p,z in [(7,2),(13,3),(37,10),(73,8)]:
        assert z!=1 and (1+z+z*z)%p==0
        for k in P:
            expected=sum(pow(z,phase(k,lab[n%63]),p) for n in primes if n%63 in lab)%p
            got=M%p if k==(0,0) else next((v+(v-u)*z)%p if t==1 else (u+(u-v)*z)%p for l,(u,v) in zip(L,pairs) for t in (1,2) if tuple(t*a%3 for a in l)==k)
            assert got==expected;fields+=1
        for m in (1,2,3,5,11,37,100,101):
            a,A=encode(census([n for n in primes if n<=m]));b,B=encode(census([n for n in primes if n>m]))
            assert a+b==M and [(u+x,v+y) for (u,v),(x,y) in zip(A,B)]==pairs;seams+=1
    # Same two marginals, different mixed character.
    A=(1,0,0,0,1,0,0,0,1);B=(0,1,0,0,0,1,1,0,0)
    assert encode(A)[1][:2]==encode(B)[1][:2] and encode(A)!=encode(B)
    print(f'PASS joint_roundtrips={roundtrips} fields={fields} seams={seams} tetracode={len(code)} E8_roots={len(images)} determinant={abs(F.det())}')
if __name__=='__main__':main()
