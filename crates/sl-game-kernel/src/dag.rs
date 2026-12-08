//! Persistent, action-oriented, horizon-indexed acquisition DAG.
//! Unlike value-only symmetry memoization, keys must preserve action labels.
//! Parent propagation uses a decreasing horizon on every edge (acyclic).
use crate::{Game,Interval,history::{HistoryChess,SearchKey},sudoku::Sudoku,go::{Go,GoKey}};
use std::{collections::{HashMap,VecDeque},hash::Hash,mem::size_of};
use crate::resources::{Allocation,Ledger,Usage};
use crate::resource_graph::{GraphLedger,ResourceNode};
pub trait DagGame:Game{
    type Key:Eq+Hash;
    fn action_key(&self)->Self::Key;
    /// Fixed-horizon state adapters cannot be silently queried at another depth.
    fn query_horizon(&self)->Option<u16>{None}
    /// Explicit stable inventory, empty only for inline-only state/key/moves.
    fn allocations(&self)->Vec<Allocation>;
    fn resource_roots(&self)->Vec<&dyn ResourceNode>;
    fn local_payload(&self)->usize{0}
    /// Scheduling only: one integer per legal action, larger is preferred.
    fn acquisition_priorities(&self,moves:&[Self::Move])->Vec<i32>{vec![0;moves.len()]}
}
impl DagGame for HistoryChess{
    type Key=SearchKey;
    fn action_key(&self)->Self::Key{self.search_key()}
    fn allocations(&self)->Vec<Allocation>{HistoryChess::allocations(self)}
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{HistoryChess::resource_roots(self)}
    fn local_payload(&self)->usize{self.replay_payload()}
}
impl DagGame for Sudoku{
    type Key=[u8;81];
    fn action_key(&self)->Self::Key{*self.cells()}
    fn allocations(&self)->Vec<Allocation>{vec![]}
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{vec![]}
}
impl DagGame for Go{
    type Key=GoKey;
    fn action_key(&self)->Self::Key{self.oriented_key()}
    fn allocations(&self)->Vec<Allocation>{Go::allocations(self)}
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{Go::resource_roots(self)}
    fn acquisition_priorities(&self,moves:&[Self::Move])->Vec<i32>{self.geometry_priorities(moves)}
}
type Id=usize;
// Detached edges contain either an unknown range or an exact value receipt.
// No partial result is silently narrowed during eviction.
struct Edge<M>{action:M,child:Option<Id>,retained:Interval,priority:i32}
struct Node<G:DagGame>{
    state:G,depth:u16,bounds:Interval,parents:Vec<Id>,children:Option<Vec<Edge<G::Move>>>,
    roots:Vec<usize>,local_charge:usize,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Limits{pub nodes:usize,pub edges:usize}
impl Default for Limits{fn default()->Self{Self{nodes:65536,edges:1048576}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Stop{Exact,Budget,Residency,Payload}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ResourceConfig{pub payload_cap:usize,pub external_reserved:usize}
impl Default for ResourceConfig{fn default()->Self{Self{payload_cap:256*1024*1024,external_reserved:0}}}
#[derive(Default,Debug)]
pub struct DagMeter{
    pub expansions:u64,pub generated:u64,pub intern_probes:u64,pub reused:u64,
    pub selection_edges:u64,pub propagation_edges:u64,pub recomputed:u64,
    pub steps:u64,pub materialized:u64,pub evicted:u64,pub gc_scanned:u64,
    pub refusals:u64,pub resets:u64,pub priority_batches:u64,pub priority_actions:u64,
    pub resource_acquire_visits:u64,pub resource_retire_visits:u64,pub resource_plan_visits:u64,pub scratch_refusals:u64,
    pub proof_cost_edges:u64,
}
pub struct Dag<G:DagGame>{
    nodes:Vec<Option<Node<G>>>,free:Vec<Id>,index:HashMap<(G::Key,u16),Id>,
    root:Id,meter:DagMeter,limits:Limits,edges:usize,last_stop:Stop,geometry_order:bool,ledger:GraphLedger,scratch_per_step:usize,proof_scan_budget:usize,
}
enum Demand{Expand(Id),Attach(Id,usize)}
impl<G:DagGame> Dag<G>{
    pub fn new(state:G,depth:u16)->Self{Self::with_limits(state,depth,Limits::default()).expect("valid default limits")}
    pub fn with_limits(state:G,depth:u16,limits:Limits)->Result<Self,&'static str>{
        Self::with_resources(state,depth,limits,ResourceConfig::default())
    }
    pub fn with_resources(state:G,depth:u16,limits:Limits,resources:ResourceConfig)->Result<Self,&'static str>{
        if limits.nodes==0{return Err("node limit must be positive");}
        if state.query_horizon().is_some_and(|h|h!=depth){return Err("query horizon mismatch");}
        let ledger=GraphLedger::new(resources.payload_cap,resources.external_reserved)?;
        let mut d=Self{nodes:vec![],free:vec![],index:HashMap::new(),root:0,meter:DagMeter::default(),limits,edges:0,last_stop:Stop::Budget,geometry_order:false,ledger,scratch_per_step:0,proof_scan_budget:0};
        let local=Self::local_charge(&state);
        d.root=d.insert(state,depth,local)?;Ok(d)
    }
    pub fn payload(&self)->Usage{self.ledger.usage()}
    pub fn payload_cap(&self)->usize{self.ledger.cap()}
    pub fn shared_objects(&self)->usize{self.ledger.objects()}
    pub fn configure_scratch(&mut self,bytes:usize){self.scratch_per_step=bytes;}
    pub fn configure_proof_order(&mut self,edge_scans:usize){self.proof_scan_budget=edge_scans.min(4096);}
    pub fn scratch_reserved(&self)->usize{self.ledger.scratch()}
    /// Expensive diagnostic: rebuild ownership from actual live state payloads.
    /// No call in the hot acquisition path.
    pub fn audit_payload(&self)->Result<(),&'static str>{
        self.ledger.audit_roots(self.nodes.iter().flatten().flat_map(|n|n.roots.iter().copied()))?;
        let mut audit=GraphLedger::new(self.ledger.cap(),self.payload().reserved)?;
        let mut union=std::collections::BTreeMap::new();let mut edges=0usize;
        for n in self.nodes.iter().flatten(){
            let roots=n.state.resource_roots();
            if roots.iter().map(|r|r.allocation().address).collect::<Vec<_>>()!=n.roots{return Err("changed resource roots");}
            audit.add(n.local_charge,&roots)?;
            for a in Ledger::canonical(n.state.allocations())?{
                if let Some(old)=union.insert(a.address,a.bytes){if old!=a.bytes{return Err("conflicting payload size");}}
            }
            edges+=n.children.as_ref().map_or(0,Vec::len);
        }
        if edges!=self.edges{return Err("edge count mismatch");}
        audit.add(Self::edge_charge(edges),&[])?;
        if !audit.same_live(&self.ledger)||union.len()!=self.shared_objects()||
            union.values().sum::<usize>()!=self.payload().shared{return Err("payload ledger mismatch");}Ok(())
    }
    /// Audit actual live index, free slots, bidirectional incidences,
    /// horizon and range, legal action inventory and attached successor keys.
    /// Detached exact values remain receipts, NOT independently proved leaves.
    /// Explicit diagnostic work caps; no mutation of the DAG or its values.
    pub fn audit_graph(&self,node_cap:usize,edge_cap:usize)->Result<usize,&'static str>
    where G::Move:Eq{
        use std::collections::BTreeSet;
        if self.nodes.len()>node_cap||self.edges>edge_cap{return Err("graph audit work limit");}
        if self.nodes.get(self.root).and_then(Option::as_ref).is_none(){return Err("missing root");}
        let free:BTreeSet<_>=self.free.iter().copied().collect();
        if free.len()!=self.free.len()||free.iter().any(|&i|i>=self.nodes.len()){return Err("invalid free slots");}
        let mut live=0;let mut edges=0;let mut detached=0;
        let mut parents=vec![BTreeSet::<Id>::new();self.nodes.len()];
        for (id,slot) in self.nodes.iter().enumerate(){
            let Some(n)=slot else{if !free.contains(&id){return Err("untracked free slot");}continue;};
            live+=1;
            if free.contains(&id)||self.index.get(&(n.state.action_key(),n.depth))!=Some(&id){return Err("index mismatch");}
            if n.state.query_horizon().is_some_and(|h|h!=n.depth){return Err("horizon mismatch");}
            let range=n.state.score_range();
            let within=|b:Interval|range.lower()<=b.lower()&&b.lower()<=b.upper()&&b.upper()<=range.upper();
            if !within(n.bounds){return Err("node bound outside score range");}
            let terminal=n.state.terminal().or_else(||(n.depth==0).then(||n.state.evaluate()));
            if let Some(es)=&n.children{
                if terminal.is_some()||es.is_empty(){return Err("terminal or empty expanded node");}
                let ms=n.state.moves();
                if ms.len()!=es.len()||ms.iter().any(|m|es.iter().filter(|e|&e.action==m).count()!=1){
                    return Err("legal action inventory mismatch");
                }
                edges+=es.len();if edges>edge_cap{return Err("graph audit work limit");}
                let mut aggregate:Option<Interval>=None;
                for e in es{
                    if !within(e.retained){return Err("invalid retained interval");}
                    let b=if let Some(c)=e.child{
                        let child=self.nodes.get(c).and_then(Option::as_ref).ok_or("dangling child")?;
                        if n.depth.checked_sub(1)!=Some(child.depth){return Err("edge horizon mismatch");}
                        if child.state.score_range()!=range||n.state.successor(&e.action).action_key()!=child.state.action_key(){
                            return Err("attached successor mismatch");
                        }
                        parents[c].insert(id);child.bounds
                    }else{
                        if e.retained.is_exact(){detached+=1;}
                        else if e.retained!=range{return Err("detached partial value");}
                        e.retained
                    };
                    if !within(b){return Err("edge interval outside range");}
                    aggregate=Some(match aggregate{None=>b,Some(a)=>a.join(b,n.state.maximizing())});
                }
                if aggregate!=Some(n.bounds){return Err("node aggregate mismatch");}
            }else if n.bounds!=range&&terminal.map(Interval::exact)!=Some(n.bounds){
                return Err("unexpanded value without terminal evidence");
            }
        }
        if live!=self.index.len()||edges!=self.edges||live>self.limits.nodes||edges>self.limits.edges{
            return Err("resident cardinality mismatch");
        }
        for (id,n) in self.nodes.iter().enumerate(){if let Some(n)=n{
            let actual:BTreeSet<_>=n.parents.iter().copied().collect();
            if actual.len()!=n.parents.len()||actual!=parents[id]{return Err("reverse parent incidence mismatch");}
        }}
        Ok(detached)
    }
    pub(crate) fn set_payload_cap(&mut self,cap:usize)->Result<(),&'static str>{self.ledger.set_cap(cap)}
    pub fn reserve_external(&mut self,bytes:usize)->Result<(),&'static str>{self.ledger.set_reserved(bytes)}
    fn local_charge(state:&G)->usize{
        size_of::<Option<Node<G>>>().saturating_add(size_of::<((G::Key,u16),Id)>())
            .saturating_add(size_of::<Id>()).saturating_add(state.local_payload())
            .saturating_add(state.resource_roots().len().saturating_mul(size_of::<usize>()))
    }
    fn edge_charge(n:usize)->usize{n.saturating_mul(size_of::<Edge<G::Move>>()+size_of::<Id>())}
    fn retire_charge(&mut self,n:&Node<G>){
        self.meter.resource_retire_visits+=self.ledger.remove(n.local_charge,&n.roots) as u64;
        self.ledger.remove(Self::edge_charge(n.children.as_ref().map_or(0,Vec::len)),&[]);
    }
    fn n(&self,id:Id)->&Node<G>{self.nodes[id].as_ref().expect("live node")}
    fn nmut(&mut self,id:Id)->&mut Node<G>{self.nodes[id].as_mut().expect("live node")}
    fn insert(&mut self,state:G,depth:u16,local_charge:usize)->Result<Id,&'static str>{
        if state.query_horizon().is_some_and(|h|h!=depth){return Err("query horizon mismatch");}
        let resource_roots=state.resource_roots();
        let roots=resource_roots.iter().map(|r|r.allocation().address).collect();
        self.meter.resource_acquire_visits+=self.ledger.add(local_charge,&resource_roots)? as u64;
        drop(resource_roots);
        let key=(state.action_key(),depth);
        let bounds=state.score_range();
        let node=Node{state,depth,bounds,parents:vec![],children:None,roots,local_charge};
        let id=if let Some(id)=self.free.pop(){self.nodes[id]=Some(node);id}
        else{let id=self.nodes.len();self.nodes.push(Some(node));id};
        assert!(self.index.insert(key,id).is_none());Ok(id)
    }
    fn lookup(&mut self,state:&G,depth:u16)->Option<Id>{
        self.meter.intern_probes+=1;
        let found=self.index.get(&(state.action_key(),depth)).copied();
        if found.is_some(){self.meter.reused+=1;}found
    }
    fn edge_bounds(&self,e:&Edge<G::Move>)->Interval{e.child.map(|id|self.n(id).bounds).unwrap_or(e.retained)}
    pub fn root_state(&self)->&G{&self.n(self.root).state}
    pub fn bounds(&self)->Interval{self.n(self.root).bounds}
    pub fn meter(&self)->&DagMeter{&self.meter}
    pub fn resident_nodes(&self)->usize{self.index.len()}
    pub fn resident_edges(&self)->usize{self.edges}
    pub fn limits(&self)->Limits{self.limits}
    pub fn last_stop(&self)->Stop{self.last_stop}
    /// Set before the first acquisition. Changing policy never changes values.
    pub fn enable_geometry_order(&mut self)->bool{
        if self.meter.expansions!=0{return false;}self.geometry_order=true;true
    }
    pub fn alternatives(&self)->Vec<(&G::Move,Interval)>{
        self.n(self.root).children.as_ref().map(|es|es.iter().map(|e|(&e.action,self.edge_bounds(e))).collect()).unwrap_or_default()
    }
    pub fn certified(&self)->Option<&G::Move>{
        let max=self.n(self.root).state.maximizing();let es=self.alternatives();
        es.iter().enumerate().find(|(i,(_,a))|es.iter().enumerate().all(|(j,(_,b))|
            *i==j||if max{a.lower()>=b.upper()}else{a.upper()<=b.lower()})).map(|(_, (m,_))|*m)
    }
    /// Exact value receipts are not concrete witnesses. An evicted leaf
    /// can require a separate replay; never return an unacquired state.
    pub fn certified_leaf(&self)->Option<&G>{
        let mut id=self.root;
        loop{
            let n=self.n(id);if !n.bounds.is_exact(){return None;}
            let Some(es)=&n.children else{return Some(&n.state);};
            let max=n.state.maximizing();
            id=es.iter().enumerate().find_map(|(i,e)|{
                let v=self.edge_bounds(e);
                if !v.is_exact()||!es.iter().enumerate().all(|(j,f)|{
                    let w=self.edge_bounds(f);i==j||if max{v.lower()>=w.upper()}else{v.upper()<=w.lower()}
                }){return None;}e.child
            })?;
        }
    }
    /// Reopen an exact optimal successor when its concrete witness was
    /// retired. Changes the root deliberately; a missing node starts with
    /// unknown bounds, not a forged terminal certificate. Returns the
    /// retained expected value for comparison with reacquisition.
    pub fn reopen_exact_successor(&mut self)->Option<i32>{
        let n=self.n(self.root);
        if !n.bounds.is_exact()||n.depth==0{return None;}
        let es=n.children.as_ref()?;
        let expected=n.bounds.lower();
        let e=es.iter().find(|e|{
            let b=self.edge_bounds(e);b.is_exact()&&b.lower()==expected
        })?;
        let depth=n.depth-1;let action=e.action.clone();
        self.meter.steps+=1;
        if self.ledger.begin_scratch(self.scratch_per_step).is_err(){self.meter.scratch_refusals+=1;self.last_stop=Stop::Payload;return None;}
        let state=self.n(self.root).state.successor(&action);self.meter.materialized+=1;
        let result=self.reroot(state,depth);self.ledger.end_scratch();
        if result.is_err(){self.last_stop=Stop::Payload;return None;}
        assert!(self.bounds().lower()<=expected&&expected<=self.bounds().upper());
        Some(expected)
    }
    // Optional bounded proof/disproof cost estimate. Transpositions can
    // double-count descendants; these numbers are scheduling only.
    const COST_INF:u32=1_000_000;
    fn known_cost(b:Interval,t:i32)->Option<(u32,u32)>{
        if b.lower()>=t{Some((0,Self::COST_INF))}
        else if b.upper()<t{Some((Self::COST_INF,0))}else{None}
    }
    fn proof_cost(&self,id:Id,t:i32,left:&mut usize,memo:&mut HashMap<Id,(u32,u32)>,level:u8)->(u32,u32){
        let n=self.n(id);
        if let Some(v)=Self::known_cost(n.bounds,t){return v;}
        if let Some(&v)=memo.get(&id){return v;}
        let Some(es)=&n.children else{return (1,1);};
        if level==0||es.len()>*left{return (1,1);}
        *left-=es.len();let max=n.state.maximizing();
        let mut value=if max{(Self::COST_INF,0u32)}else{(0u32,Self::COST_INF)};
        for e in es{
            let v=Self::known_cost(self.edge_bounds(e),t).unwrap_or_else(||{
                e.child.map_or((2,2),|c|self.proof_cost(c,t,left,memo,level-1))
            });
            value=if max{(value.0.min(v.0),value.1.saturating_add(v.1).min(Self::COST_INF))}
                else{(value.0.saturating_add(v.0).min(Self::COST_INF),value.1.min(v.1))};
        }
        memo.insert(id,value);value
    }
    /// Root-directed Boolean threshold. For V>=t a max node is
    /// existential and a min node universal. The same unresolved query
    /// descends through every edge. The default optimistic order is
    /// equivalent to the original local selector; optional proof-cost
    /// ordering changes scheduling, never admissible bounds.
    fn select(&mut self)->Option<Demand>{
        let root=self.bounds();if root.is_exact(){return None;}
        let t=((root.lower() as i64+root.upper() as i64+1).div_euclid(2)) as i32;
        debug_assert!(root.lower()<t&&t<=root.upper());
        let mut id=self.root;let mut memo=HashMap::new();let mut left=self.proof_scan_budget;
        let demand=loop{
            let n=self.n(id);
            debug_assert!(n.bounds.lower()<t&&t<=n.bounds.upper());
            let Some(es)=&n.children else{break Demand::Expand(id);};
            let max=n.state.maximizing();let count=es.len();
            let (i,child)=es.iter().enumerate().filter_map(|(i,e)|{
                let b=self.edge_bounds(e);
                (b.lower()<t&&t<=b.upper()).then_some((i,e.child,b))
            }).max_by_key(|(i,c,b)|{
                let cost=if self.proof_scan_budget==0{0}else{
                    let v=c.map_or((2,2),|id|self.proof_cost(id,t,&mut left,&mut memo,32));
                    if max{v.0}else{v.1}
                };
                (std::cmp::Reverse(cost),if max{b.upper()}else{-b.lower()},es[*i].priority,std::cmp::Reverse(*i))
            }).map(|(i,c,_)|(i,c)).expect("unresolved threshold has straddling child");
            self.meter.selection_edges+=count as u64;
            if let Some(c)=child{id=c;}else{break Demand::Attach(id,i);}
        };
        self.meter.proof_cost_edges+=(self.proof_scan_budget-left) as u64;Some(demand)
    }
    fn aggregate(&mut self,id:Id)->bool{
        let n=self.n(id);let Some(es)=&n.children else{return false;};
        let count=es.len();let max=n.state.maximizing();
        let next=es.iter().map(|e|self.edge_bounds(e)).reduce(|a,b|a.join(b,max)).expect("nonempty moves");
        let old=n.bounds;
        self.meter.recomputed+=1;self.meter.propagation_edges+=count as u64;
        assert!(old.lower()<=next.lower()&&next.upper()<=old.upper(),"nonmonotone refinement");
        self.nmut(id).bounds=next;old!=next
    }
    fn propagate(&mut self,id:Id){
        let mut q:VecDeque<Id>=self.n(id).parents.iter().copied().collect();
        while let Some(p)=q.pop_front(){if self.aggregate(p){q.extend(self.n(p).parents.iter().copied());}}
    }
    // Remove an unreachable component as a whole. No retained node can
    // have an outgoing edge into the garbage set by reachability closure.
    fn collect(&mut self){
        let mut live=vec![false;self.nodes.len()];let mut q=vec![self.root];
        while let Some(id)=q.pop(){
            if live[id]{continue;}live[id]=true;
            if let Some(es)=&self.n(id).children{q.extend(es.iter().filter_map(|e|e.child));}
        }
        self.meter.gc_scanned+=self.nodes.len() as u64;
        for id in 0..self.nodes.len(){
            if live[id]{self.nmut(id).parents.retain(|p|live[*p]);}
            else if let Some(n)=self.nodes[id].take(){
                self.retire_charge(&n);
                self.edges-=n.children.as_ref().map_or(0,Vec::len);
                self.index.remove(&(n.state.action_key(),n.depth));self.free.push(id);self.meter.evicted+=1;
            }
        }
    }
    // Eviction of an exact node replaces EVERY incoming edge with its
    // exact interval. Outgoing reverse incidence is removed before reuse.
    fn evict_exact(&mut self,id:Id){
        let n=self.nodes[id].take().expect("live exact victim");
        assert!(n.bounds.is_exact()&&id!=self.root);
        self.retire_charge(&n);
        for p in n.parents{
            for e in self.nmut(p).children.as_mut().expect("incoming parent"){
                if e.child==Some(id){e.child=None;e.retained=n.bounds;}
            }
        }
        if let Some(es)=n.children{
            self.edges-=es.len();
            for e in es{if let Some(c)=e.child{self.nmut(c).parents.retain(|p|*p!=id);}}
        }
        self.index.remove(&(n.state.action_key(),n.depth));self.free.push(id);self.meter.evicted+=1;
    }
    fn room(&mut self,nodes:usize,edges:usize,local:usize,roots:&[&dyn ResourceNode])->bool{
        let logical=|d:&Self|nodes<=d.limits.nodes-d.resident_nodes()&&edges<=d.limits.edges-d.edges;
        let fits=|d:&mut Self|{
            if !logical(d){return false;}
            let Ok(p)=d.ledger.plan(roots)else{return false;};
            d.meter.resource_plan_visits+=p.visited as u64;
            d.ledger.can_commit(local,&p)
        };
        if fits(self){return true;}
        self.collect();
        while !fits(self){
            let victim=self.nodes.iter().enumerate().find(|(i,n)|*i!=self.root&&n.as_ref().is_some_and(|n|n.bounds.is_exact())).map(|(i,_)|i);
            self.meter.gc_scanned+=self.nodes.len() as u64;
            let Some(id)=victim else{
                self.last_stop=if logical(self){Stop::Payload}else{Stop::Residency};return false;
            };
            self.evict_exact(id);
        }
        true
    }
    /// Reserve the configured transition scratch before constructing a
    /// successor/replay; release on every ordinary success/refusal path.
    /// The reservation is a declared payload allowance, not RSS.
    pub(crate) fn reroot_from(&mut self,depth:u16,
        produce:impl FnOnce(&G)->Result<G,String>)->Result<(),String>{
        self.ledger.begin_scratch(self.scratch_per_step)?;
        let result=produce(self.root_state()).and_then(|state|self.reroot(state,depth).map_err(str::to_owned));
        self.ledger.end_scratch();result
    }
    pub fn reroot(&mut self,state:G,depth:u16)->Result<(),&'static str>{
        if state.query_horizon().is_some_and(|h|h!=depth){return Err("query horizon mismatch");}
        if let Some(id)=self.lookup(&state,depth){self.root=id;self.last_stop=Stop::Budget;return Ok(());}
        let local=Self::local_charge(&state);let roots=state.resource_roots();
        let p=self.ledger.plan(&roots)?;
        self.meter.resource_plan_visits+=p.visited as u64;
        if self.resident_nodes()==self.limits.nodes||!self.ledger.can_commit(local,&p){
            // Full standalone traversal only when pressure requires reset.
            let mut empty=GraphLedger::new(self.ledger.cap(),self.ledger.usage().reserved)?;
            empty.begin_scratch(self.ledger.scratch())?;
            let p=empty.plan(&roots)?;self.meter.resource_plan_visits+=p.visited as u64;
            if !empty.can_commit(local,&p){return Err("new root exceeds payload cap");}
            self.meter.evicted+=self.resident_nodes() as u64;self.meter.resets+=1;
            for id in 0..self.nodes.len(){if let Some(n)=self.nodes[id].take(){self.retire_charge(&n);}}
            self.nodes=Vec::new();self.free=Vec::new();self.index=HashMap::new();self.edges=0;
        }
        drop(roots);
        self.root=self.insert(state,depth,local)?;
        self.last_stop=Stop::Budget;Ok(())
    }
    fn expand(&mut self,id:Id)->bool{
        let n=self.n(id);
        if let Some(v)=n.state.terminal().or_else(||(n.depth==0).then(||n.state.evaluate())){
            assert!((n.bounds.lower()..=n.bounds.upper()).contains(&v));
            self.meter.expansions+=1;self.nmut(id).bounds=Interval::exact(v);self.propagate(id);return true;
        }
        let moves=n.state.moves();assert!(!moves.is_empty());
        let bound=n.state.score_range();
        self.meter.generated+=moves.len() as u64;
        let priorities=if self.geometry_order{
            let result=self.n(id).state.acquisition_priorities(&moves);
            assert_eq!(result.len(),moves.len());self.meter.priority_batches+=1;
            self.meter.priority_actions+=moves.len() as u64;result
        }else{vec![0;moves.len()]};
        let charge=Self::edge_charge(moves.len());
        if !self.room(0,moves.len(),charge,&[]){return false;}
        self.ledger.add(charge,&[]).expect("admitted edge payload");
        self.edges+=moves.len();self.meter.expansions+=1;
        self.nmut(id).children=Some(moves.into_iter().zip(priorities).map(|(action,priority)|Edge{action,child:None,retained:bound,priority}).collect());
        true
    }
    fn attach(&mut self,id:Id,i:usize)->bool{
        // Select first, materialise only that successor. Even a refused
        // attempt is counted; temporary state is outside resident-node cap.
        let n=self.n(id);let depth=n.depth-1;
        let state=n.state.successor(&n.children.as_ref().unwrap()[i].action);
        assert_eq!(state.score_range(),n.state.score_range());
        assert!(!state.query_horizon().is_some_and(|h|h!=depth));self.meter.materialized+=1;
        let c=if let Some(c)=self.lookup(&state,depth){c}
            else{
                let local=Self::local_charge(&state);let roots=state.resource_roots();
                if !self.room(1,0,local,&roots){return false;}
                drop(roots);self.insert(state,depth,local).expect("admitted node payload")
            };
        if !self.n(c).parents.contains(&id){self.nmut(c).parents.push(id);}
        self.nmut(id).children.as_mut().unwrap()[i].child=Some(c);
        if self.aggregate(id){self.propagate(id);}true
    }
    pub fn refine(&mut self,additional_steps:u64)->Stop{
        self.last_stop=Stop::Budget;
        for _ in 0..additional_steps{
            if self.bounds().is_exact(){self.last_stop=Stop::Exact;return self.last_stop;}
            self.meter.steps+=1;
            if self.ledger.begin_scratch(self.scratch_per_step).is_err(){
                self.meter.scratch_refusals+=1;self.meter.refusals+=1;self.last_stop=Stop::Payload;return self.last_stop;
            }
            let d=self.select().expect("unresolved root demand");
            let ok=match d{Demand::Expand(id)=>self.expand(id),Demand::Attach(id,i)=>self.attach(id,i)};
            self.ledger.end_scratch();
            if !ok{self.meter.refusals+=1;return self.last_stop;}
        }
        if self.bounds().is_exact(){self.last_stop=Stop::Exact;}self.last_stop
    }
}
/// Quantified binary-game witness. Every leaf must be an actual terminal
/// or horizon evaluation. A universal node must cover every legal action.
#[derive(Clone,Debug)]
pub enum BinaryProof<M>{Leaf,Exists(M,Box<BinaryProof<M>>),All(Vec<(M,BinaryProof<M>)>)}
impl<G:DagGame> Dag<G>{
    /// Export only acquired exact witnesses; detached exact receipts cannot
    /// stand in for a missing proof. The caller must use a binary 0/1 game.
    pub fn binary_proof(&self,budget:usize)->Option<(i32,BinaryProof<G::Move>)>{
        let b=self.bounds();let v=b.lower();
        if self.root_state().score_range()!=Interval::BINARY{return None;}
        if !b.is_exact()||!(0..=1).contains(&v){return None;}
        let mut left=budget;
        Some((v,self.binary_at(self.root,v,&mut left)?))
    }
    fn binary_at(&self,id:Id,v:i32,left:&mut usize)->Option<BinaryProof<G::Move>>{
        *left=left.checked_sub(1)?;
        let n=self.n(id);
        if n.bounds!=Interval::exact(v){return None;}
        if let Some(x)=n.state.terminal().or_else(||(n.depth==0).then(||n.state.evaluate())){
            return (x==v).then_some(BinaryProof::Leaf);
        }
        let es=n.children.as_ref()?;
        let existential=n.state.maximizing()==(v==1);
        if existential{
            for e in es{
                if self.edge_bounds(e)!=Interval::exact(v){continue;}
                if let Some(c)=e.child{
                    if let Some(proof)=self.binary_at(c,v,left){
                        return Some(BinaryProof::Exists(e.action.clone(),Box::new(proof)));
                    }
                }
            }
            None
        }else{
            if es.len()>*left{return None;}
            let mut out=Vec::with_capacity(es.len());
            for e in es{let c=e.child?;out.push((e.action.clone(),self.binary_at(c,v,left)?));}
            Some(BinaryProof::All(out))
        }
    }
}
/// Independent semantic replay. Never trusts DAG values, IDs or action
/// inventory. Budget meters proof nodes, not whole-board generation work.
pub fn verify_binary<G:Game>(s:&G,depth:u16,v:i32,proof:&BinaryProof<G::Move>,budget:usize)->bool
where G::Move:Eq{
    fn walk<G:Game>(s:&G,d:u16,v:i32,p:&BinaryProof<G::Move>,left:&mut usize)->bool
    where G::Move:Eq{
        let Some(next)=left.checked_sub(1)else{return false;};*left=next;
        if let Some(x)=s.terminal().or_else(||(d==0).then(||s.evaluate())){
            return x==v&&matches!(p,BinaryProof::Leaf);
        }
        let moves=s.moves();if moves.is_empty(){return false;}
        match p{
            BinaryProof::Exists(m,q) if s.maximizing()==(v==1)=>
                moves.contains(m)&&walk(&s.successor(m),d-1,v,q,left),
            BinaryProof::All(es) if s.maximizing()!=(v==1)=>
                es.len()==moves.len()&&moves.iter().all(|m|{
                    let mut same=es.iter().filter(|(a,_)|a==m);
                    let Some((_,q))=same.next()else{return false;};
                    same.next().is_none()&&walk(&s.successor(m),d-1,v,q,left)
                }),
            _=>false
        }
    }
    let mut left=budget;s.score_range()==Interval::BINARY&&(0..=1).contains(&v)&&walk(s,depth,v,proof,&mut left)
}
/// Signed threshold certificate uses the existing quantified tree shape.
/// A Leaf may also be discharged by the declared uniform score range.
/// True proves V >= threshold, false proves V < threshold.
pub struct ValueProof<M>{pub value:i32,pub lower:BinaryProof<M>,pub upper:BinaryProof<M>}
fn threshold_known(b:Interval,t:i32,truth:bool)->bool{
    if truth{b.lower()>=t}else{b.upper()<t}
}
impl<G:DagGame> Dag<G>{
    pub fn threshold_proof(&self,t:i32,truth:bool,budget:usize)->Option<BinaryProof<G::Move>>{
        let mut left=budget;self.threshold_at(self.root,t,truth,&mut left,0)
    }
    pub fn value_proof(&self,budget:usize)->Option<ValueProof<G::Move>>{
        let b=self.bounds();if !b.is_exact(){return None;}
        let v=b.lower();let mut left=budget;
        let lower=self.threshold_at(self.root,v,true,&mut left,0)?;
        let upper=self.threshold_at(self.root,v.checked_add(1)?,false,&mut left,0)?;
        Some(ValueProof{value:v,lower,upper})
    }
    fn threshold_at(&self,id:Id,t:i32,truth:bool,left:&mut usize,level:usize)->Option<BinaryProof<G::Move>>{
        if level>256{return None;}
        *left=left.checked_sub(1)?;
        let n=self.n(id);
        if !threshold_known(n.bounds,t,truth){return None;}
        if let Some(v)=n.state.terminal().or_else(||(n.depth==0).then(||n.state.evaluate())){
            return ((v>=t)==truth).then_some(BinaryProof::Leaf);
        }
        if threshold_known(n.state.score_range(),t,truth){return Some(BinaryProof::Leaf);}
        let es=n.children.as_ref()?;
        if n.state.maximizing()==truth{
            for e in es{
                if !threshold_known(self.edge_bounds(e),t,truth){continue;}
                if let Some(c)=e.child{
                    if let Some(p)=self.threshold_at(c,t,truth,left,level+1){
                        return Some(BinaryProof::Exists(e.action.clone(),Box::new(p)));
                    }
                }
            }
            None
        }else{
            if es.len()>*left{return None;}
            let mut all=Vec::with_capacity(es.len());
            for e in es{all.push((e.action.clone(),self.threshold_at(e.child?,t,truth,left,level+1)?));}
            Some(BinaryProof::All(all))
        }
    }
}
fn verify_threshold_at<G:Game>(s:&G,d:u16,t:i32,truth:bool,p:&BinaryProof<G::Move>,left:&mut usize,level:usize)->bool
where G::Move:Eq{
    if level>256{return false;}
    let Some(n)=left.checked_sub(1)else{return false;};*left=n;
    if let Some(v)=s.terminal().or_else(||(d==0).then(||s.evaluate())){
        return (v>=t)==truth&&matches!(p,BinaryProof::Leaf);
    }
    if matches!(p,BinaryProof::Leaf){return threshold_known(s.score_range(),t,truth);}
    let moves=s.moves();if moves.is_empty(){return false;}
    match p{
        BinaryProof::Exists(m,q) if s.maximizing()==truth=>
            moves.contains(m)&&verify_threshold_at(&s.successor(m),d-1,t,truth,q,left,level+1),
        BinaryProof::All(es) if s.maximizing()!=truth=>
            es.len()==moves.len()&&moves.iter().all(|m|{
                let mut found=es.iter().filter(|(a,_)|a==m);
                let Some((_,q))=found.next()else{return false;};
                found.next().is_none()&&verify_threshold_at(&s.successor(m),d-1,t,truth,q,left,level+1)
            }),
        _=>false
    }
}
pub fn verify_threshold<G:Game>(s:&G,d:u16,t:i32,truth:bool,p:&BinaryProof<G::Move>,budget:usize)->bool
where G::Move:Eq{
    let mut left=budget;verify_threshold_at(s,d,t,truth,p,&mut left,0)
}
pub fn verify_value<G:Game>(s:&G,d:u16,p:&ValueProof<G::Move>,budget:usize)->bool
where G::Move:Eq{
    let Some(t)=p.value.checked_add(1)else{return false;};
    let mut left=budget;
    verify_threshold_at(s,d,p.value,true,&p.lower,&mut left,0)&&
        verify_threshold_at(s,d,t,false,&p.upper,&mut left,0)
}
/// Diagnostic, not a certificate: detached exact values are counted but
/// cannot be semantically replayed from the resident graph alone.
#[derive(Debug,Default,PartialEq,Eq)]
pub struct GraphAudit{pub nodes:usize,pub edges:usize,pub attached:usize,pub detached_exact:usize,pub transition_checks:usize}
impl<G:DagGame> Dag<G> where G::Move:Eq{
    pub fn audit_graph(&self,max_checks:usize)->Result<GraphAudit,&'static str>{
        let mut a=GraphAudit::default();
        let mut incoming:Vec<Vec<Id>>=vec![vec![];self.nodes.len()];
        let mut free=vec![false;self.nodes.len()];
        for &id in &self.free{
            if id>=free.len()||free[id]||self.nodes[id].is_some(){return Err("invalid free slot");}
            free[id]=true;
        }
        if self.nodes.get(self.root).and_then(Option::as_ref).is_none(){return Err("missing root");}
        for (id,slot) in self.nodes.iter().enumerate(){
            let Some(n)=slot else{if !free[id]{return Err("unregistered hole");}continue;};
            a.nodes+=1;
            if self.index.get(&(n.state.action_key(),n.depth))!=Some(&id){return Err("index mismatch");}
            let range=n.state.score_range();
            if n.bounds.lower()<range.lower()||n.bounds.upper()>range.upper(){return Err("range mismatch");}
            if n.state.query_horizon().is_some_and(|h|h!=n.depth){return Err("horizon mismatch");}
            let terminal=n.state.terminal().or_else(||(n.depth==0).then(||n.state.evaluate()));
            if let Some(es)=&n.children{
                if terminal.is_some()||es.is_empty(){return Err("invalid expansion");}
                let moves=n.state.moves();
                if moves.len()!=es.len()||moves.iter().any(|m|es.iter().filter(|e|&e.action==m).count()!=1){
                    return Err("action coverage mismatch");
                }
                a.edges+=es.len();
                let mut aggregate:Option<Interval>=None;
                for e in es{
                    if let Some(c)=e.child{
                        let child=self.nodes.get(c).and_then(Option::as_ref).ok_or("dangling child")?;
                        if child.depth.checked_add(1)!=Some(n.depth){return Err("child horizon mismatch");}
                        if child.state.score_range()!=range{return Err("child score range mismatch");}
                        if a.transition_checks>=max_checks{return Err("audit transition budget");}
                        a.transition_checks+=1;
                        if n.state.successor(&e.action).action_key()!=child.state.action_key(){
                            return Err("interned successor mismatch");
                        }
                        if !incoming[c].contains(&id){incoming[c].push(id);}
                        a.attached+=1;
                    }else if e.retained.is_exact(){
                        if e.retained.lower()<range.lower()||e.retained.upper()>range.upper(){return Err("retained value outside range");}
                        a.detached_exact+=1;
                    }
                    else if e.retained!=range{return Err("detached partial interval");}
                    let b=self.edge_bounds(e);
                    aggregate=Some(match aggregate{None=>b,Some(old)=>old.join(b,n.state.maximizing())});
                }
                if aggregate!=Some(n.bounds){return Err("aggregate mismatch");}
            }else if n.bounds!=range&&terminal.map(Interval::exact)!=Some(n.bounds){
                return Err("unexpanded value mismatch");
            }
        }
        if a.nodes!=self.index.len()||a.edges!=self.edges{return Err("graph count mismatch");}
        for (id,slot) in self.nodes.iter().enumerate(){if let Some(n)=slot{
            let mut p=n.parents.clone();p.sort_unstable();incoming[id].sort_unstable();
            if p!=incoming[id]{return Err("reverse incidence mismatch");}
        }}
        Ok(a)
    }
}
/// Accounted resident allocation payload; not allocator overhead, RSS,
/// temporary acquisition storage, or a byte admission bound.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct GoPayload {pub arena:usize,pub index_estimate:usize,pub shared_go:usize}
impl Dag<Go>{
    pub fn accounted_payload(&self)->GoPayload{
        use std::{mem::size_of,collections::HashSet};
        let mut seen=HashSet::new();
        let mut arena=self.nodes.capacity()*size_of::<Option<Node<Go>>>()+
            self.free.capacity()*size_of::<Id>();
        let mut shared_go=0;
        for n in self.nodes.iter().flatten(){
            arena+=n.parents.capacity()*size_of::<Id>()+n.roots.capacity()*size_of::<usize>();
            if let Some(es)=&n.children{arena+=es.capacity()*size_of::<Edge<crate::go::Move>>();}
            shared_go+=n.state.shared_payload(&mut seen);
        }
        GoPayload{arena,index_estimate:self.index.capacity()*size_of::<((GoKey,u16),Id)>(),shared_go}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[derive(Clone,Copy)] struct Diamond(u8,i32,i32);
    impl Game for Diamond{
        type Move=u8;
        fn score_limit(&self)->i32{3}
        fn maximizing(&self)->bool{self.0!=1&&self.0!=2}
        fn terminal(&self)->Option<i32>{match self.0{3=>Some(self.1),4=>Some(self.2),_=>None}}
        fn evaluate(&self)->i32{0}
        fn moves(&self)->Vec<u8>{match self.0{0=>vec![1,2],1|2=>vec![3,4],_=>vec![]}}
        fn successor(&self,m:&u8)->Self{Self(*m,self.1,self.2)}
    }
    impl DagGame for Diamond{
        type Key=(u8,i32,i32);
        fn action_key(&self)->Self::Key{(self.0,self.1,self.2)}
        fn allocations(&self)->Vec<Allocation>{vec![]}
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{vec![]}
    }
    #[test]fn graph_audit_rejects_missing_reverse_incidence(){
        let mut d=Dag::new(Diamond(0,1,2),2);d.refine(2);
        let id=d.n(d.root).children.as_ref().unwrap().iter().find_map(|e|e.child).unwrap();
        d.audit_graph(10).unwrap();d.nmut(id).parents.clear();
        assert_eq!(d.audit_graph(10),Err("reverse incidence mismatch"));
    }
    #[test]fn signed_value_replay_and_graph_audit(){
        for a in -3..=3{for b in -3..=3{
            let s=Diamond(0,a,b);let mut d=Dag::new(s,2);
            for _ in 0..24{d.refine(1);d.audit_graph(100).unwrap();}
            let p=d.value_proof(100).unwrap();
            assert_eq!(p.value,a.min(b));assert!(verify_value(&s,2,&p,100));
            assert!(!verify_value(&s,2,&p,0));
            let forged=ValueProof{value:p.value+1,lower:p.lower,upper:p.upper};
            assert!(!verify_value(&s,2,&forged,100));
            assert!(d.binary_proof(100).is_none());
        }}
    }
    #[test]fn shared_diamond_propagates_and_reuses(){
        for a in -3..=3{for b in -3..=3{
            let root=Diamond(0,a,b);let mut d=Dag::new(root,2);
            for _ in 0..24{
                let old=d.bounds();d.refine(1);let v=d.bounds();
                assert!(v.lower()>=old.lower()&&v.upper()<=old.upper());
                assert!(v.lower()<=a.min(b)&&a.min(b)<=v.upper());
            }
            assert_eq!(d.bounds(),Interval::exact(a.min(b)));
            assert!(d.certified().is_some());assert!(d.resident_nodes()<=5);
            d.reroot(root,2).unwrap();let before=d.meter().expansions;d.refine(100);
            assert_eq!(d.meter().expansions,before);
        }}
    }
    #[test]fn bounded_lazy_and_exact_eviction(){
        let root=Diamond(0,1,2);
        let mut d=Dag::with_limits(root,2,Limits{nodes:4,edges:8}).unwrap();
        assert_eq!(d.refine(1),Stop::Budget);
        assert_eq!(d.resident_nodes(),1);assert_eq!(d.meter().materialized,0);
        assert_eq!(d.resident_edges(),2);
        assert_eq!(d.refine(100),Stop::Exact);
        assert_eq!(d.bounds(),Interval::exact(1));assert!(d.meter().evicted>0);
        assert!(d.resident_nodes()<=4&&d.resident_edges()<=8);d.audit_graph(100).unwrap();
        assert!(d.certified().is_some());
        // A new external root must never inherit the old query's value.
        d.reroot(Diamond(0,-2,-1),2).unwrap();
        assert_eq!(d.bounds(),Interval::unknown(3));
        assert_eq!(d.refine(100),Stop::Exact);
        assert_eq!(d.bounds(),Interval::exact(-2));
        d.reroot(root,2).unwrap();d.refine(100);assert_eq!(d.bounds(),Interval::exact(1));
    }
    #[test]fn retired_exact_leaf_requires_actual_reopening(){
        let mut d=Dag::with_limits(Diamond(0,1,2),2,Limits{nodes:4,edges:8}).unwrap();
        assert_eq!(d.refine(100),Stop::Exact);
        let expected=d.bounds().lower();
        // Follow value-preserving actions even if the exact leaf was evicted.
        for _ in 0..2{
            if d.certified_leaf().is_some(){break;}
            assert_eq!(d.reopen_exact_successor(),Some(expected));
            assert_eq!(d.refine(100),Stop::Exact);
            assert_eq!(d.bounds(),Interval::exact(expected));
        }
        assert!(d.certified_leaf().is_some());
    }
    #[test]fn payload_cap_refusal_and_release(){
        let root=Diamond(0,1,2);
        let initial=Dag::new(root,2).payload().total();
        let limits=Limits{nodes:4,edges:8};
        let mut d=Dag::with_resources(root,2,limits,ResourceConfig{payload_cap:initial,external_reserved:0}).unwrap();
        assert_eq!(d.refine(1),Stop::Payload);assert_eq!(d.resident_edges(),0);d.audit_payload().unwrap();
        assert_eq!(d.payload().total(),initial);assert_eq!(d.bounds(),Interval::unknown(3));
        let mut d=Dag::with_resources(root,2,limits,ResourceConfig{payload_cap:initial*8,external_reserved:11}).unwrap();
        assert_eq!(d.refine(100),Stop::Exact);assert!(d.payload().peak<=d.payload_cap());
        assert!(d.meter().evicted>0);d.audit_payload().unwrap();
        let before=d.payload();
        assert!(d.reserve_external(d.payload_cap()).is_err());assert_eq!(d.payload(),before);
        d.reroot(Diamond(0,-2,-1),2).unwrap();d.refine(100);
        assert!(d.payload().total()<=d.payload_cap());
        assert_eq!(d.bounds(),Interval::exact(-2));d.audit_payload().unwrap();
    }
    #[test]fn scratch_refuses_before_expansion_and_releases_after_step(){
        let root=Diamond(0,1,2);
        let mut d=Dag::new(root,2);
        d.configure_scratch(d.payload_cap());
        assert_eq!(d.refine(1),Stop::Payload);
        assert_eq!(d.meter().generated,0);assert_eq!(d.meter().materialized,0);
        assert_eq!(d.scratch_reserved(),0);assert_eq!(d.meter().scratch_refusals,1);
        d.configure_scratch(1024);
        assert_eq!(d.refine(100),Stop::Exact);assert_eq!(d.scratch_reserved(),0);
        assert_eq!(d.bounds(),Interval::exact(1));d.audit_payload().unwrap();
    }
    #[test]fn shared_chess_history_and_go_inventory(){
        let chess=HistoryChess::start();
        let mut d=Dag::new(chess,1);let initial=d.payload();
        d.refine(1);assert_eq!(d.payload().shared,initial.shared);
        d.refine(1);assert!(d.payload().shared>initial.shared);d.audit_payload().unwrap();
        let go=Go::new(3,0).unwrap();
        let mut d=Dag::new(go,1);let initial=d.payload();
        d.refine(1);assert_eq!(d.payload().shared,initial.shared);
        d.refine(1);assert_eq!(d.payload().shared,d.accounted_payload().shared_go);d.audit_payload().unwrap();
    }
    #[test]fn capacity_refusal_is_not_a_certificate(){
        let mut d=Dag::with_limits(Diamond(0,1,2),2,Limits{nodes:1,edges:2}).unwrap();
        assert_eq!(d.refine(100),Stop::Residency);
        assert_eq!(d.bounds(),Interval::unknown(3));assert!(d.certified().is_none());
        assert_eq!(d.resident_nodes(),1);assert_eq!(d.meter().refusals,1);
        let mut d=Dag::with_limits(Diamond(0,1,2),2,Limits{nodes:10,edges:1}).unwrap();
        assert_eq!(d.refine(100),Stop::Residency);assert_eq!(d.resident_edges(),0);
    }
    #[test]fn extreme_pruning_does_not_materialize_all_actions(){
        let mut d=Dag::new(Diamond(1,-3,2),1);
        assert_eq!(d.refine(100),Stop::Exact);assert_eq!(d.bounds(),Interval::exact(-3));
        assert_eq!(d.meter().generated,2);assert_eq!(d.meter().materialized,1);
    }
    #[test]fn threshold_reopens_ancestor_relevant_child(){
        // Root MAX has value 1. MIN branch can be refuted at threshold 2
        // without paying to identify its precise (lower) value.
        #[derive(Clone,Copy)]struct T(u8);
        impl Game for T{
            type Move=u8;
            fn score_limit(&self)->i32{4}
            fn maximizing(&self)->bool{self.0==0}
            fn terminal(&self)->Option<i32>{match self.0{1=>Some(1),3=>Some(0),4=>Some(-2),_=>None}}
            fn evaluate(&self)->i32{0}
            fn moves(&self)->Vec<u8>{match self.0{0=>vec![1,2],2=>vec![3,4],_=>vec![]}}
            fn successor(&self,m:&u8)->Self{Self(*m)}
        }
        impl DagGame for T{
            type Key=u8;
            fn action_key(&self)->u8{self.0}
            fn allocations(&self)->Vec<Allocation>{vec![]}
            fn resource_roots(&self)->Vec<&dyn ResourceNode>{vec![]}
        }
        let mut d=Dag::new(T(0),2);assert_eq!(d.refine(100),Stop::Exact);
        assert_eq!(d.bounds(),Interval::exact(1));assert!(d.certified().is_some());
        assert_eq!(d.meter().materialized,3); // leaf 4 never acquired
    }
    #[test]fn proof_cost_order_is_only_scheduling(){
        for a in -3..=3{for b in -3..=3{
            let mut d=Dag::new(Diamond(0,a,b),2);d.configure_proof_order(128);
            for _ in 0..30{
                d.refine(1);let v=d.bounds();assert!(v.lower()<=a.min(b)&&a.min(b)<=v.upper());
                d.audit_graph(100,100).unwrap();
                assert!(d.meter().proof_cost_edges<=128*d.meter().steps);
            }
            assert_eq!(d.bounds(),Interval::exact(a.min(b)));
        }}
    }
    #[test]fn chess_matches_baseline(){
        let s=HistoryChess::start();let baseline=crate::analyze(&s,2,10000);
        let mut d=Dag::new(s,2);d.refine(10000);
        assert!(baseline.bounds.is_exact());assert_eq!(d.bounds(),baseline.bounds);
    }
    #[test]fn go_payload_and_lazy_action_counts(){
        let mut d=Dag::with_limits(Go::new(19,15).unwrap(),1,Limits{nodes:3,edges:362}).unwrap();
        let before=d.accounted_payload();
        assert_eq!(d.refine(1),Stop::Budget);assert_eq!(d.resident_nodes(),1);
        assert_eq!(d.resident_edges(),362);assert_eq!(d.meter().materialized,0);
        let after=d.accounted_payload();assert!(after.arena>before.arena);
        assert_eq!(after.shared_go,before.shared_go);
        d.refine(10000);assert!(d.resident_nodes()<=3);
        assert!(d.accounted_payload().shared_go>0);
    }
    #[test]fn go_geometry_order_preserves_horizon_value(){
        let s=Go::new(2,1).unwrap();let want=crate::analyze(&s,3,10000).bounds;
        let mut d=Dag::new(s,3);assert!(d.enable_geometry_order());
        for _ in 0..10000{
            let stop=d.refine(1);let b=d.bounds();
            d.audit_graph(10000,10000).unwrap();
            assert!(b.lower()<=want.lower()&&want.upper()<=b.upper());
            if stop==Stop::Exact{break;}
        }
        assert_eq!(d.bounds(),want);assert!(d.meter().priority_actions>0);
        assert!(!d.enable_geometry_order());
    }
    #[test]fn go_action_keys_do_not_merge_rotations(){
        use crate::go::Move;
        let mut a=Go::new(2,0).unwrap();let mut b=a.clone();
        a.play(Move::Place(0)).unwrap();b.play(Move::Place(3)).unwrap();
        assert_eq!(a.canonical_key(),b.canonical_key());
        assert_ne!(a.action_key(),b.action_key());
        let expected=crate::analyze(&a,2,10000).bounds;
        let mut d=Dag::new(a,2);d.refine(10000);assert_eq!(d.bounds(),expected);
    }
}
