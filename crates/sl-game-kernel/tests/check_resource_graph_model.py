"""Independent finite resource incidence control, not native execution."""
import random, collections
r=random.Random(369)
ops=add=refuse=retire=visits=densevis=addvis=retvis=0
for trial in range(256):
    graph=[]
    for i in range(80):
        graph.append((r.randrange(1,80),[r.randrange(i) for _ in range(r.randrange(4))] if i else []))
    cap=r.randrange(200,2500); live={}; roots=[]; used=0
    def dense(rs):
        seen=set(); q=list(rs); count=collections.Counter(rs)
        while q:
            a=q.pop()
            if a in seen:continue
            seen.add(a); count.update(graph[a][1]);q.extend(graph[a][1])
        return sum(graph[a][0] for a in seen),dict(count)
    for _ in range(256):
        old=(used,live.copy(),roots.copy()); ops+=1
        if not roots or r.random()<.6:
            a=r.randrange(len(graph)); p=[a]; new={}; inc=collections.Counter(); marginal=0
            while p:
                k=p.pop();visits+=1;addvis+=1
                if k in live:inc[k]+=1
                elif k in new:new[k]+=1
                else:new[k]=1;marginal+=graph[k][0];p.extend(graph[k][1])
            truth,counts=dense(roots+[a]);densevis+=len(counts)
            scratch=r.randrange(0,cap//3+1)
            assert used+marginal==truth
            if truth+scratch<=cap:
                used+=marginal;roots.append(a);live.update(new)
                for k,n in inc.items():live[k]+=n
                add+=1
            else:
                refuse+=1;assert old==(used,live,roots)
        else:
            a=roots.pop(r.randrange(len(roots))); p=[a]
            while p:
                k=p.pop();visits+=1;retvis+=1;live[k]-=1
                if not live[k]:del live[k];used-=graph[k][0];p.extend(graph[k][1])
            retire+=1
        truth,counts=dense(roots)
        assert used==truth and live==counts and used<=cap
print(dict(operations=ops,admitted=add,refused=refuse,retired=retire,incremental_visits=visits,acquisition_visits=addvis,retirement_visits=retvis,dense_candidate_unique_nodes=densevis))
