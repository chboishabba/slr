//! Independent validation owner: dense board, whole-board capture scan,
//! chronological set membership and explicit coordinate transforms. Never
//! used to select production moves. No group cache, bitboards, Patricia
//! trie, regional patch, DAG or sparse field in this implementation.
use crate::{go::{Go,Color,Move,Error},dag::BinaryProof,Game};
use std::collections::{BTreeSet,BTreeMap,VecDeque};

#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct DenseGo{
    pub(crate) n:usize,pub(crate) komi2:i32,pub(crate) cells:Vec<u8>,
    pub(crate) turn:u8,pub(crate) passes:u8,pub(crate) seen:BTreeSet<Vec<u8>>,
}
fn other(c:u8)->u8{3-c}
fn colour(c:Color)->u8{match c{Color::Black=>1,Color::White=>2}}
fn adj(n:usize,p:usize)->impl Iterator<Item=usize>{
    let (x,y)=(p%n,p/n);
    [x.checked_sub(1).map(|q|y*n+q),(x+1<n).then_some(y*n+x+1),
      y.checked_sub(1).map(|q|q*n+x),(y+1<n).then_some((y+1)*n+x)].into_iter().flatten()
}
fn group(n:usize,b:&[u8],p:usize)->BTreeSet<usize>{
    let mut found=BTreeSet::from([p]);let mut q=VecDeque::from([p]);
    while let Some(i)=q.pop_front(){for j in adj(n,i){
        if b[j]==b[p]&&found.insert(j){q.push_back(j);}
    }}found
}
fn liberties(n:usize,b:&[u8],g:&BTreeSet<usize>)->BTreeSet<usize>{
    g.iter().flat_map(|&p|adj(n,p)).filter(|&q|b[q]==0).collect()
}
impl DenseGo{
    pub(crate) fn new(n:usize,k:i32)->Result<Self,Error>{
        if !(2..=19).contains(&n){return Err(Error::Size);}
        if !(-100..=100).contains(&k){return Err(Error::Komi);}
        let cells=vec![0;n*n];let seen=BTreeSet::from([cells.clone()]);
        Ok(Self{n,komi2:k,cells,turn:1,passes:0,seen})
    }
    pub(crate) fn play(&self,m:Move)->Result<(Self,Vec<usize>),Error>{
        if self.passes==2{return Err(Error::Terminal);}
        let Move::Place(p)=m else{
            let mut s=self.clone();s.turn=other(s.turn);s.passes+=1;return Ok((s,vec![]));
        };
        if p>=self.cells.len(){return Err(Error::OutOfBounds);}
        if self.cells[p]!=0{return Err(Error::Occupied);}
        let mut b=self.cells.clone();b[p]=self.turn;
        let mut visited=BTreeSet::new();let mut captured=BTreeSet::new();
        // Whole-board scan, no incident-chain assumption.
        for i in 0..b.len(){
            if b[i]!=other(self.turn)||visited.contains(&i){continue;}
            let g=group(self.n,&b,i);visited.extend(g.iter().copied());
            if liberties(self.n,&b,&g).is_empty(){captured.extend(g);}
        }
        for &i in &captured{b[i]=0;}
        if liberties(self.n,&b,&group(self.n,&b,p)).is_empty(){return Err(Error::Suicide);}
        if self.seen.contains(&b){return Err(Error::Repetition);}
        let mut s=self.clone();s.seen.insert(b.clone());s.cells=b;s.turn=other(s.turn);s.passes=0;
        captured.insert(p);Ok((s,captured.into_iter().collect()))
    }
    pub(crate) fn group_at(&self,p:usize)->Option<(Vec<usize>,Vec<usize>)>{
        if p>=self.cells.len()||self.cells[p]==0{return None;}
        let g=group(self.n,&self.cells,p);let l=liberties(self.n,&self.cells,&g);
        Some((g.into_iter().collect(),l.into_iter().collect()))
    }
    pub(crate) fn area(&self)->i32{
        let mut seen=BTreeSet::new();let mut sum=0;
        for (p,&c) in self.cells.iter().enumerate(){
            if c==1{sum+=1;}else if c==2{sum-=1;}else if !seen.contains(&p){
                let r=group(self.n,&self.cells,p);seen.extend(r.iter().copied());
                let colours:BTreeSet<_>=r.iter().flat_map(|&q|adj(self.n,q)).map(|q|self.cells[q]).filter(|&x|x!=0).collect();
                if colours==BTreeSet::from([1]){sum+=r.len() as i32;}
                if colours==BTreeSet::from([2]){sum-=r.len() as i32;}
            }
        }2*sum-self.komi2
    }
    pub(crate) fn matches_native(&self,s:&Go)->bool{
        self.n==s.size()&&self.komi2==s.komi2()&&self.turn==colour(s.turn())&&self.passes==s.consecutive_passes()&&
        self.area()==s.area_score2()&&s.audit_dense(self)&&(0..self.cells.len()).all(|p|{
            self.cells[p]==s.at(p).map(colour).unwrap_or(0)&&
            self.group_at(p).map(|(_,l)|l.len() as i32)==s.group_liberties(p)
        })
    }
    fn terminal(&self,t:usize,k:u8,h:u16)->Option<i32>{
        if self.cells[t]!=k{Some(1)}else if h==0||self.passes==2{Some(0)}else{None}
    }
    /// Independent dense closed-incidence elimination. Unlike the native
    /// producer, retain sets of chain indices and recompute region validity
    /// directly each round; no native group or certificate calls.
    fn pass_alive(&self,t:usize,k:u8,work:&mut Work)->Option<bool>{
        let n=self.n;let b=&self.cells;let mut covered=BTreeSet::new();
        let mut chains=Vec::new();
        for p in 0..b.len(){if b[p]==k&&!covered.contains(&p){
            work.charge(b.len())?;let g=group(n,b,p);covered.extend(g.iter().copied());
            let free=liberties(n,b,&g);chains.push((g,free));
        }}
        let target=chains.iter().position(|(g,_)|g.contains(&t))?;
        let mut regions=Vec::new();covered.clear();
        for p in 0..b.len(){if b[p]==0&&!covered.contains(&p){
            work.charge(b.len())?;let r=group(n,b,p);covered.extend(r.iter().copied());
            let rim:BTreeSet<_>=r.iter().flat_map(|&q|adj(n,q)).filter(|q|!r.contains(q)).collect();
            if rim.is_empty()||rim.iter().any(|&q|b[q]!=k){continue;}
            regions.push((r,rim));
        }}
        let mut active:BTreeSet<_>=(0..chains.len()).collect();
        loop{
            work.charge(b.len().saturating_mul(chains.len()+regions.len()+1))?;
            let support:BTreeSet<_>=active.iter().flat_map(|&i|chains[i].0.iter().copied()).collect();
            let next:BTreeSet<_>=active.iter().copied().filter(|&i|{
                regions.iter().filter(|(r,rim)|rim.is_subset(&support)&&r.is_subset(&chains[i].1)).take(2).count()==2
            }).collect();
            if !next.contains(&target){return Some(false);}
            if next==active{return Some(true);}
            active=next;
        }
    }
    fn cut(&self,t:usize,k:u8,h:u16,multi_life:bool,work:&mut Work)->Option<Option<i32>>{
        if let Some(v)=self.terminal(t,k,h){return Some(Some(v));}
        work.charge(self.cells.len())?;
        let (stones,free)=self.group_at(t)?;
        if free.iter().filter(|&&p|adj(self.n,p).all(|q|stones.contains(&q))).take(2).count()==2{return Some(Some(0));}
        let attacks=turns(self.turn,h,other(k));
        if free.len()>attacks||attacks==0{return Some(Some(0));}
        if self.turn!=k{
            if free.len()==1{
                work.charge(self.transition_charge())?;
                if self.play(Move::Place(free[0])).is_ok_and(|(s,_)|s.cells[t]!=k){return Some(Some(1));}
            }
            if attacks==1{return Some(Some(0));}
        }
        if multi_life&&self.pass_alive(t,k,work)?{return Some(Some(0));}
        Some(None)
    }
    fn transition_charge(&self)->usize{
        // Deliberate work proxy: charge board scans and all retained
        // history cells for each candidate. Not a wall-clock or byte bound.
        self.cells.len().saturating_mul(self.seen.len().saturating_add(4))
    }
    fn actions(&self,work:&mut Work)->Option<Vec<Move>>{
        let mut out=vec![];
        for m in (0..self.cells.len()).map(Move::Place).chain(std::iter::once(Move::Pass)){
            work.charge(self.transition_charge())?;
            if self.play(m).is_ok(){out.push(m);}
        }Some(out)
    }
    fn projected(&self,h:u16,work:&mut Work)->Option<BTreeSet<Vec<u8>>>{
        work.charge(self.cells.len().saturating_mul(self.seen.len()))?;
        Some(self.seen.iter().filter(|b|(1..=2).all(|c|{
            b.iter().zip(&self.cells).filter(|(x,y)|**x==c&&**y!=c).count()<=turns(self.turn,h,c)
        })).cloned().collect())
    }
    fn stabilizer(&self,t:usize,h:u16,work:&mut Work)->Option<Vec<u8>>{
        let seen=self.projected(h,work)?;let mut out=vec![];
        for g in 0..8{
            if point(self.n,t,g)!=t{continue;}
            work.charge(self.cells.len().saturating_mul(seen.len()+1))?;
            if transformed(self.n,&self.cells,g)!=self.cells{continue;}
            if seen.iter().map(|b|transformed(self.n,b,g)).collect::<BTreeSet<_>>()==seen{out.push(g);}
        }Some(out)
    }
    fn partition(&self,t:usize,k:u8,h:u16,multi_life:bool,work:&mut Work)->Option<Vec<Move>>{
        let stab=self.stabilizer(t,h,work)?;
        let actions=self.actions(work)?;let mut classes=BTreeMap::new();
        for m in actions{
            work.charge(self.transition_charge())?;
            let (s,_)=self.play(m).ok()?;
            let key=if let Some(v)=s.cut(t,k,h-1,multi_life,work)?{Class::Value(v)}else{
                Class::Orbit(match m{Move::Pass=>self.cells.len(),Move::Place(p)=>stab.iter().map(|&g|point(self.n,p,g)).min()?})
            };
            classes.entry(key).or_insert(m);
        }Some(classes.into_values().collect())
    }
}
fn turns(turn:u8,h:u16,c:u8)->usize{(h as usize+(turn==c)as usize)/2}
fn point(n:usize,p:usize,g:u8)->usize{
    let (x,y)=(p%n,p/n);let (x,y)=match g{
        0=>(x,y),1=>(n-1-y,x),2=>(n-1-x,n-1-y),3=>(y,n-1-x),
        4=>(n-1-x,y),5=>(n-1-y,n-1-x),6=>(x,n-1-y),_=>(y,x)
    };y*n+x
}
pub(crate) fn transformed(n:usize,b:&[u8],g:u8)->Vec<u8>{
    let mut v=vec![0;b.len()];for (i,&c) in b.iter().enumerate(){v[point(n,i,g)]=c;}v
}
#[derive(PartialEq,Eq,PartialOrd,Ord)]
enum Class{Value(i32),Orbit(usize)}
struct Work{left:usize}
impl Work{fn charge(&mut self,n:usize)->Option<()>{self.left=self.left.checked_sub(n)?;Some(())}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Audit{Accepted,Rejected,WorkLimit}
/// Separate rule receiver for DGP1. No use of native Go, cached groups,
/// native key, DAG or native quotient producer. WorkLimit is not rejection
/// of the mathematical claim and never counts as accepted evidence.
pub fn verify(size:usize,komi2:i32,log:&[Move],target:usize,h:u16,v:i32,
    tree:&BinaryProof<Move>,quotient:bool,multi_life:bool,work_limit:usize)->Audit{
    fn walk(s:&DenseGo,t:usize,k:u8,h:u16,v:i32,p:&BinaryProof<Move>,q:bool,multi_life:bool,w:&mut Work)->Option<bool>{
        w.charge(1)?;
        let end=if q{s.cut(t,k,h,multi_life,w)?}else{s.terminal(t,k,h)};
        if let Some(x)=end{return Some(x==v&&matches!(p,BinaryProof::Leaf));}
        let existential=(s.turn!=k)==(v==1);
        match p{
            BinaryProof::Exists(m,child) if existential=>{
                // The favorable side may choose ANY legal action; the
                // universal side is where complete coverage is essential.
                w.charge(s.transition_charge())?;
                let Ok((next,_))=s.play(*m)else{return Some(false);};
                walk(&next,t,k,h-1,v,child,q,multi_life,w)
            }
            BinaryProof::All(es) if !existential=>{
                let ms=if q{s.partition(t,k,h,multi_life,w)?}else{s.actions(w)?};
                if ms.len()!=es.len(){return Some(false);}
                for m in ms{
                    let mut matches=es.iter().filter(|(a,_)|*a==m);
                    let Some((_,child))=matches.next()else{return Some(false);};
                    if matches.next().is_some(){return Some(false);}
                    w.charge(s.transition_charge())?;
                    let Ok((next,_))=s.play(m)else{return Some(false);};
                    if !walk(&next,t,k,h-1,v,child,q,multi_life,w)?{return Some(false);}
                }Some(true)
            }
            _=>Some(false)
        }
    }
    if h>12||log.len()>16384||!(0..=1).contains(&v){return Audit::Rejected;}
    let Ok(mut s)=DenseGo::new(size,komi2)else{return Audit::Rejected;};
    let mut work=Work{left:work_limit};
    for &m in log{
        if work.charge(s.transition_charge()).is_none(){return Audit::WorkLimit;}
        let Ok((next,_))=s.play(m)else{return Audit::Rejected;};s=next;
    }
    let Some(&k)=s.cells.get(target)else{return Audit::Rejected;};
    if k==0{return Audit::Rejected;}
    match walk(&s,target,k,h,v,tree,quotient,multi_life,&mut work){
        Some(true)=>Audit::Accepted,Some(false)=>Audit::Rejected,None=>Audit::WorkLimit
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn independent_dense_transition_and_undo(){
        fn walk(s:&Go,d:&DenseGo,h:u8){
            assert!(d.matches_native(s));
            for m in (0..d.cells.len()).map(Move::Place).chain(std::iter::once(Move::Pass)){
                let mut a=s.clone();let got=a.play(m);
                match (got,d.play(m)){
                    (Ok(r),Ok((b,dirty)))=>{
                        assert_eq!(r.changed_points(),dirty);assert!(b.matches_native(&a));
                        if let Move::Place(p)=m{
                            for &q in dirty.iter().filter(|&&q|q!=p){
                                let (chain,liberties)=d.group_at(q).unwrap();
                                assert_eq!(liberties,vec![p]);
                                assert!(chain.iter().all(|i|dirty.contains(i)&&b.cells[*i]==0));
                                assert_eq!(b.cells[p],d.turn);
                            }
                        }
                        if h>0{walk(&a,&b,h-1);}
                        a.reopen(r).unwrap();assert_eq!(a.oriented_key(),s.oriented_key());
                    }
                    (Err(x),Err(y))=>{assert_eq!(x,y);assert_eq!(a.oriented_key(),s.oriented_key());}
                    _=>panic!("dense/native legality mismatch")
                }
            }
        }
        walk(&Go::new(2,1).unwrap(),&DenseGo::new(2,1).unwrap(),5);
    }
}
