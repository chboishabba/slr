"""Finite SQL/Git/graph reference controls; not native Rust/PG conformance."""
import hashlib
import itertools
import json
import sqlite3
import subprocess
import tempfile
from pathlib import Path


def stamp(x):
    return hashlib.sha256(json.dumps(x, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def recurrence():
    base = [('w1','c','g','o1','d1','r1','p1',1),
            ('w2','c','g','o2','d1','r1','p1',1),
            ('w3','c','g','o3','d2','r2','p2',1)]
    foreign = [('f1','z','g','o1','d1','r1','p1',1),
               ('f2','c','x','o1','d1','r1','p1',1),
               ('f3','c','g','o1','d3','r1','p2',1),
               ('f4','c','g','o1','d4','r2','p1',1),
               ('f5','c','g','o1','d5','r1','p1',0)]
    n = 0
    with sqlite3.connect(':memory:') as db:
        db.execute('create table work(w text primary key,c text,g text,o text,d text,r text,p text,opened int)')
        db.execute('create table targets(r text,p text,primary key(r,p))')
        db.executemany('insert into targets values (?,?)',[('r1','p1'),('r2','p2')])
        for bits in itertools.product((0,1), repeat=len(foreign)):
            rows = base + [r for r,b in zip(foreign,bits) if b]
            for order in (rows,rows[::-1]):
                db.execute('delete from work')
                db.executemany('insert into work values (?,?,?,?,?,?,?,?)',order)
                for op in (None,'o1','o2','o3','other'):
                    actual = db.execute('select w.w,w.d,w.o from work w join targets t on w.r=t.r and w.p=t.p where w.c=? and w.g=? and (? is null or w.o=?) and w.opened=1 order by w.w',('c','g',op,op)).fetchall()
                    expected = [(r[0],r[4],r[3]) for r in base if op is None or r[3]==op]
                    assert actual == expected
                    demands = {d:('loaded',d) for _,d,_ in actual}
                    rebuilt = [(w,demands[d][1],o) for w,d,o in actual]
                    assert rebuilt == expected
                    if op is None:
                        assert len(actual)==3 and len(demands)==2
                    n += 1
    return n


def selection():
    # Explicit absence, replacement, revoked review and return-to-same-rev.
    statuses = ['owner_unavailable','revision_untracked','head_absent','review_not_current','revision_replaced','current']
    n = 0
    for a,b in itertools.product(statuses,repeat=2):
        for same_transition in (False,True):
            old = {'status':a,'current':a=='current','transition':'T1'}
            new = {'status':b,'current':b=='current','transition':'T1' if same_transition else 'T2'}
            assert (old['current'] and new['current']) == (a==b=='current')
            assert (stamp(old)==stamp(new)) == (a==b and same_transition)
            n += 1
    return n


def scope_closure():
    # Exact reachability on the declared bipartite graph. Foreign output
    # cannot connect seed to otherwise unrelated local consumer.
    local = ('c','q','p')
    foreign = ('c','q','foreign')
    edges = [('seed',local+('a',),3),('a-out',local+('b',),6),('b-out',local+('a',),9),('foreign-out',local+('u',),3)]
    outputs = [(local+('a',),'a-out'),(local+('b',),'b-out')]
    extras = [('seed',foreign+('x',),3),('a-out',foreign+('x',),6),('b-out',foreign+('x',),9)]
    def closure(es,os):
        es = [e for e in es if e[1][:3]==local]
        os = [o for o in os if o[0][:3]==local]
        reached={'seed'}; wakes=set()
        while True:
            new_wakes={(c,h) for s,c,h in es if s in reached}
            new_reached=reached|{s for c,s in os if any(k==c for k,_ in new_wakes)}
            if reached==new_reached and wakes==new_wakes:
                return reached,wakes
            reached,wakes=new_reached,new_wakes
    expected=closure(edges,outputs)
    assert expected[0]=={'seed','a-out','b-out'} and len(expected[1])==3
    n=0
    for bits in itertools.product((0,1),repeat=len(extras)):
        for add_output in (False,True):
            es=edges+[e for e,b in zip(extras,bits) if b]
            os=outputs+([(foreign+('x',),'foreign-out')] if add_output else [])
            assert closure(es,os)==expected
            n+=1
    return n


def git_observer():
    # Exercise the actual pinned Git commands against a disposable local repo.
    # This is not an execution of the Rust CommandPort.
    with tempfile.TemporaryDirectory() as root:
        def git(*args):
            return subprocess.check_output(['git','--no-replace-objects','-C',root,*args],stderr=subprocess.DEVNULL)
        git('init','-q'); git('config','user.name','Reference'); git('config','user.email','reference@example.invalid')
        git('commit','--allow-empty','-qm','absent')
        absent=git('rev-parse','HEAD').decode().strip()
        Path(root,'architecture.md').write_text('unreviewed architecture\n')
        git('add','architecture.md');git('commit','-qm','present')
        present=git('rev-parse','HEAD').decode().strip()
        def observe(rev):
            assert git('rev-parse','--verify',rev+'^{commit}').decode().strip()==rev
            return git('ls-tree','-z','--full-tree',rev,'--','architecture.md')
        assert observe(absent)==b''
        listing=observe(present)
        assert listing.endswith(b'\tarchitecture.md\0') and listing.count(b'\0')==1
        assert observe(absent)==b''  # current HEAD is present, pinned old tree is not
        try:
            observe('0'*40)
        except subprocess.CalledProcessError:
            pass
        else:
            raise AssertionError('missing commit treated as path absence')
    return 4


if __name__=='__main__':
    print('recurrent SQL incidence cases:',recurrence())
    print('selection observation pairs:',selection())
    print('scoped closure cases:',scope_closure())
    print('actual local Git controls:',git_observer())
