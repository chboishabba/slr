//! Exact finite Walsh observations on the 8x8 board, not an FFT
//! approximation or a trained evaluator. Use selected characters only;
//! the complete structural history remains the search identity.
use crate::{Game,LIMIT,history::{HistoryChess,SearchKey,Action},
    dag::DagGame,resource_graph::ResourceNode,resources::Allocation};
const MATERIAL:[i32;6]=[100,320,330,500,900,0];
const CENTRE:[i32;6]=[1,4,3,1,1,0];
fn chi(mask:usize,x:usize)->i32{if (mask&x).count_ones()%2==0{1}else{-1}}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Geometry{pub material:i32,pub moments:[i32;5],pub pawn_advance:i32}
impl Geometry{
    fn change(&mut self,i:usize,p:u8,delta:i32){
        if p==0{return;}
        let black=p>6;let sign=if black{-delta}else{delta};let k=((p-1)%6)as usize;
        let x=i%8;let y=i/8;
        self.material+=sign*MATERIAL[k];
        let w=sign*CENTRE[k];
        for (j,c) in [1,chi(6,x),chi(5,x),chi(6,y),chi(5,y)].into_iter().enumerate(){self.moments[j]+=w*c;}
        if k==0{self.pawn_advance+=sign*(if black{7-y}else{y})as i32;}
    }
    pub fn dense(board:&[u8;64])->Self{
        let mut g=Self::default();for (i,&p) in board.iter().enumerate(){g.change(i,p,1);}g
    }
    pub fn transport(&mut self,old:&[u8;64],new:&[u8;64])->u32{
        let mut changed=0;
        for i in 0..64{if old[i]!=new[i]{self.change(i,old[i],-1);self.change(i,new[i],1);changed+=1;}}
        changed
    }
    pub fn value(self)->i32{
        let [mass,x6,x5,y6,y5]=self.moments;
        // 2 min(x,7-x)=3-2 chi_6(x)-chi_5(x). Both axes
        // are symmetric under rank reflection. Pawn advance is oriented.
        self.material+6*mass-2*x6-x5-2*y6-y5+2*self.pawn_advance
    }
}
fn placement(s:&HistoryChess)->[u8;64]{s.current().0[..64].try_into().expect("board payload")}
#[derive(Clone)]
pub struct GeometryChess{state:HistoryChess,board:[u8;64],geometry:Geometry}
impl GeometryChess{
    pub fn new(state:HistoryChess)->Self{
        let board=placement(&state);let geometry=Geometry::dense(&board);Self{state,board,geometry}
    }
    pub fn state(&self)->&HistoryChess{&self.state}
    pub fn geometry(&self)->Geometry{self.geometry}
}
impl Game for GeometryChess{
    type Move=Action;
    fn score_limit(&self)->i32{LIMIT}
    fn maximizing(&self)->bool{self.state.maximizing()}
    fn terminal(&self)->Option<i32>{self.state.terminal()}
    fn evaluate(&self)->i32{let v=self.geometry.value();assert!(v.abs()<LIMIT);v}
    fn moves(&self)->Vec<Action>{self.state.moves()}
    fn successor(&self,m:&Action)->Self{
        let state=self.state.successor(m);let board=placement(&state);
        let mut geometry=self.geometry;geometry.transport(&self.board,&board);
        debug_assert_eq!(geometry,Geometry::dense(&board));Self{state,board,geometry}
    }
}
impl DagGame for GeometryChess{
    type Key=SearchKey;
    fn action_key(&self)->SearchKey{self.state.search_key()}
    fn allocations(&self)->Vec<Allocation>{self.state.allocations()}
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{self.state.resource_roots()}
    fn local_payload(&self)->usize{self.state.replay_payload()}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_selected_character_formula_and_antipode(){
        for x in 0..8{assert_eq!(2*x.min(7-x) as i32,3-2*chi(6,x)-chi(5,x));}
        let mut seed=369u64;
        for _ in 0..1024{
            let mut b=[0;64];
            for p in &mut b{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);*p=(seed%13)as u8;}
            let dense:i32=b.iter().enumerate().map(|(i,&p)|{
                if p==0{return 0;}let k=((p-1)%6)as usize;
                let x=i%8;let y=i/8;let sign=if p>6{-1}else{1};
                sign*(MATERIAL[k]+2*CENTRE[k]*(x.min(7-x)+y.min(7-y))as i32+
                    if k==0{2*(if p>6{7-y}else{y})as i32}else{0})
            }).sum();
            assert_eq!(Geometry::dense(&b).value(),dense);
            let a=std::array::from_fn(|i|match b[63-i]{0=>0,p if p<=6=>p+6,p=>p-6});
            assert_eq!(Geometry::dense(&a).value(),-dense);
        }
    }
    #[test]fn special_move_transport(){
        for (fen,uci) in [
            ("4k3/8/8/8/8/8/8/4K2R w K - 7 10","e1g1"),
            ("k7/8/8/3pP3/8/8/8/4K3 w - d6 0 1","e5d6"),
            ("4k3/P7/8/8/8/8/8/4K3 w - - 0 1","a7a8n")]{
            let s=GeometryChess::new(HistoryChess::from_fen(fen).unwrap());
            let m=s.moves().into_iter().find(|m|matches!(m,Action::Move(x) if x.to_string()==uci)).unwrap();
            let b=s.successor(&m);assert_eq!(b.geometry,Geometry::dense(&b.board));
        }
    }
}
