//! Go rules kernel: area score, positional superko, no suicide, pass exempt.
//! Two passes end play; score the board as played (no dead-stone adjudication).
use crate::Game;
use std::sync::{Arc,Mutex};

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash,Default)]
struct Bits([u64;6]);
impl Bits {
    fn has(self,p:usize)->bool { self.0[p/64] & (1u64<<(p%64)) != 0 }
    fn add(&mut self,p:usize) { self.0[p/64] |= 1u64<<(p%64); }
    fn remove(&mut self,p:usize) { self.0[p/64] &= !(1u64<<(p%64)); }
    fn count(self)->i32 { self.0.iter().map(|w|w.count_ones() as i32).sum() }
    fn first(self)->Option<usize> { self.0.iter().enumerate().find(|(_,w)|**w!=0).map(|(i,w)|64*i+w.trailing_zeros() as usize) }
    fn union(self,b:Self)->Self { Self(std::array::from_fn(|i|self.0[i]|b.0[i])) }
    fn minus(self,b:Self)->Self { Self(std::array::from_fn(|i|self.0[i]&!b.0[i])) }
    fn empty(self)->bool {self.first().is_none()}
    fn intersects(self,b:Self)->bool {self.minus(b)!=self}
    fn points(self)->impl Iterator<Item=usize>{(0..384).filter(move |&p|self.has(p))}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub enum Color { Black, White }
impl Color { fn other(self)->Self {match self {Self::Black=>Self::White,Self::White=>Self::Black}} }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Move { Place(usize), Pass }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error { Size, Komi, Terminal, OutOfBounds, Occupied, Suicide, Repetition, WrongReceipt, StaleRegion }
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash,Default)]
struct Board { black:Bits, white:Bits }
impl Board {
    fn stones(self,c:Color)->Bits {match c {Color::Black=>self.black,Color::White=>self.white}}
    fn stones_mut(&mut self,c:Color)->&mut Bits {match c {Color::Black=>&mut self.black,Color::White=>&mut self.white}}
    fn occupied(self)->Bits {self.black.union(self.white)}
}
fn neighbors(n:usize,p:usize)->impl Iterator<Item=usize>{
    let x=p%n;let y=p/n;
    [if x>0{Some(p-1)}else{None},if x+1<n{Some(p+1)}else{None},
     if y>0{Some(p-n)}else{None},if y+1<n{Some(p+n)}else{None}].into_iter().flatten()
}
fn component(n:usize,allowed:Bits,p:usize)->Bits{
    let mut seen=Bits::default();let mut pending=Bits::default();
    seen.add(p);pending.add(p);
    while let Some(i)=pending.first(){pending.remove(i);
        for j in neighbors(n,i){if allowed.has(j)&&!seen.has(j){seen.add(j);pending.add(j);}}
    }
    seen
}
fn boundary(n:usize,g:Bits)->Bits{
    let mut work=g;let mut out=Bits::default();
    while let Some(p)=work.first(){work.remove(p);for j in neighbors(n,p){out.add(j);}}
    out.minus(g)
}
fn liberties(n:usize,b:Board,g:Bits)->Bits{boundary(n,g).minus(b.occupied())}
// A group observation depends on its entire support and open boundary.
// If those coordinates do not change, neither membership nor liberties change.
#[derive(Clone,Debug,PartialEq,Eq)]
struct Group { color:Color, stones:Bits, rim:Bits, free:Bits }
#[derive(Clone,Debug,Default,PartialEq,Eq)]
struct Groups { items:Vec<Group>, index:Vec<Option<usize>> }
impl Groups {
    fn refresh(&self,n:usize,b:Board,dirty:Bits)->Self {
        let mut retained:Vec<Group>=self.items.iter().filter(|g|!g.stones.union(g.rim).intersects(dirty)).cloned().collect();
        let mut covered=retained.iter().fold(Bits::default(),|a,g|a.union(g.stones));
        let mut remaining=b.occupied().minus(covered);
        while let Some(p)=remaining.first(){
            let color=if b.black.has(p){Color::Black}else{Color::White};
            let stones=component(n,b.stones(color),p);
            let rim=boundary(n,stones);
            debug_assert!(!stones.intersects(covered));
            covered=covered.union(stones);remaining=remaining.minus(stones);
            retained.push(Group{color,stones,rim,free:rim.minus(b.occupied())});
        }
        retained.sort_by_key(|g|g.stones.first());
        let mut index=vec![None;n*n];
        for (i,g) in retained.iter().enumerate(){for p in g.stones.points(){index[p]=Some(i);}}
        Self{items:retained,index}
    }
    fn at(&self,p:usize)->Option<&Group>{self.index.get(p).copied().flatten().map(|i|&self.items[i])}
}
fn transform_point(n:usize,p:usize,sym:u8)->usize{
    let (mut x,mut y)=(p%n,p/n);
    if sym>=4{x=n-1-x;}
    for _ in 0..sym%4{(x,y)=(n-1-y,x);}
    y*n+x
}
fn transform_board(n:usize,b:Board,sym:u8)->Board{
    let mut out=Board::default();
    for c in [Color::Black,Color::White]{
        for p in b.stones(c).points(){out.stones_mut(c).add(transform_point(n,p,sym));}
    }
    out
}
// Compressed immutable binary trie over the literal 768-bit board key.
// Shape is determined by the set, not the insertion order. No hash-only identity.
fn board_word(b:Board,i:usize)->u64{if i<6{b.black.0[i]}else{b.white.0[i-6]}}
fn board_bit(b:Board,i:u16)->bool{board_word(b,i as usize/64)&(1u64<<(63-i%64))!=0}
fn first_difference(a:Board,b:Board)->Option<u16>{
    (0..12).find_map(|i|{let x=board_word(a,i)^board_word(b,i);
        (x!=0).then(|| (64*i+x.leading_zeros() as usize) as u16)})
}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
enum Seen { Leaf(Board), Fork{bit:u16,zero:Arc<Seen>,one:Arc<Seen>} }
impl Seen{
    fn representative(&self)->Board{match self{Self::Leaf(b)=>*b,Self::Fork{zero,..}=>zero.representative()}}
    fn contains(&self,b:Board)->bool{match self{
        Self::Leaf(a)=>*a==b,
        Self::Fork{bit,zero,one}=>if board_bit(b,*bit){one.contains(b)}else{zero.contains(b)}
    }}
    fn insert(root:&Arc<Self>,b:Board)->Arc<Self>{
        let Some(d)=first_difference(root.representative(),b) else{return root.clone();};
        match root.as_ref(){
            Self::Fork{bit,zero,one} if *bit<=d=>{
                if board_bit(b,*bit){let next=Self::insert(one,b);
                    if Arc::ptr_eq(&next,one){return root.clone();}
                    Arc::new(Self::Fork{bit:*bit,zero:zero.clone(),one:next})
                }else{let next=Self::insert(zero,b);
                    if Arc::ptr_eq(&next,zero){return root.clone();}
                    Arc::new(Self::Fork{bit:*bit,zero:next,one:one.clone()})
                }
            }
            _=>{let leaf=Arc::new(Self::Leaf(b));
                let (zero,one)=if board_bit(b,d){(root.clone(),leaf)}else{(leaf,root.clone())};
                Arc::new(Self::Fork{bit:d,zero,one})
            }
        }
    }
    /// Filter a canonical Patricia tree, retaining unchanged allocations.
    fn filter(root:&Arc<Self>,keep:&impl Fn(Board)->bool)->Option<Arc<Self>>{
        match root.as_ref(){
            Self::Leaf(b)=>keep(*b).then(||root.clone()),
            Self::Fork{bit,zero,one}=>match(Self::filter(zero,keep),Self::filter(one,keep)){
                (None,None)=>None,(Some(z),None)=>Some(z),(None,Some(o))=>Some(o),
                (Some(z),Some(o))=>if Arc::ptr_eq(&z,zero)&&Arc::ptr_eq(&o,one){Some(root.clone())}
                    else{Some(Arc::new(Self::Fork{bit:*bit,zero:z,one:o}))}
            }
        }
    }
    fn each(&self,f:&mut impl FnMut(Board)){match self{
        Self::Leaf(b)=>f(*b),Self::Fork{zero,one,..}=>{zero.each(f);one.each(f);}
    }}
    fn size(&self)->usize{match self{Self::Leaf(_)=>1,Self::Fork{zero,one,..}=>zero.size()+one.size()}}
    fn transformed(&self,n:usize,g:u8)->Arc<Self>{
        let mut out:Option<Arc<Self>>=None;
        self.each(&mut |b|{let b=transform_board(n,b,g);out=Some(match out.take(){
            Some(root)=>Self::insert(&root,b),None=>Arc::new(Self::Leaf(b))
        });});out.expect("nonempty history")
    }
    #[cfg(test)]
    fn collect(&self,out:&mut Vec<Board>){match self{
        Self::Leaf(b)=>out.push(*b),Self::Fork{zero,one,..}=>{zero.collect(out);one.collect(out);}
    }}
}
/// Exact finite-horizon value identity (fixed rules/evaluator in this module).
/// All historical boards use ONE common spatial transformation.
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub struct GoKey { n:usize, komi2:i32, turn:Color, passes:u8, board:Board, seen:Arc<Seen> }
#[derive(Debug)]
struct History { orbit:[Arc<Seen>;8] }
impl History {
    fn initial(n:usize,b:Board)->Self{
        Self{orbit:std::array::from_fn(|i|Arc::new(Seen::Leaf(transform_board(n,b,i as u8))))}
    }
    fn contains(&self,b:Board)->bool{self.orbit[0].contains(b)}
    fn append(&self,n:usize,b:Board)->Self{
        Self{orbit:std::array::from_fn(|i|Seen::insert(&self.orbit[i],transform_board(n,b,i as u8)))}
    }
}
#[derive(Clone,Debug)]
pub struct Go { n:usize, board:Board, turn:Color, passes:u8, komi2:i32, history:Arc<History>, groups:Arc<Groups>, regional:Arc<Mutex<RegionalCache>> }
/// Conservative two-singleton-eye certificate, not a complete Benson solver.
/// Survival against opponent placements/pass while the owner leaves the
/// group and both eye points unchanged. No claim about owner filling eyes.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct TwoEyeCertificate{n:usize,color:Color,stones:Bits,eyes:[usize;2]}
impl TwoEyeCertificate{
    pub fn eyes(&self)->[usize;2]{self.eyes}
    pub fn recheck(&self,s:&Go)->bool{
        if s.n!=self.n{return false;}
        let Some(p)=self.stones.first() else{return false;};
        let Some(g)=s.groups.at(p) else{return false;};
        g.color==self.color && self.stones.minus(g.stones).empty() &&
            self.eyes.iter().all(|&q|s.at(q).is_none() &&
                neighbors(s.n,q).all(|r|g.stones.has(r)))
    }
}
/// Benson-style pass-alive fixed point restricted to initially empty
/// monochromatically enclosed regions. No classification of omitted groups
/// as dead, and no assumption that an arbitrary owner move preserves life.
/// Attribution: D. B. Benson, Life in the Game of Go (1976).
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct PassAlive {
    n:usize,color:Color,stones:Bits,regions:Vec<Bits>,
}
impl PassAlive {
    pub fn stones(&self)->Vec<usize>{self.stones.points().collect()}
    pub fn regions(&self)->Vec<Vec<usize>>{self.regions.iter().map(|r|r.points().collect()).collect()}
    pub fn contains(&self,p:usize)->bool{p<self.n*self.n&&self.stones.has(p)}
    /// Direct certificate receiver: no dependence on fixed-point deletion
    /// order or the producer's group cache. Every retained region is
    /// a connected, initially empty component enclosed by retained chains.
    /// Every complete retained chain has two distinct vital regions.
    pub fn recheck(&self,s:&Go)->bool{
        if self.n!=s.n||!self.stones.minus(s.board.stones(self.color)).empty(){return false;}
        let mut remaining=self.stones;let mut chains=Vec::new();
        while let Some(p)=remaining.first(){
            let g=component(s.n,s.board.stones(self.color),p);
            if !g.minus(self.stones).empty(){return false;}
            remaining=remaining.minus(g);chains.push(g);
        }
        let mut covered=Bits::default();
        for &r in &self.regions{
            let Some(p)=r.first()else{return false;};
            if r.intersects(s.board.occupied())||r.intersects(covered){return false;}
            let rim=boundary(s.n,r);
            if rim.empty()||!rim.minus(self.stones).empty(){return false;}
            if component(s.n,r,p)!=r{return false;}
            if !chains.iter().any(|&g|r.minus(liberties(s.n,s.board,g)).empty()){return false;}
            covered=covered.union(r);
        }
        chains.iter().all(|&g|{
            let free=liberties(s.n,s.board,g);
            self.regions.iter().filter(|r|r.minus(free).empty()).count()>=2
        })
    }
    /// A pass-defense residual: original stones retained, each original
    /// region still has an empty point, and no owner placement inside it.
    /// Only valid starting from recheck; not a new initial certificate.
    pub fn residual(&self,s:&Go)->bool{
        self.n==s.n&&self.stones.minus(s.board.stones(self.color)).empty()&&
        self.regions.iter().all(|r|!r.minus(s.board.occupied()).empty()&&!r.intersects(s.board.stones(self.color)))
    }
    /// Checked one-step induction control using the actual native rules.
    /// Refuse arbitrary owner moves; attacker pass/place uses normal PSK.
    pub fn defend_step(&self,s:&Go,m:Move)->Result<Go,Error>{
        if !self.residual(s)||(s.turn==self.color&&m!=Move::Pass){return Err(Error::StaleRegion);}
        let mut next=s.clone();next.play(m)?;
        if !self.residual(&next){return Err(Error::StaleRegion);}
        Ok(next)
    }

}
/// One-placement geometric observation. Does NOT certify global legality:
/// superko and terminal status are checked against the receiving state.
#[derive(Clone,Debug)]
pub struct RegionalMove {
    n:usize, mover:Color, point:usize, support:Bits,
    black:Bits,white:Bits,captured:Bits,
}
impl RegionalMove {
    pub fn dependencies(&self)->Vec<usize>{self.support.points().collect()}
    pub fn captures(&self)->Vec<usize>{self.captured.points().collect()}
    fn patch(&self,s:&Go)->Result<Board,Error>{
        if s.n!=self.n||s.turn!=self.mover||
            s.board.black.minus(s.board.black.minus(self.support))!=self.black||
            s.board.white.minus(s.board.white.minus(self.support))!=self.white{
            return Err(Error::StaleRegion);
        }
        if s.passes>=2{return Err(Error::Terminal);}
        let mut b=s.board;b.stones_mut(self.mover).add(self.point);
        let enemy=self.mover.other();*b.stones_mut(enemy)=b.stones(enemy).minus(self.captured);
        if s.history.contains(b){return Err(Error::Repetition);}
        Ok(b)
    }
    pub fn admit(&self,s:&Go)->Result<(),Error>{self.patch(s).map(|_|())}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct RegionalStats{pub hits:u64,pub misses:u64,pub stale:u64}
#[derive(Debug)]
struct RegionalCache{slots:Vec<Option<RegionalMove>>,stats:RegionalStats}
impl RegionalCache{
    fn new(n:usize)->Self{Self{slots:vec![None;2*n*n],stats:RegionalStats::default()}}
}
/// A recorded legal line, not a tactical proof over opponent alternatives.
/// Every step checks the receiving whole-board history and its local geometry.
#[derive(Clone,Debug)]
enum LineStep{Place(RegionalMove),Pass(Color)}
#[derive(Clone,Debug)]
pub struct RegionalLine{steps:Vec<LineStep>,n:usize,support:Bits}
impl RegionalLine{
    pub fn record(start:&Go,moves:&[Move])->Result<Self,Error>{
        let mut s=start.clone();let mut steps=Vec::with_capacity(moves.len());let mut support=Bits::default();
        for &m in moves{
            match m{
                Move::Place(p)=>{let r=s.regional_move(p)?;support=support.union(r.support);
                    s.play_regional(&r)?;steps.push(LineStep::Place(r));}
                Move::Pass=>{let c=s.turn;s.play(m)?;steps.push(LineStep::Pass(c));}
            }
        }
        Ok(Self{steps,n:start.n,support})
    }
    pub fn dependencies(&self)->Vec<usize>{self.support.points().collect()}
    /// Work on a private successor; rejection never changes receiver state.
    pub fn replay(&self,start:&Go)->Result<Go,(usize,Error)>{
        if self.n!=start.n{return Err((0,Error::StaleRegion));}
        let mut s=start.clone();
        for (i,step) in self.steps.iter().enumerate(){
            let result=match step{
                LineStep::Place(r)=>s.play_regional(r),
                LineStep::Pass(c)=>if *c==s.turn{s.play(Move::Pass)}else{Err(Error::StaleRegion)},
            };
            result.map_err(|e|(i,e))?;
        }
        Ok(s)
    }
}
/// Opaque exact inverse delta. The receiver checks the successor and lineage
/// before consuming this receipt. A pass does not append repetition history.
#[derive(Debug)]
pub struct Receipt {
    mv:Move, captured:Bits, old_passes:u8, old_history:Arc<History>,
    after_history:Arc<History>, after_board:Board, after_turn:Color,
    after_passes:u8,n:usize,komi2:i32,old_groups:Arc<Groups>,
}
use crate::{resource_graph::ResourceNode,resources::Allocation};
impl ResourceNode for Seen{
    fn allocation(&self)->Allocation{Allocation{address:self as *const Self as usize,bytes:std::mem::size_of::<Self>()}}
    fn children<'a>(&'a self,out:&mut Vec<&'a dyn ResourceNode>){
        if let Self::Fork{zero,one,..}=self{out.push(zero.as_ref());out.push(one.as_ref());}
    }
}
impl ResourceNode for History{
    fn allocation(&self)->Allocation{Allocation{address:self as *const Self as usize,bytes:std::mem::size_of::<Self>()}}
    fn children<'a>(&'a self,out:&mut Vec<&'a dyn ResourceNode>){
        out.extend(self.orbit.iter().map(|x|x.as_ref() as &dyn ResourceNode));
    }
}
impl ResourceNode for Groups{
    fn allocation(&self)->Allocation{use std::mem::size_of;Allocation{address:self as *const Self as usize,
        bytes:size_of::<Self>()+self.items.capacity()*size_of::<Group>()+self.index.capacity()*size_of::<Option<usize>>()}}
    fn children<'a>(&'a self,_:&mut Vec<&'a dyn ResourceNode>){}
}
impl ResourceNode for Mutex<RegionalCache>{
    fn allocation(&self)->Allocation{use std::mem::size_of;let cache=self.lock().expect("regional cache");
        Allocation{address:self as *const Self as usize,bytes:size_of::<Self>()+cache.slots.capacity()*size_of::<Option<RegionalMove>>()}}
    fn children<'a>(&'a self,_:&mut Vec<&'a dyn ResourceNode>){}
}
impl Receipt{
    pub fn changed_points(&self)->Vec<usize>{
        let mut dirty=self.captured;if let Move::Place(p)=self.mv{dirty.add(p);}dirty.points().collect()
    }
}
impl Go {
    pub fn new(n:usize,komi2:i32)->Result<Self,Error>{
        if !(2..=19).contains(&n){return Err(Error::Size);}
        if !(-100..=100).contains(&komi2){return Err(Error::Komi);}
        let board=Board::default();
        Ok(Self{n,board,turn:Color::Black,passes:0,komi2,history:Arc::new(History::initial(n,board)),groups:Arc::new(Groups::default().refresh(n,board,Bits::default())),regional:Arc::new(Mutex::new(RegionalCache::new(n)))})
    }
    /// Same inventory used by legacy diagnostics and resource admission.
    pub(crate) fn resource_roots(&self)->Vec<&dyn ResourceNode>{
        vec![self.history.as_ref(),self.groups.as_ref(),self.regional.as_ref()]
    }
    pub(crate) fn allocations(&self)->Vec<crate::resources::Allocation>{
        use crate::resources::Allocation;
        use std::{mem::size_of,collections::HashSet};
        fn trie(t:&Arc<Seen>,seen:&mut HashSet<usize>,out:&mut Vec<Allocation>){
            let address=Arc::as_ptr(t) as usize;if !seen.insert(address){return;}
            out.push(Allocation{address,bytes:size_of::<Seen>()});
            if let Seen::Fork{zero,one,..}=t.as_ref(){trie(zero,seen,out);trie(one,seen,out);}
        }
        let mut seen=HashSet::new();let mut out=vec![];
        out.push(Allocation{address:Arc::as_ptr(&self.history) as usize,bytes:size_of::<History>()});
        for t in &self.history.orbit{trie(t,&mut seen,&mut out);}
        out.push(Allocation{address:Arc::as_ptr(&self.groups) as usize,bytes:size_of::<Groups>()+
            self.groups.items.capacity()*size_of::<Group>()+self.groups.index.capacity()*size_of::<Option<usize>>()});
        let cache=self.regional.lock().expect("regional cache");
        out.push(Allocation{address:Arc::as_ptr(&self.regional) as usize,bytes:size_of::<Mutex<RegionalCache>>()+
            cache.slots.capacity()*size_of::<Option<RegionalMove>>()});
        out
    }
    pub(crate) fn shared_payload(&self,seen:&mut std::collections::HashSet<usize>)->usize{
        self.allocations().into_iter().filter(|a|seen.insert(a.address)).map(|a|a.bytes).sum()
    }
    pub fn size(&self)->usize{self.n}
    pub fn komi2(&self)->i32{self.komi2}
    pub fn turn(&self)->Color{self.turn}
    pub fn consecutive_passes(&self)->u8{self.passes}
    pub fn at(&self,p:usize)->Option<Color>{
        if p>=self.n*self.n{return None;}
        if self.board.black.has(p){Some(Color::Black)}else if self.board.white.has(p){Some(Color::White)}else{None}
    }
    /// Dense reference correspondence: exact support/liberty sets and the
    /// full literal history in each of the eight common orientations.
    pub(crate) fn audit_dense(&self,d:&crate::go_oracle::DenseGo)->bool{
        use std::collections::BTreeSet;
        let cells=|b:Board|(0..self.n*self.n).map(|p|if b.black.has(p){1u8}else if b.white.has(p){2}else{0}).collect::<Vec<_>>();
        for g in 0..8{
            let mut actual=BTreeSet::new();
            self.history.orbit[g as usize].each(&mut |b|{actual.insert(cells(b));});
            let expected:BTreeSet<_>=d.seen.iter().map(|b|crate::go_oracle::transformed(self.n,b,g)).collect();
            if actual!=expected{return false;}
        }
        (0..self.n*self.n).all(|p|{
            let cached=self.groups.at(p).map(|g|(g.stones.points().collect::<Vec<_>>(),g.free.points().collect::<Vec<_>>()));
            cached==d.group_at(p)
        })
    }
    pub fn group_liberties(&self,p:usize)->Option<i32>{
        if p>=self.n*self.n{return None;}
        self.groups.at(p).map(|g|g.free.count())
    }
    pub fn two_eye_certificate(&self,p:usize)->Option<TwoEyeCertificate>{
        if p>=self.n*self.n{return None;}
        let g=self.groups.at(p)?;
        let mut eyes=g.free.points().filter(|&q|neighbors(self.n,q).all(|r|g.stones.has(r)));
        let a=eyes.next()?;let b=eyes.next()?;
        Some(TwoEyeCertificate{n:self.n,color:g.color,stones:g.stones,eyes:[a,b]})
    }
    /// Exact oriented identity for action-bearing search graph.
    pub fn oriented_key(&self)->GoKey{
        GoKey{n:self.n,komi2:self.komi2,turn:self.turn,passes:self.passes,board:self.board,seen:self.history.orbit[0].clone()}
    }
    fn pass_alive_board(n:usize,board:Board,groups:&Groups,color:Color)->PassAlive{
        let groups=&groups.items;
        let mut active:Vec<bool>=groups.iter().map(|g|g.color==color).collect();
        let mut empty=Bits::default();
        for p in 0..n*n{if !board.occupied().has(p){empty.add(p);}}
        // Each region carries ALL enclosing chains and its vital incidence.
        let mut regions:Vec<(Bits,Vec<usize>,Vec<usize>)>=Vec::new();
        while let Some(p)=empty.first(){
            let r=component(n,empty,p);empty=empty.minus(r);
            let rim=boundary(n,r);
            if rim.empty()||!rim.minus(board.stones(color)).empty(){continue;}
            let enclosing:Vec<_>=groups.iter().enumerate()
                .filter(|(_,g)|g.stones.intersects(rim)).map(|(i,_)|i).collect();
            let vital=enclosing.iter().copied().filter(|&i|r.minus(groups[i].free).empty()).collect();
            regions.push((r,enclosing,vital));
        }
        loop{
            regions.retain(|(_,border,_)|border.iter().all(|&i|active[i]));
            let remove:Vec<_>=active.iter().enumerate().filter(|(i,live)|
                **live && regions.iter().filter(|(_,_,v)|v.contains(i)).count()<2)
                .map(|(i,_)|i).collect();
            if remove.is_empty(){break;}
            for i in remove{active[i]=false;}
        }
        let stones=groups.iter().enumerate().filter(|(i,_)|active[*i])
            .fold(Bits::default(),|a,(_,g)|a.union(g.stones));
        // Report only regions vital to at least one surviving group.
        let regions=regions.into_iter().filter(|(_,_,v)|v.iter().any(|&i|active[i]))
            .map(|(r,_,_)|r).collect();
        let certificate=PassAlive{n:n,color,stones,regions};
        certificate
    }
    pub fn pass_alive(&self,color:Color)->PassAlive{
        let certificate=Self::pass_alive_board(self.n,self.board,&self.groups,color);
        debug_assert!(certificate.recheck(self));certificate
    }
    /// Cheap necessary target-region incidence filter before rebuilding
    /// the fixed point for a virtual board. No positive claim by filter.
    fn life_candidate(n:usize,b:Board,t:usize,color:Color)->bool{
        let g=component(n,b.stones(color),t);let free=liberties(n,b,g);
        let mut empty=Bits::default();
        for p in 0..n*n{if !b.occupied().has(p){empty.add(p);}}
        let mut probes=free;let mut count=0;
        while let Some(p)=probes.first(){
            let r=component(n,empty,p);probes=probes.minus(r);
            if r.minus(free).empty()&&boundary(n,r).minus(b.stones(color)).empty(){
                count+=1;if count==2{return true;}
            }
        }false
    }
    fn life_on_board(n:usize,b:Board,t:usize,color:Color)->bool{
        if !Self::life_candidate(n,b,t,color){return false;}
        let groups=Groups::default().refresh(n,b,Bits::default());
        Self::pass_alive_board(n,b,&groups,color).contains(t)
    }
    pub fn canonical_key(&self)->GoKey{
        (0..8).map(|sym|{
            GoKey{n:self.n,komi2:self.komi2,turn:self.turn,passes:self.passes,
                board:transform_board(self.n,self.board,sym),seen:self.history.orbit[sym as usize].clone()}
        }).min().expect("eight symmetries")
    }
    /// Compute the local transition without admitting global history.
    fn placement_geometry(&self,p:usize)->Result<(Board,Bits),Error>{
        if p>=self.n*self.n{return Err(Error::OutOfBounds);}
        if self.board.occupied().has(p){return Err(Error::Occupied);}
        let mut b=self.board;b.stones_mut(self.turn).add(p);
        let enemy=self.turn.other();let mut captured=Bits::default();
        // Collect each incident enemy component before removing any of them.
        for q in neighbors(self.n,p){
            if b.stones(enemy).has(q)&&!captured.has(q){
                let g=self.groups.at(q).expect("occupied enemy group");
                let mut free=g.free;free.remove(p);
                if free.empty(){captured=captured.union(g.stones);}
            }
        }
        *b.stones_mut(enemy)=b.stones(enemy).minus(captured);
        let mut own=Bits::default();own.add(p);
        for q in neighbors(self.n,p){
            if let Some(g)=self.groups.at(q){if g.color==self.turn{own=own.union(g.stones);}}
        }
        if liberties(self.n,b,own).empty(){return Err(Error::Suicide);}
        Ok((b,captured))
    }
    fn candidate(&self,m:Move)->Result<(Board,Bits),Error>{
        if self.passes>=2{return Err(Error::Terminal);}
        let Move::Place(p)=m else{return Ok((self.board,Bits::default()));};
        if p>=self.n*self.n{return Err(Error::OutOfBounds);}
        let slot=p+if self.turn==Color::Black{0}else{self.n*self.n};
        let cached=self.regional.lock().expect("regional cache").slots[slot].clone();
        if let Some(r)=cached{
            match r.patch(self){
                Err(Error::StaleRegion)=>{self.regional.lock().expect("regional cache").stats.stale+=1;}
                result=>{self.regional.lock().expect("regional cache").stats.hits+=1;
                    return result.map(|b|(b,r.captured));}
            }
        }
        self.regional.lock().expect("regional cache").stats.misses+=1;
        let r=self.regional_move(p)?;
        let result=r.patch(self).map(|b|(b,r.captured));
        self.regional.lock().expect("regional cache").slots[slot]=Some(r);
        result
    }
    /// Integer graph heat filter on the actual nonperiodic board.
    /// Polynomial in the graph Laplacian, with deterministic rounding.
    /// This is an influence heuristic, never a territory or value bound.
    pub fn influence(&self,rounds:u8)->Vec<i32>{
        let mut u:Vec<i32>=(0..self.n*self.n).map(|p|match self.at(p){
            Some(Color::Black)=>256,Some(Color::White)=>-256,None=>0
        }).collect();
        for _ in 0..rounds.min(16){
            u=(0..u.len()).map(|p|{
                let mut sum=8*u[p];
                for q in neighbors(self.n,p){sum+=u[q]-u[p];}
                sum/8
            }).collect();
        }
        u
    }
    /// Prefer tactical pressure, contested influence and small/cached
    /// geometric acquisitions, only among decision-relevant alternatives.
    /// No value or legality promotion follows from this score.
    pub fn geometry_priorities(&self,moves:&[Move])->Vec<i32>{
        let u=self.influence(4);
        let cache=self.regional.lock().expect("regional cache");
        moves.iter().map(|m|{
            let Move::Place(p)=*m else{return -4096;};
            if p>=u.len(){return i32::MIN;}
            let slot=p+if self.turn==Color::Black{0}else{self.n*self.n};
            let mut adjacent=Bits::default();let mut pressure=0;
            for q in neighbors(self.n,p){
                if let Some(g)=self.groups.at(q){
                    if adjacent.intersects(g.stones){continue;}
                    adjacent=adjacent.union(g.stones);
                    if g.free.count()==1{pressure+=512+64*g.stones.count();}
                    else if g.free.count()==2{pressure+=96;}
                }
            }
            let reuse=cache.slots[slot].as_ref().filter(|r|
                r.n==self.n && r.mover==self.turn &&
                self.board.black.minus(self.board.black.minus(r.support))==r.black &&
                self.board.white.minus(self.board.white.minus(r.support))==r.white
            ).map_or(0,|r|256+128*r.captured.count()-r.support.count());
            pressure+reuse+256-u[p].abs()
        }).collect()
    }
    /// Isolate cache counters and warm state for matched benchmarks.
    pub fn cold_cache_clone(&self)->Self{
        let mut s=self.clone();s.regional=Arc::new(Mutex::new(RegionalCache::new(self.n)));s
    }
    pub fn regional_stats(&self)->RegionalStats{self.regional.lock().expect("regional cache").stats}
    /// Exact geometry support = p, its neighbors, and each incident
    /// chain's full support plus rim. External effects may change global
    /// repetition, but cannot change this local capture/suicide calculation.
    pub fn regional_move(&self,p:usize)->Result<RegionalMove,Error>{
        let (_,captured)=self.placement_geometry(p)?;
        let mut support=Bits::default();support.add(p);
        for q in neighbors(self.n,p){support.add(q);
            if let Some(g)=self.groups.at(q){support=support.union(g.stones).union(g.rim);}}
        Ok(RegionalMove{n:self.n,mover:self.turn,point:p,support,
            black:self.board.black.minus(self.board.black.minus(support)),
            white:self.board.white.minus(self.board.white.minus(support)),captured})
    }
    pub fn play(&mut self,m:Move)->Result<Receipt,Error>{
        let (b,captured)=self.candidate(m)?;
        Ok(self.commit(m,b,captured))
    }
    pub fn play_regional(&mut self,r:&RegionalMove)->Result<Receipt,Error>{
        let b=r.patch(self)?;
        Ok(self.commit(Move::Place(r.point),b,r.captured))
    }
    fn commit(&mut self,m:Move,b:Board,captured:Bits)->Receipt{
        let old_history=self.history.clone();let old_passes=self.passes;
        let old_groups=self.groups.clone();
        if let Move::Place(p)=m{
            let mut dirty=captured;dirty.add(p);
            self.groups=Arc::new(self.groups.refresh(self.n,b,dirty));
        }
        self.board=b;self.turn=self.turn.other();
        match m{
            Move::Pass=>self.passes+=1,
            Move::Place(_)=>{self.passes=0;self.history=Arc::new(old_history.append(self.n,b));}
        }
        Receipt{mv:m,captured,old_passes,old_history,after_history:self.history.clone(),
            after_board:b,after_turn:self.turn,after_passes:self.passes,n:self.n,komi2:self.komi2,old_groups}
    }
    pub fn reopen(&mut self,r:Receipt)->Result<(),Error>{
        if self.n!=r.n||self.komi2!=r.komi2||self.board!=r.after_board||self.turn!=r.after_turn||
            self.passes!=r.after_passes||!Arc::ptr_eq(&self.history,&r.after_history){return Err(Error::WrongReceipt);}
        let mover=self.turn.other();
        if let Move::Place(p)=r.mv{
            self.board.stones_mut(mover).remove(p);
            *self.board.stones_mut(self.turn)=self.board.stones(self.turn).union(r.captured);
        }
        self.turn=mover;self.passes=r.old_passes;self.history=r.old_history;self.groups=r.old_groups;
        Ok(())
    }
    /// Twice the black-minus-white area score, minus twice komi.
    /// Empty components touching both colors or neither are neutral.
    pub fn area_score2(&self)->i32{
        let b=self.board;let mut empty=Bits::default();
        for p in 0..self.n*self.n{if !b.occupied().has(p){empty.add(p);}}
        let mut score=b.black.count()-b.white.count();
        while let Some(p)=empty.first(){
            let region=component(self.n,empty,p);empty=empty.minus(region);
            let border=boundary(self.n,region);
            let black=border.minus(b.black)!=border;
            let white=border.minus(b.white)!=border;
            if black&&!white{score+=region.count();}else if white&&!black{score-=region.count();}
        }
        2*score-self.komi2
    }
}
impl Game for Go {
    type Move=Move;
    fn score_limit(&self)->i32{2*(self.n*self.n) as i32+self.komi2.abs()}
    fn maximizing(&self)->bool{self.turn==Color::Black}
    fn terminal(&self)->Option<i32>{(self.passes>=2).then(||self.area_score2())}
    // Intentionally weak, bounded nonterminal estimator; NOT certified territory.
    fn evaluate(&self)->i32{2*(self.board.black.count()-self.board.white.count())-self.komi2}
    fn moves(&self)->Vec<Move>{
        if self.passes>=2{return vec![];}
        (0..self.n*self.n).map(Move::Place).filter(|m|self.candidate(*m).is_ok()).chain(std::iter::once(Move::Pass)).collect()
    }
    fn successor(&self,m:&Move)->Self{let mut s=self.clone();s.play(*m).expect("legal move");s}
}
/// Bounded whole-board capture game. The original target stone is
/// followed until first removal (even if its chain merges). All legal
/// opponent actions, including remote threats and pass, remain admitted.
#[derive(Clone,Debug)]
pub struct CaptureQuery{state:Go,target:usize,defender:Color}
impl CaptureQuery{
    pub fn new(state:Go,target:usize)->Option<Self>{
        let defender=state.at(target)?;Some(Self{state,target,defender})
    }
    pub fn verify(&self,depth:u16,value:i32,proof:&crate::dag::BinaryProof<Move>,budget:usize)->bool{
        crate::dag::verify_binary(self,depth,value,proof,budget)
    }
}
impl Game for CaptureQuery{
    type Move=Move;
    fn score_limit(&self)->i32{1}
    fn score_range(&self)->crate::Interval{crate::Interval::BINARY}
    fn maximizing(&self)->bool{self.state.turn!=self.defender}
    fn terminal(&self)->Option<i32>{
        if self.state.at(self.target)!=Some(self.defender){Some(1)}
        else if self.state.passes>=2{Some(0)}else{None}
    }
    fn evaluate(&self)->i32{0} // not captured by the specified horizon
    fn moves(&self)->Vec<Move>{if self.terminal().is_some(){vec![]}else{self.state.moves()}}
    fn successor(&self,m:&Move)->Self{Self{state:self.state.successor(m),target:self.target,defender:self.defender}}
}
impl crate::dag::DagGame for CaptureQuery{
    type Key=(GoKey,usize,Color);
    fn action_key(&self)->Self::Key{(self.state.oriented_key(),self.target,self.defender)}
    fn allocations(&self)->Vec<crate::resources::Allocation>{self.state.allocations()}
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{self.state.resource_roots()}
    fn acquisition_priorities(&self,moves:&[Move])->Vec<i32>{
        let mut priorities=self.state.geometry_priorities(moves);
        if let Some(g)=self.state.groups.at(self.target){
            for (i,m) in moves.iter().enumerate(){
                if let Move::Place(p)=*m{
                    if g.free.has(p){priorities[i]+=4096;}
                }
            }
        }
        priorities
    }
}

/// Exact finite-horizon capture quotient. A class is either a known
/// terminal/horizon binary outcome or an orbit of the full state stabilizer.
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
enum CaptureClass{Final(i32),Orbit(usize)}
#[derive(Clone,Debug)]
pub struct CaptureQuotient{query:CaptureQuery,remaining:u16,relevant:Arc<Seen>,cut:Option<i32>,multi_life:bool}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct CapturePartition{pub representative:Move,pub members:Vec<Move>}
impl CaptureQuotient{
    fn turns(turn:Color,h:u16,c:Color)->i32{
        i32::from(h/2)+if h%2==1&&turn==c{1}else{0}
    }
    fn project(root:&Arc<Seen>,s:&Go,h:u16)->Arc<Seen>{
        let black=Self::turns(s.turn,h,Color::Black);let white=Self::turns(s.turn,h,Color::White);
        Seen::filter(root,&|b|b.black.minus(s.board.black).count()<=black &&
            b.white.minus(s.board.white).count()<=white).expect("current board retained")
    }
    pub fn new(query:CaptureQuery,remaining:u16)->Self{Self::with_life(query,remaining,true)}
    /// Preserve the original DGP1 quotient mode's exact partition semantics.
    pub(crate) fn legacy(query:CaptureQuery,remaining:u16)->Self{Self::with_life(query,remaining,false)}
    fn with_life(query:CaptureQuery,remaining:u16,multi_life:bool)->Self{
        let relevant=Self::project(&query.state.history.orbit[0],&query.state,remaining);
        {
            let cut=Self::quick_value(&query.state,query.state.board,query.state.turn,query.state.passes,query.target,query.defender,remaining,multi_life);
            Self{query,remaining,relevant,cut,multi_life}
        }
    }
    /// Defending pass fixes its chain: each attacking placement consumes
    /// at most one liberty. An immediate capture must fill the sole liberty.
    /// Virtual successors need not append their board for the next placement
    /// check: the next legal placement necessarily differs from its input.
    fn quick_value(s:&Go,b:Board,turn:Color,passes:u8,t:usize,defender:Color,h:u16,multi_life:bool)->Option<i32>{
        if !b.stones(defender).has(t){return Some(1);}
        if passes>=2||h==0{return Some(0);}
        let attacker=defender.other();
        let group=component(s.n,b.stones(defender),t);
        let free=liberties(s.n,b,group);
        // Two sealed singleton eyes are permanent against attack-only
        // play. The owner can pass; a first fill of either eye is suicide.
        if free.points().filter(|&p|neighbors(s.n,p).all(|q|group.has(q))).take(2).count()==2{return Some(0);}
        let attacks=Self::turns(turn,h,attacker);
        if free.count()>attacks||attacks==0{return Some(0);}
        if turn==attacker{
            let mut legal=false;
            if free.count()==1{
                let p=free.first().expect("sole liberty");
                let mut next=b;next.stones_mut(attacker).add(p);
                let mut captured=Bits::default();
                for q in neighbors(s.n,p){
                    if b.stones(defender).has(q)&&!captured.has(q){
                        let group=component(s.n,b.stones(defender),q);
                        let mut l=liberties(s.n,b,group);l.remove(p);
                        if l.empty(){captured=captured.union(group);}
                    }
                }
                debug_assert!(captured.has(t));
                *next.stones_mut(defender)=b.stones(defender).minus(captured);
                legal=!s.history.contains(next);
            }
            if legal{return Some(1);}
            if attacks==1{return Some(0);}
        }
        if multi_life&&Go::life_on_board(s.n,b,t,defender){return Some(0);}
        None
    }
    // Recheck geometry from the native group cache and ordinary admission.
    fn audit_cut(&self)->Option<i32>{
        if let Some(v)=self.query.terminal(){return Some(v);}
        let s=&self.query.state;let h=self.remaining;
        if h==0{return Some(0);}
        let attacker=self.query.defender.other();
        let g=s.groups.at(self.query.target)?;
        if s.two_eye_certificate(self.query.target).is_some_and(|c|c.recheck(s)){return Some(0);}
        let attacks=Self::turns(s.turn,h,attacker);
        if g.free.count()>attacks||attacks==0{return Some(0);}
        if s.turn==attacker{
            let legal=g.free.count()==1&&g.free.first().is_some_and(|p|
                s.candidate(Move::Place(p)).is_ok_and(|(_,c)|c.has(self.query.target)));
            if legal{return Some(1);}
            if attacks==1{return Some(0);}
        }
        if self.multi_life&&Go::life_candidate(s.n,s.board,self.query.target,self.query.defender){
            let c=s.pass_alive(self.query.defender);
            if c.contains(self.query.target)&&c.recheck(s){return Some(0);}
        }
        None
    }
    pub fn history_counts(&self)->(usize,usize){
        (self.query.state.history.orbit[0].size(),self.relevant.size())
    }
    fn stabilizer(&self)->Vec<u8>{
        let s=&self.query.state;
        (0..8).filter(|&g|transform_point(s.n,self.query.target,g)==self.query.target &&
            transform_board(s.n,s.board,g)==s.board &&
            (g==0||if Arc::ptr_eq(&self.relevant,&s.history.orbit[0]){s.history.orbit[g as usize]==self.relevant}
                else{self.relevant.transformed(s.n,g)==self.relevant})).collect()
    }
    fn class(&self,m:Move,board:Board,stab:&[u8])->CaptureClass{
        let s=&self.query.state;
        let passes=match m{Move::Pass=>s.passes+1,Move::Place(_)=>0};
        if let Some(v)=Self::quick_value(s,board,s.turn.other(),passes,self.query.target,self.query.defender,self.remaining-1,self.multi_life){
            return CaptureClass::Final(v);
        }
        match m{
            Move::Pass=>CaptureClass::Orbit(s.n*s.n),
            Move::Place(p)=>CaptureClass::Orbit(stab.iter().map(|&g|transform_point(s.n,p,g)).min().expect("identity")),
        }
    }
    pub fn partition(&self)->Vec<CapturePartition>{
        if self.terminal().is_some(){return vec![];}
        let stab=self.stabilizer();
        let mut parts=std::collections::BTreeMap::<CaptureClass,Vec<Move>>::new();
        let s=&self.query.state;
        for m in (0..s.n*s.n).map(Move::Place).chain(std::iter::once(Move::Pass)){
            if let Ok((board,_))=s.candidate(m){parts.entry(self.class(m,board,&stab)).or_default().push(m);}
        }
        parts.into_values().map(|members|CapturePartition{representative:members[0],members}).collect()
    }
    /// Receiver audits every full action against its representative. It
    /// checks terminal outcomes by actual successor execution and orbit
    /// identity by a simultaneous transformed successor/history comparison.
    /// This is deliberately a slow proof receiver, not a search hot path.
    fn audit_partition(&self,parts:&[CapturePartition])->bool{
        let s=&self.query.state;
        if Self::project(&s.history.orbit[0],s,self.remaining)!=self.relevant{return false;}
        let moves=self.query.moves();let mut covered=Vec::new();
        let stab=self.stabilizer();
        for part in parts{
            if !moves.contains(&part.representative)||!part.members.contains(&part.representative){return false;}
            let rep=self.successor(&part.representative);
            for m in &part.members{
                if !moves.contains(m)||covered.contains(m){return false;}covered.push(*m);
                let child=self.successor(m);
                let b=&child.query.state;
                if Self::project(&b.history.orbit[0],b,child.remaining)!=child.relevant{return false;}
                if let (Some(a),Some(b))=(rep.audit_cut(),child.audit_cut()){
                    if a==b&&rep.cut==Some(a)&&child.cut==Some(b){continue;}
                }
                let a=&rep.query.state;let b=&child.query.state;
                let same=stab.iter().any(|&g|{
                    let mapped=match part.representative{Move::Pass=>Move::Pass,Move::Place(p)=>Move::Place(transform_point(a.n,p,g))};
                    mapped==*m&&a.turn==b.turn&&a.passes==b.passes&&a.komi2==b.komi2&&
                        transform_board(a.n,a.board,g)==b.board&&rep.relevant.transformed(a.n,g)==child.relevant
                });
                if !same{return false;}
            }
        }
        covered.len()==moves.len()
    }
    /// Verify proof nodes against complete full-action partitions. Each
    /// universal representative covers only independently audited members.
    pub fn verify(&self,value:i32,proof:&crate::dag::BinaryProof<Move>,budget:usize)->bool{
        use crate::dag::BinaryProof;
        fn walk(q:&CaptureQuotient,v:i32,p:&BinaryProof<Move>,left:&mut usize)->bool{
            let Some(n)=left.checked_sub(1)else{return false;};*left=n;
            let s=&q.query.state;
            if CaptureQuotient::project(&s.history.orbit[0],s,q.remaining)!=q.relevant{return false;}
            if let Some(x)=q.terminal(){return x==v&&q.audit_cut()==Some(x)&&matches!(p,BinaryProof::Leaf);}
            let parts=q.partition();
            if !q.audit_partition(&parts){return false;}
            match p{
                BinaryProof::Exists(m,child) if q.maximizing()==(v==1)=>
                    parts.iter().any(|a|a.representative==*m)&&walk(&q.successor(m),v,child,left),
                BinaryProof::All(es) if q.maximizing()!=(v==1)=>
                    es.len()==parts.len()&&parts.iter().all(|a|{
                        let mut found=es.iter().filter(|(m,_)|*m==a.representative);
                        let Some((_,child))=found.next()else{return false;};
                        found.next().is_none()&&walk(&q.successor(&a.representative),v,child,left)
                    }),
                _=>false
            }
        }
        let mut left=budget;(0..=1).contains(&value)&&walk(self,value,proof,&mut left)
    }
}
impl Game for CaptureQuotient{
    type Move=Move;
    fn score_limit(&self)->i32{1}
    fn score_range(&self)->crate::Interval{crate::Interval::BINARY}
    fn maximizing(&self)->bool{self.query.maximizing()}
    fn terminal(&self)->Option<i32>{self.cut}
    fn evaluate(&self)->i32{0}
    fn moves(&self)->Vec<Move>{self.partition().into_iter().map(|p|p.representative).collect()}
    fn successor(&self,m:&Move)->Self{assert!(self.remaining>0);
        let query=self.query.successor(m);let remaining=self.remaining-1;let multi_life=self.multi_life;
        let root=match m{Move::Pass=>self.relevant.clone(),Move::Place(_)=>Seen::insert(&self.relevant,query.state.board)};
        let relevant=Self::project(&root,&query.state,remaining);
        {
            let cut=Self::quick_value(&query.state,query.state.board,query.state.turn,query.state.passes,query.target,query.defender,remaining,multi_life);
            Self{query,remaining,relevant,cut,multi_life}
        }}
}
impl crate::dag::DagGame for CaptureQuotient{
    type Key=(GoKey,usize,Color,u16,bool);
    fn query_horizon(&self)->Option<u16>{Some(self.remaining)}
    fn action_key(&self)->Self::Key{
        let mut key=self.query.state.oriented_key();key.seen=self.relevant.clone();
        (key,self.query.target,self.query.defender,self.remaining,self.multi_life)
    }
    fn allocations(&self)->Vec<crate::resources::Allocation>{
        let mut out=self.query.state.allocations();let mut seen:std::collections::HashSet<_>=out.iter().map(|a|a.address).collect();
        fn add(t:&Seen,out:&mut Vec<Allocation>,seen:&mut std::collections::HashSet<usize>){
            let a=t.allocation();if !seen.insert(a.address){return;}out.push(a);
            if let Seen::Fork{zero,one,..}=t{add(zero,out,seen);add(one,out,seen);}
        }
        add(&self.relevant,&mut out,&mut seen);out
    }
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{
        let mut out=self.query.state.resource_roots();out.push(self.relevant.as_ref());out
    }
    fn acquisition_priorities(&self,moves:&[Move])->Vec<i32>{crate::dag::DagGame::acquisition_priorities(&self.query,moves)}
}

/// One-sided region contraction. Restrict ONLY the selected player's
/// alternatives; pass and the other player's full legal inventory remain.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub enum RestrictedSide{Attacker,Defender}
#[derive(Clone,Debug)]
struct RestrictedCapture{query:CaptureQuery,region:Bits,side:RestrictedSide}
impl Game for RestrictedCapture{
    type Move=Move;
    fn score_limit(&self)->i32{1}
    fn score_range(&self)->crate::Interval{crate::Interval::BINARY}
    fn maximizing(&self)->bool{self.query.maximizing()}
    fn terminal(&self)->Option<i32>{self.query.terminal()}
    fn evaluate(&self)->i32{self.query.evaluate()}
    fn moves(&self)->Vec<Move>{
        let restrict=self.query.maximizing()==(self.side==RestrictedSide::Attacker);
        self.query.moves().into_iter().filter(|m|!restrict||match m{Move::Pass=>true,Move::Place(p)=>self.region.has(*p)}).collect()
    }
    fn successor(&self,m:&Move)->Self{Self{query:self.query.successor(m),region:self.region,side:self.side}}
}
impl crate::dag::DagGame for RestrictedCapture{
    type Key=(GoKey,usize,Color,Bits,RestrictedSide);
    fn action_key(&self)->Self::Key{(self.query.state.oriented_key(),self.query.target,self.query.defender,self.region,self.side)}
    fn allocations(&self)->Vec<Allocation>{self.query.state.allocations()}
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{self.query.state.resource_roots()}
    fn acquisition_priorities(&self,moves:&[Move])->Vec<i32>{crate::dag::DagGame::acquisition_priorities(&self.query,moves)}
}
#[derive(Clone,Debug)]
pub struct EnvelopeRound{
    pub region:usize,pub restricted:RestrictedSide,pub bounds:crate::Interval,
    pub steps:u64,pub generated:u64,pub materialized:u64,pub stop:crate::dag::Stop,
}
#[derive(Clone,Debug)]
pub struct CaptureEnvelope{
    pub bounds:crate::Interval,pub steps:u64,pub rounds:Vec<EnvelopeRound>,
    pub verified:bool,
}
impl CaptureQuery{
    fn region_hierarchy(&self)->Vec<Bits>{
        let s=&self.state;let mut region=Bits::default();region.add(self.target);
        let mut whole=Bits::default();for p in 0..s.n*s.n{whole.add(p);}
        let mut out=Vec::new();
        loop{
            // First close over the incident group supports and rims, then
            // dilate one graph layer. No independence is inferred.
            for g in &s.groups.items{if g.stones.union(g.rim).intersects(region){region=region.union(g.stones).union(g.rim);}}
            if out.last()!=Some(&region){out.push(region);}
            if region==whole{break;}
            region=region.union(boundary(s.n,region));
        }
        out
    }
    /// Budget is total acquired DAG steps across both directions/regions.
    /// Each round uses one resident DAG; earlier sound endpoints are
    /// retained, not discarded. A concrete favorable proof is replayed
    /// against the unrestricted game, not the restricted move inventory.
    pub fn envelope(&self,depth:u16,budget:u64,limits:crate::dag::Limits,
        resources:crate::dag::ResourceConfig,scratch:usize,proof_budget:usize)->Result<CaptureEnvelope,String>{
        use crate::{Interval,dag::Dag};
        let hierarchy=self.region_hierarchy();
        let mut lower=0;let mut upper=1;let mut spent=0;let mut rounds=Vec::new();let mut verified=false;
        if let Some(v)=self.terminal().or_else(||(depth==0).then_some(0)){
            return Ok(CaptureEnvelope{bounds:Interval::exact(v),steps:0,rounds,verified:self.verify(depth,v,&crate::dag::BinaryProof::Leaf,proof_budget)});
        }
        'regions:for (i,&region) in hierarchy.iter().enumerate(){
            let whole=i+1==hierarchy.len();
            for side in [RestrictedSide::Attacker,RestrictedSide::Defender]{
                if spent>=budget{break 'regions;}
                let remaining=budget-spent;
                let directions=2*(hierarchy.len()-i);
                let share=if whole{remaining}else{(remaining/directions as u64).max(1).min(remaining)};
                let state=RestrictedCapture{query:self.clone(),region,side};
                let mut d=Dag::with_resources(state,depth,limits,resources)?;
                d.configure_scratch(scratch);d.enable_geometry_order();let stop=d.refine(share);
                let b=d.bounds();spent+=d.meter().steps;
                rounds.push(EnvelopeRound{region:region.count() as usize,restricted:side,bounds:b,
                    steps:d.meter().steps,generated:d.meter().generated,materialized:d.meter().materialized,stop});
                if whole||side==RestrictedSide::Attacker{lower=lower.max(b.lower());}
                if whole||side==RestrictedSide::Defender{upper=upper.min(b.upper());}
                if lower>upper{return Err("regional envelope contradiction".into());}
                if lower==upper{
                    let favorable=whole||(side==RestrictedSide::Attacker&&lower==1)||(side==RestrictedSide::Defender&&upper==0);
                    if favorable{
                        if let Some((v,p))=d.binary_proof(proof_budget){
                            if v!=lower||!self.verify(depth,v,&p,proof_budget){return Err("regional proof failed full replay".into());}
                            verified=true;
                        }
                    }
                    break 'regions;
                }
                if whole{break 'regions;}
            }
        }
        Ok(CaptureEnvelope{bounds:if lower==upper{Interval::exact(lower)}else{Interval::BINARY},
            steps:spent,rounds,verified})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn fixture(n:usize,black:&[usize],white:&[usize],turn:Color)->Go{
        let mut s=Go::new(n,0).unwrap();
        for &p in black{s.board.black.add(p);}
        for &p in white{s.board.white.add(p);}
        s.turn=turn;s.history=Arc::new(History::initial(n,s.board));s.groups=Arc::new(Groups::default().refresh(n,s.board,Bits::default()));s
    }
    #[test] fn capture_and_reopen(){
        let mut s=fixture(3,&[1,3,5],&[4],Color::Black);
        let old=s.clone();assert_eq!(s.group_liberties(4),Some(1));
        let r=s.play(Move::Place(7)).unwrap();assert_eq!(s.at(4),None);
        assert_eq!(s.group_liberties(7),Some(3));s.reopen(r).unwrap();
        assert_eq!(s.board,old.board);assert_eq!(s.turn,old.turn);
        assert!(Arc::ptr_eq(&s.history,&old.history));
    }
    #[test] fn ko_and_pass_exemption(){
        let mut s=fixture(5,&[7,11,17],&[12,8,14,18],Color::Black);
        let r=s.play(Move::Place(13)).unwrap();
        assert_eq!(s.at(12),None);assert_eq!(s.group_liberties(13),Some(1));
        assert_eq!(s.play(Move::Place(12)).unwrap_err(),Error::Repetition);
        let p=s.play(Move::Pass).unwrap();let q=s.play(Move::Pass).unwrap();
        assert!(s.terminal().is_some());assert!(s.moves().is_empty());
        s.reopen(q).unwrap();s.reopen(p).unwrap();s.reopen(r).unwrap();
        assert_eq!(s.at(12),Some(Color::White));
    }
    #[test] fn suicide_is_atomic(){
        let mut s=fixture(3,&[1,3,5,7],&[],Color::White);let old=s.clone();
        assert_eq!(s.play(Move::Place(4)).unwrap_err(),Error::Suicide);
        assert_eq!(s.board,old.board);assert_eq!(s.turn,old.turn);
        assert!(Arc::ptr_eq(&s.history,&old.history));
    }
    #[test] fn scoring_and_edges(){
        let s=fixture(3,&[1,3,5,7],&[],Color::Black);assert_eq!(s.area_score2(),18);
        let t=fixture(3,&[0],&[8],Color::Black);assert_eq!(t.area_score2(),0);
        assert_eq!(neighbors(3,2).collect::<Vec<_>>(),vec![1,5]);
        assert_eq!(Go::new(19,15).unwrap().moves().len(),362);
    }
    #[test] fn foreign_receipt_refused(){
        let mut a=Go::new(3,0).unwrap();let mut b=Go::new(3,0).unwrap();
        let r=a.play(Move::Place(0)).unwrap();b.play(Move::Place(0)).unwrap();
        assert_eq!(b.reopen(r),Err(Error::WrongReceipt));
    }
    #[test] fn reachable_history_collision(){
        let mut a=Go::new(2,0).unwrap();let mut b=Go::new(2,0).unwrap();
        for m in [Move::Pass,Move::Place(1)]{a.play(m).unwrap();}
        for m in [Move::Place(0),Move::Place(1),Move::Place(2),Move::Pass,Move::Place(3),Move::Place(1)]{b.play(m).unwrap();}
        assert_eq!(a.board,b.board);assert_eq!(a.turn,b.turn);assert_eq!(a.passes,b.passes);
        assert_ne!(a.canonical_key(),b.canonical_key());
        assert!(a.play(Move::Place(0)).is_ok());
        assert_eq!(b.play(Move::Place(0)).unwrap_err(),Error::Repetition);
    }
    #[test] fn symmetry_transports_all_history(){
        let mut a=Go::new(5,13).unwrap();let mut b=a.clone();
        for p in [0,7,1,8,12]{
            a.play(Move::Place(p)).unwrap();
            b.play(Move::Place(transform_point(5,p,5))).unwrap();
            assert_eq!(a.canonical_key(),b.canonical_key());
            assert_eq!(a.area_score2(),b.area_score2());
        }
        let mut bm:Vec<_>=b.moves().iter().filter_map(|m|if let Move::Place(p)=m{Some(*p)}else{None}).collect();
        let mut am:Vec<_>=a.moves().iter().filter_map(|m|if let Move::Place(p)=m{Some(transform_point(5,*p,5))}else{None}).collect();
        bm.sort_unstable();am.sort_unstable();assert_eq!(am,bm);
    }
    #[test] fn incremental_group_oracle(){
        fn walk(s:&mut Go,d:u8){
            let full=Groups::default().refresh(s.n,s.board,Bits::default());
            assert_eq!(*s.groups,full);
            for p in 0..s.n*s.n{
                let oracle=s.at(p).map(|c|liberties(s.n,s.board,component(s.n,s.board.stones(c),p)).count());
                assert_eq!(s.group_liberties(p),oracle);
            }
            if d==0{return;}
            for m in s.moves(){let old=s.groups.clone();let r=s.play(m).unwrap();walk(s,d-1);
                s.reopen(r).unwrap();assert!(Arc::ptr_eq(&s.groups,&old));}
        }
        walk(&mut Go::new(2,0).unwrap(),7);
    }
    #[test] fn two_eye_boundary_certificate(){
        let mut s=fixture(5,&[0,1,2,3,4,5,7,9,10,11,12,13,14],&[],Color::White);
        let cert=s.two_eye_certificate(0).unwrap();
        assert_eq!(cert.eyes(),[6,8]);assert!(cert.recheck(&s));
        for eye in cert.eyes(){assert_eq!(s.play(Move::Place(eye)).unwrap_err(),Error::Suicide);}
        s.play(Move::Place(24)).unwrap();assert!(cert.recheck(&s));
        s.play(Move::Place(6)).unwrap();assert!(!cert.recheck(&s));
    }
    #[test] fn incremental_orbit_matches_replay(){
        let mut s=Go::new(3,1).unwrap();let mut raw=vec![s.board];
        for m in [Move::Place(0),Move::Place(4),Move::Pass,Move::Place(8),Move::Place(1)]{
            let old=s.history.clone();let r=s.play(m).unwrap();
            if matches!(m,Move::Place(_)){raw.push(s.board);}
            for sym in 0..8{
                let mut expected:Vec<_>=raw.iter().map(|&b|transform_board(s.n,b,sym)).collect();
                expected.sort_unstable();expected.dedup();
                let mut actual=Vec::new();s.history.orbit[sym as usize].collect(&mut actual);
                actual.sort_unstable();assert_eq!(actual,expected);
            }
            s.reopen(r).unwrap();assert!(Arc::ptr_eq(&s.history,&old));s.play(m).unwrap();
        }
    }
    #[test] fn pass_alive_counts_regions_not_points(){
        let black:Vec<_>=(0..49).filter(|p|![8,9,11,12].contains(p)).collect();
        let s=fixture(7,&black,&[],Color::White);
        let life=s.pass_alive(Color::Black);
        assert_eq!(life.stones(),black);assert_eq!(life.regions(),vec![vec![8,9],vec![11,12]]);
        assert!(life.recheck(&s));assert!(s.pass_alive(Color::White).stones().is_empty());
        assert!(s.two_eye_certificate(0).is_none());
        let black:Vec<_>=(0..49).filter(|p|![8,9].contains(p)).collect();
        let t=fixture(7,&black,&[],Color::White);
        assert!(t.pass_alive(Color::Black).stones().is_empty());
        assert!(!life.recheck(&t));
    }
    #[test] fn pass_alive_region_boundary_cascade(){
        // Chain at 13 has too few vital regions; its removal invalidates
        // a shared region, and the larger chain is removed on the next round.
        let s=fixture(4,&[1,2,3,5,7,10,11,13,15],&[0,8],Color::White);
        assert!(s.pass_alive(Color::Black).stones().is_empty());
    }
    #[test] fn seen_trie_is_order_independent_and_exact(){
        let mut boards=Vec::new();
        for i in 0..16{let mut b=Board::default();
            for p in 0..4{if i&(1<<p)!=0{b.black.add(p);}}
            boards.push(b);}
        let mut a=Arc::new(Seen::Leaf(boards[0]));
        for &b in &boards[1..]{a=Seen::insert(&a,b);}
        let mut b=Arc::new(Seen::Leaf(boards[15]));
        for &x in boards[..15].iter().rev(){b=Seen::insert(&b,x);}
        assert_eq!(a,b);
        for &x in &boards{assert!(a.contains(x));assert!(Arc::ptr_eq(&a,&Seen::insert(&a,x)));}
        let mut absent=Board::default();absent.white.add(0);assert!(!a.contains(absent));
        let next=Seen::insert(&a,absent);assert!(next.contains(absent));assert!(!a.contains(absent));
    }
    #[test] fn local_geometry_reuse_rechecks_global_history(){
        let mut a=Go::new(2,0).unwrap();let mut b=Go::new(2,0).unwrap();
        for m in [Move::Pass,Move::Place(1)]{a.play(m).unwrap();}
        for m in [Move::Place(0),Move::Place(1),Move::Place(2),Move::Pass,Move::Place(3),Move::Place(1)]{b.play(m).unwrap();}
        let local=a.regional_move(0).unwrap();
        assert_eq!(local.admit(&a),Ok(()));assert_eq!(local.admit(&b),Err(Error::Repetition));
        let x=fixture(5,&[1,5,7],&[6],Color::Black);
        let y=fixture(5,&[1,5,7],&[6,24],Color::Black);
        let local=x.regional_move(11).unwrap();assert_eq!(local.captures(),vec![6]);
        assert!(!local.dependencies().contains(&24));assert_eq!(local.admit(&y),Ok(()));
        let z=fixture(5,&[1,5,7],&[6,11],Color::Black);
        assert_eq!(local.admit(&z),Err(Error::StaleRegion));
    }
    #[test] fn regional_line_replays_on_remote_exterior_and_refuses_history(){
        let x=fixture(5,&[1,5,7],&[6],Color::Black);
        let y=fixture(5,&[1,5,7],&[6,24],Color::Black);
        let ms=[Move::Place(11),Move::Pass,Move::Place(6)];
        let line=RegionalLine::record(&x,&ms).unwrap();
        assert!(!line.dependencies().contains(&24));
        let got=line.replay(&y).unwrap();let mut want=y.clone();
        for m in ms{want.play(m).unwrap();}
        assert_eq!(got.oriented_key(),want.oriented_key());
        let mut a=Go::new(2,0).unwrap();let mut b=Go::new(2,0).unwrap();
        for m in [Move::Pass,Move::Place(1)]{a.play(m).unwrap();}
        for m in [Move::Place(0),Move::Place(1),Move::Place(2),Move::Pass,Move::Place(3),Move::Place(1)]{b.play(m).unwrap();}
        let line=RegionalLine::record(&a,&[Move::Place(0)]).unwrap();
        let before=b.oriented_key();assert!(matches!(line.replay(&b),Err((0,Error::Repetition))));
        assert_eq!(b.oriented_key(),before);
    }
    #[test] fn hot_cache_matches_uncached_geometry(){
        fn walk(s:&Go,d:u8){
            for p in 0..s.n*s.n{
                let oracle=s.placement_geometry(p).and_then(|(b,c)|if s.passes>=2{Err(Error::Terminal)}else if s.history.contains(b){Err(Error::Repetition)}else{Ok((b,c))});
                if s.passes<2{assert_eq!(s.candidate(Move::Place(p)),oracle);}
            }
            if d>0{for m in s.moves(){walk(&s.successor(&m),d-1);}}
        }
        let s=Go::new(2,0).unwrap();walk(&s,5);assert!(s.regional_stats().hits>0);
    }
    #[test] fn influence_is_bounded_and_d4_equivariant(){
        let a=fixture(5,&[0,6,11],&[3,8,22],Color::Black);
        let b=fixture(5,&[0,6,11].map(|p|transform_point(5,p,5)),&[3,8,22].map(|p|transform_point(5,p,5)),Color::Black);
        for rounds in 0..=16{let u=a.influence(rounds);let v=b.influence(rounds);
            for p in 0..25{assert!((-256..=256).contains(&u[p]));assert_eq!(u[p],v[transform_point(5,p,5)]);}
        }
        let swapped=fixture(5,&[3,8,22],&[0,6,11],Color::White);
        assert_eq!(a.influence(4),swapped.influence(4).into_iter().map(|x|-x).collect::<Vec<_>>());
    }
    #[test] fn capture_query_certificate_covers_remote_and_pass(){
        use crate::dag::{Dag,BinaryProof};
        // White is on one liberty; Black can force immediate capture.
        let s=fixture(3,&[1,3,5],&[4],Color::Black);
        let q=CaptureQuery::new(s,4).unwrap();
        let mut d=Dag::new(q.clone(),1);assert!(d.enable_geometry_order());d.refine(10000);
        let (v,p)=d.binary_proof(100).unwrap();assert_eq!(v,1);assert!(q.verify(1,v,&p,100));
        assert!(!q.verify(1,v,&BinaryProof::Leaf,100));
        // At a defender root, proving survival is existential; at an
        // attacker root, failure to capture is universal.
        let s=fixture(3,&[0],&[8],Color::Black);
        let q=CaptureQuery::new(s,8).unwrap();
        let mut d=Dag::new(q.clone(),1);d.refine(10000);
        let (v,p)=d.binary_proof(100).unwrap();assert_eq!(v,0);assert!(q.verify(1,v,&p,100));
        let BinaryProof::All(mut es)=p else{panic!("universal proof required");};
        assert!(es.iter().any(|(m,_)|*m==Move::Pass));es.pop();
        assert!(!q.verify(1,v,&BinaryProof::All(es),100));
        assert!(d.binary_proof(0).is_none());
    }
    #[test] fn capture_quotient_covers_every_full_action(){
        use crate::dag::{Dag,BinaryProof};
        let q=CaptureQuery::new(fixture(5,&[12],&[],Color::White),12).unwrap();
        let x=CaptureQuotient::new(q.clone(),1);
        assert_eq!(x.terminal(),Some(0));assert!(x.partition().is_empty());
        let mut d=Dag::new(x.clone(),1);d.refine(10000);
        let (v,p)=d.binary_proof(100).unwrap();assert_eq!(v,0);assert!(x.verify(v,&p,100));
        assert!(!x.verify(v,&BinaryProof::All(vec![]),100));
        let y=CaptureQuotient::new(q,9);let parts=y.partition();
        assert!(parts.len()<y.query.moves().len());assert!(y.audit_partition(&parts));
        let mut broken=parts.clone();broken[0].members.pop();assert!(!y.audit_partition(&broken));
    }
    #[test] fn remote_placement_is_not_a_pass(){
        let mut s=Go::new(3,0).unwrap();
        s.play(Move::Place(0)).unwrap();s.play(Move::Pass).unwrap();
        let q=CaptureQuery::new(s,0).unwrap();
        let x=CaptureQuotient::new(q,3);
        assert_eq!(x.successor(&Move::Pass).terminal(),Some(0));
        assert_eq!(x.successor(&Move::Place(8)).query.terminal(),None);
        // Equal bounded values need not imply equal physical transitions.
    }
    #[test] fn quotient_horizon_and_binary_range_are_admitted(){
        use crate::dag::{Dag,Limits};
        let q=CaptureQuery::new(fixture(3,&[0],&[8],Color::Black),8).unwrap();
        let x=CaptureQuotient::new(q,3);
        assert!(Dag::with_limits(x.clone(),2,Limits::default()).is_err());
        let mut d=Dag::with_limits(x.clone(),3,Limits::default()).unwrap();
        assert_eq!(d.bounds(),crate::Interval::BINARY);
        assert!(d.reroot(x,4).is_err());assert_eq!(d.bounds(),crate::Interval::BINARY);
    }
    #[test] fn projected_history_is_incremental_and_reopens_by_horizon(){
        use crate::dag::DagGame;
        fn walk(s:&Go,d:u8){
            for p in 0..s.n*s.n{if let Some(q)=CaptureQuery::new(s.clone(),p){
                for h in 0..=3{
                    let x=CaptureQuotient::new(q.clone(),h);
                    let (full,retained)=x.history_counts();assert!(retained<=full);
                    if h==0||x.terminal().is_some(){continue;}
                    for m in x.query.moves(){
                        let y=x.successor(&m);let fresh=CaptureQuotient::new(y.query.clone(),h-1);
                        assert_eq!(y.action_key(),fresh.action_key());
                    }
                }
            }}
            if d>0{for m in s.moves(){walk(&s.successor(&m),d-1);}}
        }
        walk(&Go::new(2,0).unwrap(),4);
    }
    #[test] fn capture_quotient_matches_full_reachable_small(){
        fn walk(s:&Go,d:u8){
            for p in 0..s.n*s.n{
                if let Some(q)=CaptureQuery::new(s.clone(),p){
                    for h in 1..=4{let x=CaptureQuotient::new(q.clone(),h);
                        let want=crate::analyze(&q,h,10000).bounds;
                        let got=crate::analyze(&x,h,10000).bounds;
                        assert_eq!(want,got);if x.terminal().is_none(){assert!(x.audit_partition(&x.partition()));}
                    }
                }
            }
            if d>0{for m in s.moves(){walk(&s.successor(&m),d-1);}}
        }
        walk(&Go::new(2,0).unwrap(),4);
    }
    #[test] fn bidirectional_region_envelope_replays_on_full_game(){
        let q=CaptureQuery::new(fixture(5,&[7,11,13],&[12],Color::Black),12).unwrap();
        let report=q.envelope(3,10000,crate::dag::Limits::default(),crate::dag::ResourceConfig::default(),0,10000).unwrap();
        assert_eq!(report.bounds,crate::Interval::exact(1));assert!(report.verified);
        assert!(report.steps<=10000);assert!(report.rounds[0].region<25);
        let q=CaptureQuery::new(fixture(3,&[0],&[8],Color::Black),8).unwrap();
        let report=q.envelope(1,10000,crate::dag::Limits::default(),crate::dag::ResourceConfig::default(),0,10000).unwrap();
        assert_eq!(report.bounds,crate::Interval::exact(0));assert!(report.verified);
    }
    #[test] fn direct_pass_alive_certificate_refuses_missing_vital_region(){
        let s=fixture(5,&[0,1,2,3,4,5,7,9,10,11,12,13,14],&[],Color::White);
        let cert=s.pass_alive(Color::Black);
        assert!(cert.contains(7));assert!(cert.recheck(&s));
        let mut bad=cert.clone();bad.regions.pop();
        // Remove ALL but one region (large outside region is not vital).
        bad.regions.truncate(1);assert!(!bad.recheck(&s));
        let mut bad=cert.clone();bad.stones.remove(7);assert!(!bad.recheck(&s));
        let q=CaptureQuery::new(s,7).unwrap();
        let quotient=CaptureQuotient::new(q,12);
        assert_eq!(quotient.terminal(),Some(0));
        assert!(quotient.verify(0,&crate::dag::BinaryProof::Leaf,1));
    }
    #[test] fn retained_frontier_weld(){
        let s=Go::new(2,1).unwrap();let exact=crate::analyze(&s,3,10000);
        let mut f=crate::frontier::Frontier::new(s,3);f.refine(10000);
        assert!(exact.bounds.is_exact());assert_eq!(f.bounds(),exact.bounds);
        assert!(f.certified().is_some());
    }
}
