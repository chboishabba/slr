//! GTP v2 command subset and strict, linear SGF FF[4] interchange.
//! Selected rules are positional superko, area, no suicide, alternating
//! moves, pass exempt, two-pass end. Unsupported rules/setup/variations
//! are refused rather than silently changing the game.
//! Prior art: GTP v2 (Gunnar Farneback); SGF FF[4], red-bean.com/sgf/go.html.
use crate::{Game,dag::{Limits,ResourceConfig},go::{Color,Move},go_runtime::{GoRuntime,GoAction}};
use std::io::{self,BufRead,Read,Write};
const COLS:&[u8]=b"ABCDEFGHJKLMNOPQRST";
const MAX_LOG:usize=16384;
const MAX_SGF:usize=1048576;
const RULE:&str="DASHI-PSK-AREA";
const COMMANDS:&[&str]=&["protocol_version","name","version","known_command","list_commands","quit",
    "boardsize","clear_board","komi","play","genmove","undo","showboard","final_score","loadsgf","dashi_sgf"];
fn color(s:&str)->Result<Color,String>{match s.to_ascii_lowercase().as_str(){
    "b"|"black"=>Ok(Color::Black),"w"|"white"=>Ok(Color::White),_=>Err("invalid colour".into())}}
pub fn parse_vertex(n:usize,s:&str)->Result<Move,String>{
    if !(2..=19).contains(&n){return Err("invalid size".into());}
    if s.eq_ignore_ascii_case("pass"){return Ok(Move::Pass);}
    let b=s.as_bytes();let Some(&x)=b.first()else{return Err("missing vertex".into());};
    let col=COLS.iter().position(|&c|c==x.to_ascii_uppercase()).ok_or("invalid column")?;
    let row=s.get(1..).ok_or("invalid vertex")?.parse::<usize>().map_err(|_|"invalid row")?;
    if col>=n||row==0||row>n{return Err("vertex outside board".into());}
    Ok(Move::Place((n-row)*n+col))
}
pub fn vertex(n:usize,m:Move)->String{match m{Move::Pass=>"pass".into(),Move::Place(p)=>format!("{}{}",COLS[p%n]as char,n-p/n)}}
fn komi(s:&str)->Result<i32,String>{
    let k=s.parse::<f64>().map_err(|_|"invalid komi")?*2.0;
    if !k.is_finite()||k.fract()!=0.0||!(-100.0..=100.0).contains(&k){return Err("komi must be a half point in -50..50".into());}
    Ok(k as i32)
}
fn half(x:i32)->String{format!("{}{}{}",if x<0{"-"}else{""},x.abs()/2,if x%2!=0{".5"}else{""})}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SgfLine{pub size:usize,pub komi2:i32,pub moves:Vec<Move>}
impl SgfLine{
    pub fn encode(&self)->String{
        let mut out=format!("(;FF[4]GM[1]SZ[{}]KM[{}]RU[{}]",self.size,half(self.komi2),RULE);
        for (i,m) in self.moves.iter().enumerate(){
            out.push(';');out.push(if i%2==0{'B'}else{'W'});out.push('[');
            if let Move::Place(p)=*m{out.push((b'a'+(p%self.size)as u8)as char);out.push((b'a'+(p/self.size)as u8)as char);}
            out.push(']');
        }
        out.push(')');out
    }
    pub fn decode(s:&str)->Result<Self,String>{
        struct Parser<'a>{s:&'a [u8],i:usize}
        impl Parser<'_>{
            fn ws(&mut self){while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace){self.i+=1;}}
            fn peek(&mut self)->Option<u8>{self.ws();self.s.get(self.i).copied()}
            fn take(&mut self,c:u8)->Result<(),String>{if self.peek()!=Some(c){return Err("invalid linear SGF syntax".into());}self.i+=1;Ok(())}
            fn property(&mut self)->Result<(String,String),String>{
                self.ws();let start=self.i;
                while self.s.get(self.i).is_some_and(u8::is_ascii_uppercase){self.i+=1;}
                if self.i==start{return Err("invalid SGF property".into());}
                let key=String::from_utf8(self.s[start..self.i].to_vec()).map_err(|_|"invalid SGF key")?;
                self.take(b'[')?;let mut value=Vec::new();
                loop{let b=*self.s.get(self.i).ok_or("unterminated SGF value")?;self.i+=1;
                    if b==b']'{break;}
                    if b==92{let e=*self.s.get(self.i).ok_or("unterminated SGF escape")?;self.i+=1;
                        if e==b'\r'{if self.s.get(self.i)==Some(&b'\n'){self.i+=1;}}
                        else if e!=b'\n'{value.push(e);}
                    }else{value.push(b);}
                }
                if self.peek()==Some(b'['){return Err("multi-value SGF properties unsupported".into());}
                Ok((key,String::from_utf8(value).map_err(|_|"invalid SGF text")?))
            }
            fn node(&mut self)->Result<Vec<(String,String)>,String>{
                self.take(b';')?;let mut out=Vec::new();
                while self.peek().is_some_and(|b|b.is_ascii_uppercase()){
                    let p=self.property()?;if out.iter().any(|(k,_)|k==&p.0){return Err("duplicate SGF property".into());}out.push(p);
                }
                Ok(out)
            }
        }
        if s.len()>MAX_SGF{return Err("SGF size limit".into());}
        let mut p=Parser{s:s.as_bytes(),i:0};p.take(b'(')?;let root=p.node()?;
        let get=|key:&str|root.iter().find(|(k,_)|k==key).map(|(_,v)|v.as_str());
        if get("FF")!=Some("4")||get("GM")!=Some("1")||get("RU")!=Some(RULE){return Err("SGF must declare FF[4], GM[1], RU[DASHI-PSK-AREA]".into());}
        let size=get("SZ").ok_or("missing SGF SZ")?.parse::<usize>().map_err(|_|"invalid SGF size")?;
        let komi2=komi(get("KM").ok_or("missing SGF KM")?)?;
        if !(2..=19).contains(&size){return Err("SGF size unsupported".into());}
        let harmless=|k:&str|matches!(k,"C"|"PB"|"PW"|"RE"|"DT"|"AP"|"CA"|"GN"|"EV"|"PC");
        if root.iter().any(|(k,_)|!matches!(k.as_str(),"FF"|"GM"|"RU"|"SZ"|"KM")&&!harmless(k)){return Err("unsupported root property/setup".into());}
        let mut moves=Vec::new();
        while p.peek()==Some(b';'){
            let node=p.node()?;let expected=if moves.len()%2==0{"B"}else{"W"};
            if moves.len()==MAX_LOG{return Err("SGF move limit".into());}
            if node.iter().any(|(k,_)|k!=expected&&!harmless(k)){return Err("unsupported node property or wrong turn".into());}
            let value=node.iter().find(|(k,_)|k==expected).map(|(_,v)|v.as_str()).ok_or("missing move")?;
            let m=if value.is_empty()||value=="tt"{Move::Pass}else{
                let b=value.as_bytes();
                if b.len()!=2||b.iter().any(|&x|x<b'a'||x>=b'a'+size as u8){return Err("invalid SGF point".into());}
                Move::Place((b[1]-b'a')as usize*size+(b[0]-b'a')as usize)
            };moves.push(m);
        }
        p.take(b')')?;if p.peek().is_some(){return Err("SGF collection/variation unsupported".into());}
        let mut state=crate::go::Go::new(size,komi2).map_err(|e|format!("{e:?}"))?;
        for &m in &moves{state.play(m).map_err(|e|format!("illegal SGF move: {e:?}"))?;}
        Ok(Self{size,komi2,moves})
    }
}
struct Session{runtime:GoRuntime,limits:Limits,resources:ResourceConfig,depth:u16,steps:u64,next_stream:u128,scratch:usize}
impl Session{
    fn reset(&mut self,n:usize,k:i32,moves:&[Move])->Result<(),String>{
        let stream=self.next_stream;let next=stream.checked_add(1).ok_or("stream exhausted")?;
        // Old and replacement runtimes coexist until reset admission.
        // Conservatively charge both complete accounted payloads (even
        // common external allowance); no uncharged second resident DAG.
        let old=self.runtime.dag().payload().total();
        let remaining=self.resources.payload_cap.checked_sub(old).ok_or("reset overlap cap")?;
        let mut temporary=self.resources;temporary.payload_cap=remaining;
        let mut runtime=GoRuntime::new(n,k,stream.to_le_bytes(),self.depth,self.limits,temporary,MAX_LOG)?;
        runtime.configure_scratch(self.scratch);
        for &m in moves{runtime.apply(GoAction::Play(m))?;}
        self.runtime=runtime;self.runtime.set_payload_cap(self.resources.payload_cap).expect("cap increase");
        self.next_stream=next;Ok(())
    }
    fn command(&mut self,args:&[&str])->Result<String,String>{
        let cmd=args[0];let params=&args[1..];let n=self.runtime.state().size();let k=self.runtime.komi2();
        let arity=|x:usize|if params.len()==x{Ok(())}else{Err("wrong number of arguments".to_string())};
        match cmd{
            "protocol_version"=>{arity(0)?;Ok("2".into())}
            "name"=>{arity(0)?;Ok("DASHI Go".into())}
            "version"=>{arity(0)?;Ok("0.1-reference".into())}
            "known_command"=>{arity(1)?;Ok(COMMANDS.contains(&params[0]).to_string())}
            "list_commands"=>{arity(0)?;Ok(COMMANDS.join("\n"))}
            "quit"=>{arity(0)?;Ok(String::new())}
            "boardsize"=>{arity(1)?;self.reset(params[0].parse().map_err(|_|"invalid size")?,k,&[])?;Ok(String::new())}
            "clear_board"=>{arity(0)?;self.reset(n,k,&[])?;Ok(String::new())}
            "komi"=>{arity(1)?;let log=self.runtime.log().to_vec();self.reset(n,komi(params[0])?,&log)?;Ok(String::new())}
            "play"=>{arity(2)?;if color(params[0])?!=self.runtime.state().turn(){return Err("out of turn under selected rules".into());}
                self.runtime.apply(GoAction::Play(parse_vertex(n,params[1])?))?;Ok(String::new())}
            "genmove"=>{arity(1)?;if color(params[0])?!=self.runtime.state().turn(){return Err("out of turn under selected rules".into());}
                let (m,_)=self.runtime.genmove(self.steps)?;Ok(vertex(n,m))}
            "undo"=>{arity(0)?;self.runtime.apply(GoAction::Undo)?;Ok(String::new())}
            "final_score"=>{arity(0)?;let v=self.runtime.state().terminal().ok_or("two passes required")?;
                Ok(if v==0{"0".into()}else{format!("{}+{}",if v>0{"B"}else{"W"},half(v.abs()))})}
            "showboard"=>{arity(0)?;let mut out=String::new();for y in 0..n{
                out.push_str(&format!("{:>2} ",n-y));
                for x in 0..n{out.push(match self.runtime.state().at(y*n+x){Some(Color::Black)=>'X',Some(Color::White)=>'O',None=>'.'});out.push(' ');}
                out.push('\n');}
                out.push_str("   ");for &c in &COLS[..n]{out.push(c as char);out.push(' ');}Ok(out.trim_end().into())}
            "dashi_sgf"=>{arity(0)?;Ok(SgfLine{size:n,komi2:k,moves:self.runtime.log().to_vec()}.encode())}
            "loadsgf"=>{arity(1)?;let mut data=String::new();std::fs::File::open(params[0]).map_err(|e|e.to_string())?
                .take((MAX_SGF+1)as u64).read_to_string(&mut data).map_err(|e|e.to_string())?;
                let x=SgfLine::decode(&data)?;self.reset(x.size,x.komi2,&x.moves)?;Ok(String::new())}
            _=>Err("unknown command".into())
        }
    }
}
pub fn run<R:BufRead,W:Write>(input:R,mut out:W,depth:u16,steps:u64,limits:Limits,resources:ResourceConfig)->Result<(),String>{
    run_with_scratch(input,out,depth,steps,limits,resources,0)
}
pub fn run_with_scratch<R:BufRead,W:Write>(input:R,mut out:W,depth:u16,steps:u64,limits:Limits,resources:ResourceConfig,scratch:usize)->Result<(),String>{
    let mut runtime=GoRuntime::new(19,15,[0;16],depth,limits,resources,MAX_LOG)?;
    runtime.configure_scratch(scratch);
    let mut session=Session{runtime,depth,steps,limits,resources,next_stream:1,scratch};
    for line in input.lines(){
        let line=line.map_err(|e|e.to_string())?;let line=line.split('#').next().unwrap_or("");
        let tokens:Vec<_>=line.split_ascii_whitespace().collect();if tokens.is_empty(){continue;}
        let (id,args)=if tokens[0].bytes().all(|b|b.is_ascii_digit()){(tokens[0],&tokens[1..])}else{("",tokens.as_slice())};
        let result=if args.is_empty(){Err("missing command".into())}else{session.command(args)};
        let quit=args.first()==Some(&"quit")&&result.is_ok();
        match result{
            Ok(v)=>if v.is_empty(){writeln!(out,"={id}\n")}else{writeln!(out,"={id} {v}\n")},
            Err(e)=>writeln!(out,"?{id} {}\n",e.replace('\r'," ").replace('\n'," ")),
        }.map_err(|e|e.to_string())?;
        out.flush().map_err(|e|e.to_string())?;if quit{break;}
    }Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn coordinates_round_trip_all_sizes(){
        for n in 2..=19{for p in 0..n*n{let m=Move::Place(p);assert_eq!(parse_vertex(n,&vertex(n,m)),Ok(m));}}
        assert!(parse_vertex(19,"I9").is_err());assert_eq!(parse_vertex(19,"T1"),Ok(Move::Place(360)));
    }
    #[test]fn strict_sgf_replay(){
        let s=SgfLine{size:3,komi2:1,moves:vec![Move::Place(0),Move::Pass,Move::Place(8),Move::Pass,Move::Pass]};
        assert_eq!(SgfLine::decode(&s.encode()).unwrap(),s);
        assert!(SgfLine::decode(&s.encode().replace(RULE,"Japanese")).is_err());
        assert!(SgfLine::decode(&s.encode().replace("B[aa]","W[aa]")).is_err());
        assert!(SgfLine::decode(&s.encode().replace("SZ[3]","SZ[3]AB[aa]")).is_err());
    }
    #[test]fn gtp_framing_and_atomic_rejections(){
        let input=b"1 protocol_version\n2 boardsize 3\n3 komi 0.5\n4 play b A3\n5 play b B3\n6 play w pass\n7 undo\n8 dashi_sgf\n9 quit\n";
        let mut out=Vec::new();run(&input[..],&mut out,1,100,Limits::default(),ResourceConfig::default()).unwrap();
        let s=String::from_utf8(out).unwrap();assert!(s.contains("=1 2\n\n"));assert!(s.contains("?5 out of turn"));
        assert!(s.contains("=8 (;FF[4]GM[1]SZ[3]KM[0.5]RU[DASHI-PSK-AREA];B[aa])"));assert!(s.ends_with("=9\n\n"));
    }
}
