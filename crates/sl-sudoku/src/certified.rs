//! Whole-terminal exact cover: disjoint geometry, exact residual memo,
//! capped counting, and replayable proof DAG. No heuristic may assert UNSAT.
use super::{Topology, InputError, Status, validate, side_for, verify};
use std::collections::BTreeMap;

#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Node {
    Dead(usize),
    Done,
    Branch { fibre:usize, edges:Vec<(usize,usize)> },
    Split { parts:Vec<(Vec<usize>,usize)> },
    Contract { certificate:super::conditional::LiteralCertificate, child:usize },
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Proof { pub nodes:Vec<Node>, pub root:usize }
#[derive(Debug,Default,Clone,PartialEq,Eq)]
pub struct Work {
    pub visits:u64,pub mask_slots:u64,pub fibre_slots:u64,pub incidence_slots:u64,
    pub component_slots:u64,pub memo_hits:u64,pub proof_nodes:u64,
    pub conditional:super::conditional::ConditionalWork,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct CertifiedReport {
    pub status:Status,pub witnesses:Vec<Vec<usize>>,pub proof:Option<Proof>,pub work:Work,
}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
struct Residual { live:Vec<bool>, uncovered:Vec<bool> }
impl Residual {
    fn root(t:&Topology)->Self{
        Self{live:vec![true;t.cols.len()],uncovered:vec![true;t.rows.len()]}
    }
    fn choose(&self,t:&Topology,i:usize,w:&mut Work)->Option<Self>{
        if !self.live.get(i).copied().unwrap_or(false){return None;}
        let mut s=self.clone();w.mask_slots+=(s.live.len()+s.uncovered.len()) as u64;
        for q in t.cols[i]{
            if !s.uncovered[q]{return None;}
            s.uncovered[q]=false;
            for &j in &t.rows[q]{s.live[j]=false;w.incidence_slots+=1;}
        }
        Some(s)
    }
    fn remove(&self,i:usize,w:&mut Work)->Option<Self>{
        if !self.live.get(i).copied().unwrap_or(false){return None;}
        let mut s=self.clone();w.mask_slots+=(s.live.len()+s.uncovered.len()) as u64;
        s.live[i]=false;Some(s)
    }
    fn alternatives(&self,t:&Topology,q:usize,w:&mut Work)->Vec<usize>{
        t.rows[q].iter().copied().filter(|&i|{w.fibre_slots+=1;self.live[i]}).collect()
    }
    fn best(&self,t:&Topology,w:&mut Work)->Option<(usize,Vec<usize>)>{
        let mut best:Option<(usize,Vec<usize>)>=None;
        for (q,&u) in self.uncovered.iter().enumerate(){
            w.fibre_slots+=1;if !u{continue;}
            let a=self.alternatives(t,q,w);
            if a.is_empty(){return Some((q,a));}
            if best.as_ref().map_or(true,|(_,b)|a.len()<b.len()){best=Some((q,a));}
        }
        best
    }
    // Exact geometric split on live incidence. Covered rows are not vertices.
    fn components(&self,t:&Topology,w:&mut Work)->Vec<Vec<usize>>{
        let mut seen=vec![false;t.rows.len()];let mut parts=Vec::new();
        for q in 0..t.rows.len(){
            w.component_slots+=1;
            if !self.uncovered[q]||seen[q]{continue;}
            seen[q]=true;let mut todo=vec![q];let mut part=Vec::new();
            while let Some(k)=todo.pop(){
                part.push(k);
                for &i in &t.rows[k]{
                    w.component_slots+=1;if !self.live[i]{continue;}
                    for j in t.cols[i]{
                        w.component_slots+=1;
                        if !seen[j]{seen[j]=true;todo.push(j);}
                    }
                }
            }
            part.sort_unstable();parts.push(part);
        }
        parts
    }
    fn sub(&self,t:&Topology,part:&[usize],w:&mut Work)->Self{
        let mut u=vec![false;t.rows.len()];
        for &q in part{u[q]=true;}
        let live=self.live.iter().enumerate().map(|(i,&v)|{
            w.mask_slots+=1;v&&t.cols[i].iter().all(|&q|u[q])
        }).collect();
        Self{live,uncovered:u}
    }
}
// Capped list of distinct residual completions. It is the actual 0/1/2
// semiring: addition is disjoint branch union; multiplication glues
// independent components. Two witnesses suffice for the Multiple consumer.
type Witnesses=Vec<Vec<usize>>;
fn prepend(mut a:Witnesses,i:usize)->Witnesses{
    for v in &mut a{v.push(i);v.sort_unstable();}a
}
fn plus(a:&mut Witnesses,b:Witnesses){
    for v in b{if a.len()==2{break;}a.push(v);}
}
fn times(a:&Witnesses,b:&Witnesses)->Witnesses{
    let mut out=Vec::new();
    for x in a{for y in b{
        let mut v=x.clone();v.extend_from_slice(y);v.sort_unstable();out.push(v);
        if out.len()==2{return out;}
    }}
    out
}
struct Producer<'a>{
    t:&'a Topology,order:usize,left:u64,conditional_left:u64,
    work:Work,nodes:Vec<Node>,memo:BTreeMap<Residual,(usize,Witnesses)>,
}
impl<'a> Producer<'a>{
    fn emit(&mut self,s:Residual,node:Node,ws:Witnesses)->(usize,Witnesses){
        let i=self.nodes.len();self.nodes.push(node);self.work.proof_nodes+=1;
        self.memo.insert(s,(i,ws.clone()));(i,ws)
    }
    fn visit(&mut self,s:Residual)->Option<(usize,Witnesses)>{
        if self.left==0{return None;}self.left-=1;self.work.visits+=1;
        if let Some(v)=self.memo.get(&s){self.work.memo_hits+=1;return Some(v.clone());}
        let Some((q,choices))=s.best(self.t,&mut self.work)else{
            return Some(self.emit(s,Node::Done,vec![vec![]]));
        };
        if choices.is_empty(){return Some(self.emit(s,Node::Dead(q),vec![]));}
        // A singleton is cheaper than compiling the component partition.
        if choices.len()>1{
            let parts=s.components(self.t,&mut self.work);
            if parts.len()>1{
                let mut ws=vec![vec![]];let mut edges=Vec::new();
                for part in parts{
                    let sub=s.sub(self.t,&part,&mut self.work);
                    let (child,got)=self.visit(sub)?;
                    ws=times(&ws,&got);edges.push((part,child));
                    // A zero factor determines the whole product. The
                    // receiver permits a partial partition only for zero.
                    if ws.is_empty(){break;}
                }
                return Some(self.emit(s,Node::Split{parts:edges},ws));
            }
            // Retain an actual conditional certificate, not a claim that
            // the hypothesis failed to find a witness. Budget is global.
            if self.order<=4&&self.conditional_left>0{
                for &i in &choices{
                    if self.conditional_left==0{break;}
                    self.conditional_left-=1;
                    let (cert,w)=super::conditional::acquire(self.t,&s.live,&s.uncovered,i,true,self.conditional_left.min(1024));
                    self.conditional_left=self.conditional_left.saturating_sub(w.dual_rounds);
                    self.work.conditional.add(&w);
                    if let Some(certificate)=cert{
                        let next=s.remove(i,&mut self.work)?;
                        let (child,ws)=self.visit(next)?;
                        return Some(self.emit(s,Node::Contract{certificate,child},ws));
                    }
                }
            }
        }
        let mut ws=Vec::new();let mut edges=Vec::new();
        for i in choices{
            let next=s.choose(self.t,i,&mut self.work)?;
            let (child,got)=self.visit(next)?;
            plus(&mut ws,prepend(got,i));edges.push((i,child));
            if ws.len()==2{break;}
        }
        Some(self.emit(s,Node::Branch{fibre:q,edges},ws))
    }
}
fn clues_root(t:&Topology,clues:&[usize],w:&mut Work)->Option<(Residual,Vec<usize>)>{
    let mut s=Residual::root(t);let mut fixed=Vec::new();
    for (cell,&d) in clues.iter().enumerate(){
        if d!=0{let i=cell*t.side+d-1;s=s.choose(t,i,w)?;fixed.push(i);}
    }
    Some((s,fixed))
}
fn boards(order:usize,clues:&[usize],fixed:&[usize],ws:Witnesses)->Option<Vec<Vec<usize>>>{
    let m=side_for(order).ok()?;let mut out=Vec::new();
    for v in ws{
        let mut board=vec![0;m*m];
        for &i in fixed.iter().chain(&v){
            if i>=m*m*m||board[i/m]!=0{return None;}board[i/m]=i%m+1;
        }
        if !verify(order,clues,&board)||out.contains(&board){return None;}
        out.push(board);
    }
    Some(out)
}
fn status(ws:&[Vec<usize>])->Status{
    match ws.len(){0=>Status::Unsatisfiable,1=>Status::Unique,_=>Status::Multiple}
}

/// Exact 0/1/2 completion consumer with proof DAG and bounded expansion.
/// Engineering cap 4; recursion bounded by decreasing residual size.
/// Visit/conditional budgets are not a full machine clock.
pub fn solve_certified(order:usize,clues:&[usize],visits:u64,conditional_budget:u64)
    ->Result<CertifiedReport,InputError>{
    let m=side_for(order)?;validate(m,clues)?;
    if order>4{return Err(InputError::UnsupportedOrder);}
    let t=Topology::new(order)?;let mut w=Work::default();
    let Some((s,fixed))=clues_root(&t,clues,&mut w)else{
        // Empty DAG is reserved for direct incompatible clue input.
        return Ok(CertifiedReport{status:Status::Unsatisfiable,witnesses:vec![],
            proof:Some(Proof{nodes:vec![],root:0}),work:w});
    };
    let mut p=Producer{t:&t,order,left:visits,conditional_left:conditional_budget,work:w,nodes:vec![],memo:BTreeMap::new()};
    let Some((root,ws))=p.visit(s)else{
        return Ok(CertifiedReport{status:Status::BudgetExhausted,witnesses:vec![],proof:None,work:p.work});
    };
    let witnesses=boards(order,clues,&fixed,ws).expect("producer witness");
    let proof=Proof{nodes:p.nodes,root};
    Ok(CertifiedReport{status:status(&witnesses),witnesses,proof:Some(proof),work:p.work})
}

// The checker does not call the producer, its component finder, its branch
// chooser, its memo, or its heuristic acquisition. It checks local rules
// with the authoritative incidence. DAG sharing is admitted only at the
// exact same residual mask, and every child ID is strictly earlier.
struct Receiver<'a>{
    t:&'a Topology,p:&'a Proof,left:u64,work:Work,
    cache:BTreeMap<usize,(Residual,Witnesses)>,
}
impl Receiver<'_>{
    fn visit(&mut self,id:usize,s:Residual)->Option<Witnesses>{
        if self.left==0{return None;}self.left-=1;
        if let Some((old,ws))=self.cache.get(&id){return (old==&s).then(||ws.clone());}
        let node=self.p.nodes.get(id)?.clone();
        let ws=match node{
            Node::Done=>{
                if s.uncovered.iter().any(|&v|v)||s.live.iter().any(|&v|v){return None;}
                vec![vec![]]
            },
            Node::Dead(q)=>{
                if !s.uncovered.get(q).copied().unwrap_or(false)||!s.alternatives(self.t,q,&mut self.work).is_empty(){return None;}
                vec![]
            },
            Node::Branch{fibre,edges}=>{
                if !s.uncovered.get(fibre).copied().unwrap_or(false)||edges.is_empty(){return None;}
                let all=s.alternatives(self.t,fibre,&mut self.work);
                let mut seen=Vec::new();let mut out=Vec::new();
                for (i,child) in edges{
                    if child>=id||!all.contains(&i)||seen.contains(&i)||out.len()==2{return None;}
                    seen.push(i);
                    let next=s.choose(self.t,i,&mut self.work)?;
                    plus(&mut out,prepend(self.visit(child,next)?,i));
                }
                if out.len()<2&&seen.len()!=all.len(){return None;}
                out
            },
            Node::Split{parts}=>{
                if parts.is_empty(){return None;}
                let mut used=vec![false;s.uncovered.len()];let mut out=vec![vec![]];
                for (part,child) in parts{
                    if child>=id||part.is_empty()||out.is_empty(){return None;}
                    let mut inside=vec![false;used.len()];
                    for q in part.iter().copied(){
                        if !s.uncovered.get(q).copied().unwrap_or(false)||used[q]{return None;}
                        inside[q]=true;used[q]=true;
                    }
                    // No edge crosses the proposed cut, independent of BFS.
                    for (i,&v) in s.live.iter().enumerate(){
                        if !v{continue;}
                        let hits=self.t.cols[i].iter().filter(|&&q|inside[q]).count();
                        if hits!=0&&hits!=4{return None;}
                    }
                    let sub=s.sub(self.t,&part,&mut self.work);
                    out=times(&out,&self.visit(child,sub)?);
                }
                if !out.is_empty()&&used!=s.uncovered{return None;}
                out
            },
            Node::Contract{certificate,child}=>{
                if child>=id||!super::conditional::replay(self.t,&s.live,&s.uncovered,&certificate,&mut self.work.conditional){return None;}
                if certificate.assumed{
                    self.visit(child,s.remove(certificate.candidate,&mut self.work)?)?
                }else{
                    let next=s.choose(self.t,certificate.candidate,&mut self.work)?;
                    prepend(self.visit(child,next)?,certificate.candidate)
                }
            }
        };
        self.cache.insert(id,(s,ws.clone()));Some(ws)
    }
}
/// Independent root-to-terminal replay. A rejected or budget-exhausted
/// proof is None, never a negative Sudoku conclusion.
pub fn verify_proof(order:usize,clues:&[usize],p:&Proof,visits:u64)
    ->Option<(Status,Vec<Vec<usize>>)>{
    let m=side_for(order).ok()?;validate(m,clues).ok()?;if order>4{return None;}
    let t=Topology::new(order).ok()?;let mut w=Work::default();
    let Some((s,fixed))=clues_root(&t,clues,&mut w)else{
        return (p.nodes.is_empty()&&p.root==0).then_some((Status::Unsatisfiable,vec![]));
    };
    if p.nodes.is_empty()||p.root!=p.nodes.len()-1{return None;}
    let mut r=Receiver{t:&t,p,left:visits,work:w,cache:BTreeMap::new()};
    let ws=r.visit(p.root,s)?;
    if r.cache.len()!=p.nodes.len(){return None;}
    let b=boards(order,clues,&fixed,ws)?;Some((status(&b),b))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn terminal_replay_and_tampering(){
        for clues in [vec![0;16],vec![1;16],vec![1,2,3,4,3,4,1,2,2,1,4,3,4,3,2,0]]{
            let r=solve_certified(2,&clues,100_000,0).unwrap();
            let p=r.proof.unwrap();
            assert_eq!(verify_proof(2,&clues,&p,100_000),Some((r.status,r.witnesses)));
            if !p.nodes.is_empty(){
                let mut bad=p.clone();bad.nodes[bad.root]=Node::Done;
                if !clues.iter().all(|&x|x!=0){assert!(verify_proof(2,&clues,&bad,100_000).is_none());}
            }
        }
        assert_eq!(solve_certified(2,&vec![0;16],0,0).unwrap().status,Status::BudgetExhausted);
    }
    #[test]
    fn oracle_against_original(){
        let board=[1,2,3,4,3,4,1,2,2,1,4,3,4,3,2,1];
        for seed in 0..256usize{
            let mut clues=board;
            for (i,d) in clues.iter_mut().enumerate(){if (seed.rotate_left((i%8) as u32)^i*13)&3!=0{*d=0;}}
            if seed%5==0{clues[seed%16]=seed%4+1;}
            let old=super::super::solve(2,&clues,100_000).unwrap();
            let r=solve_certified(2,&clues,100_000,0).unwrap();
            assert_eq!(r.status,old.status);
            assert_eq!(verify_proof(2,&clues,&r.proof.unwrap(),100_000),Some((r.status,r.witnesses)));
        }
    }
}
