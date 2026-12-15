//! Bounded native session. The certificate retains no coefficients.
//! Caller owns current generation and supplies requested sector bytes.
//! No fallback, no background acquisition; session dies on invalid packet.
use std::io::{self,BufRead,Read,Write};
use sensiblaw_consumer_residual::spectral::persistent::{Certificate,Generation,OwnedSnapshot,PairActor};
const LIMIT:u64=7_000_000;
type R<T>=Result<T,String>;
fn line(b:&mut impl BufRead)->R<String>{
    let mut s=String::new();
    let n=(&mut *b).take(LIMIT+1).read_line(&mut s).map_err(|e|e.to_string())?;
    if n==0||n as u64>LIMIT||!s.ends_with('\n'){return Err("missing or oversized line".into())}
    Ok(s)
}
fn field<'a>(s:&mut impl Iterator<Item=&'a str>)->R<&'a str>{
    s.next().ok_or_else(||"missing field".into())
}
fn exact_end<'a>(s:&mut impl Iterator<Item=&'a str>)->R<()>{
    if s.next().is_some(){Err("trailing field".into())}else{Ok(())}
}
fn hex32(s:&str)->R<[u8;32]>{
    if s.len()!=64||!s.is_ascii(){return Err("invalid identity".into())}
    let mut a=[0u8;32];
    for i in 0..32{a[i]=u8::from_str_radix(&s[2*i..2*i+2],16).map_err(|_|"invalid identity")?;}
    Ok(a)
}
fn generation<'a>(s:&mut impl Iterator<Item=&'a str>)->R<Generation>{
    Ok(Generation{source:hex32(field(s)?)?,chart:hex32(field(s)?)?,
        state:field(s)?.parse().map_err(|_|"state generation")?,
        covector:field(s)?.parse().map_err(|_|"covector generation")?})
}
fn float(s:&str)->R<f64>{
    if s.len()!=16{return Err("invalid binary64 width".into())}
    Ok(f64::from_bits(u64::from_str_radix(s,16).map_err(|_|"invalid binary64")?))
}
fn vector(b:&mut impl BufRead,n:usize,tag:&str)->R<Vec<f64>>{
    let raw=line(b)?;let mut s=raw.split_whitespace();
    if field(&mut s)?!=tag{return Err("vector tag mismatch".into())}
    let a=(0..n).map(|_|float(field(&mut s)?)).collect::<R<Vec<_>>>()?;
    exact_end(&mut s)?;Ok(a)
}
fn output(b:&mut impl Write,s:&str)->R<()>{
    writeln!(b,"{}",s).and_then(|_|b.flush()).map_err(|e|e.to_string())
}
fn run_owned(input:&mut impl BufRead,out:&mut impl Write,n:usize,g:Generation)->R<()>{
    let x=vector(input,n,"X")?;let w=vector(input,n,"W")?;
    let mut owner=OwnedSnapshot::issue(g,x,w).map_err(str::to_string)?;
    output(out,"READY SL-SPECTRAL-OWNED-V1")?;
    for _ in 0..1024{
        let raw=line(input)?;let mut s=raw.split_whitespace();
        let op=field(&mut s)?;
        if op=="CLOSE"{exact_end(&mut s)?;return output(out,"CLOSED")}
        if op=="ADVANCE_OWNED"{
            let previous=generation(&mut s)?;let next=generation(&mut s)?;
            exact_end(&mut s)?;
            if owner.generation()!=&previous{return Err("stale owned predecessor".into())}
            let x=vector(input,n,"X")?;let w=vector(input,n,"W")?;
            let (successor,dirty)=owner.advance(&previous,next,x,w).map_err(str::to_string)?;
            let mask=dirty.iter().enumerate().fold(0u8,|m,(i,b)|if *b{m|(1u8<<i)}else{m});
            owner=successor;
            output(out,&format!("ADVANCED_OWNED {mask}"))?;
            continue
        }
        if op=="TRANSPORT_OWNED"{
            let previous=generation(&mut s)?;let next=generation(&mut s)?;
            let mut lanes=[0u8;8];
            for lane in &mut lanes{*lane=field(&mut s)?.parse().map_err(|_|"actor lane")?;}
            exact_end(&mut s)?;
            let actor=PairActor::new(lanes).map_err(str::to_string)?;
            owner=owner.transport(&previous,next,actor).map_err(str::to_string)?;
            output(out,"TRANSPORTED_OWNED")?;continue
        }
        if op=="REPLACE_OWNED"{
            let previous=generation(&mut s)?;let next=generation(&mut s)?;
            let count:usize=field(&mut s)?.parse().map_err(|_|"replacement count")?;
            if count>4||owner.generation()!=&previous{return Err("invalid owned replacement header".into())}
            let sectors=(0..count).map(|_|field(&mut s)?.parse::<usize>().map_err(|_|"sector".into())).collect::<R<Vec<_>>>()?;
            exact_end(&mut s)?;
            let mut replacements=Vec::with_capacity(count);
            let mut seen=[false;4];
            for p in sectors{
                if p>=4||seen[p]{return Err("invalid owned sector list".into())}
                seen[p]=true;
                replacements.push((p,vector(input,n/4,"X")?,vector(input,n/4,"W")?));
            }
            let (successor,dirty)=owner.replace_sectors(&previous,next,replacements).map_err(str::to_string)?;
            let mask=dirty.iter().enumerate().fold(0u8,|m,(i,b)|if *b{m|(1u8<<i)}else{m});
            owner=successor;output(out,&format!("REPLACED_OWNED {mask}"))?;continue
        }
        if op=="FUTURE_OWNED"||op=="FUTURE_WORD_OWNED"{
            let now=generation(&mut s)?;
            let budget:u8=field(&mut s)?.parse().map_err(|_|"pair budget")?;
            let count:usize=field(&mut s)?.parse().map_err(|_|"actor count")?;
            if count>256{return Err("actor budget".into())}
            let mut actors=Vec::with_capacity(count);
            for _ in 0..count{
                let mut lanes=[0u8;8];
                for lane in &mut lanes{*lane=field(&mut s)?.parse().map_err(|_|"actor lane")?;}
                actors.push(PairActor::new(lanes).map_err(str::to_string)?);
            }
            if op=="FUTURE_WORD_OWNED"{
                let len:usize=field(&mut s)?.parse().map_err(|_|"word length")?;
                if len>65536{return Err("future word budget".into())}
                let word=(0..len).map(|_|field(&mut s)?.parse::<usize>()
                    .map_err(|_|"word action".into())).collect::<R<Vec<_>>>()?;
                exact_end(&mut s)?;
                match owner.replay_future_word(&now,&actors,&word,budget).map_err(str::to_string)?{
                    None=>output(out,"REFUSE_FUTURE")?,
                    Some(r)=>{
                        output(out,&format!("FUTURE_WORD {} {} {} {}",r.cut.mandatory_mask,
                            r.cut.retained_mask,r.cut.backward_rounds,r.forward.len()))?;
                        for (tag,packets) in [("PAIR",r.forward),("ADJOINT",r.backward)]{
                            for (p,values) in packets{
                                let mut row=format!("{tag} {p}");
                                for x in values{row.push_str(&format!(" {:016x}",x.to_bits()));}
                                output(out,&row)?;
                            }
                        }
                    }
                }
            }else{
                exact_end(&mut s)?;
                match owner.open_future_pairs(&now,&actors,budget).map_err(str::to_string)?{
                    None=>output(out,"REFUSE_FUTURE")?,
                    Some((cut,packets))=>{
                        output(out,&format!("FUTURE {} {} {} {}",cut.mandatory_mask,
                            cut.retained_mask,cut.backward_rounds,packets.len()))?;
                        for (p,values) in packets{
                            let mut row=format!("PAIR {p}");
                            for x in values{row.push_str(&format!(" {:016x}",x.to_bits()));}
                            output(out,&row)?;
                        }
                    }
                }
            }
            continue
        }
        if op!="QUERY_OWNED"{return Err("invalid owned command".into())}
        let now=generation(&mut s)?;let tolerance=float(field(&mut s)?)?;
        exact_end(&mut s)?;
        match owner.evaluate(&now,tolerance).map_err(str::to_string)?{
            None=>output(out,"REFUSE")?,
            Some(d)=>{
                let mut row=format!("PASS_OWNED {:016x} {:016x} {:016x} {} {}",
                    d.score.to_bits(),d.error_upper.to_bits(),d.tail_upper.to_bits(),
                    d.coefficient_pairs_read,d.opened.len());
                for p in d.opened{row.push_str(&format!(" {p}"))}
                output(out,&row)?;
            }
        }
    }
    Err("owned query budget exhausted".into())
}
fn run(input:&mut impl BufRead,out:&mut impl Write)->R<()>{
    let raw=line(input)?;let mut s=raw.split_whitespace();
    let op=field(&mut s)?;
    if op!="ISSUE"&&op!="ISSUE_OWNED"{return Err("expected ISSUE or ISSUE_OWNED".into())}
    let g=generation(&mut s)?;
    let n:usize=field(&mut s)?.parse().map_err(|_|"width")?;
    exact_end(&mut s)?;
    if n==0||n%8!=0||n>400000{return Err("invalid width".into())}
    if op=="ISSUE_OWNED"{return run_owned(input,out,n,g)}
    let mut cert={
        let x=vector(input,n,"X")?;let w=vector(input,n,"W")?;
        Certificate::issue(g,&x,&w).map_err(str::to_string)?
    };
    output(out,"READY SL-SPECTRAL-SESSION-V1")?;
    // Bound repeated queries per issuance. Reissue from new generation.
    for _ in 0..1024{
        let raw=line(input)?;let mut s=raw.split_whitespace();
        let op=field(&mut s)?;
        if op=="CLOSE"{exact_end(&mut s)?;return output(out,"CLOSED")}
        if op=="ADVANCE"{
            let previous=generation(&mut s)?;let next=generation(&mut s)?;
            let mask:u8=field(&mut s)?.parse().map_err(|_|"changed mask")?;
            exact_end(&mut s)?;
            if mask>15{return Err("invalid changed mask".into())}
            let changed=std::array::from_fn(|p| mask&(1<<p)!=0);
            let successor=cert.advance(&previous,next,changed,|p|{
                output(out,&format!("REPLACE {p}")).map_err(|_|"replacement write")?;
                let x=vector(input,n/4,"X").map_err(|_|"replacement x")?;
                let w=vector(input,n/4,"W").map_err(|_|"replacement w")?;
                Ok((x,w))
            }).map_err(str::to_string)?;
            cert=successor;
            output(out,"ADVANCED")?;
            continue
        }
        if op!="QUERY"{return Err("expected QUERY or ADVANCE".into())}
        let now=generation(&mut s)?;let tolerance=float(field(&mut s)?)?;
        exact_end(&mut s)?;
        let decision=cert.evaluate(&now,tolerance,|p|{
            output(out,&format!("OPEN {p}")).map_err(|_|"opening write")?;
            let x=vector(input,n/4,"X").map_err(|_|"opening x")?;
            let w=vector(input,n/4,"W").map_err(|_|"opening w")?;
            Ok((x,w))
        }).map_err(str::to_string)?;
        match decision{
            None=>output(out,"REFUSE")?,
            Some(d)=>output(out,&format!("PASS {:016x} {:016x} {:016x} {} {}",
                d.score.to_bits(),d.error_upper.to_bits(),d.tail_upper.to_bits(),
                d.coefficient_pairs_read,d.opened.len()))?,
        }
    }
    Err("query budget exhausted".into())
}
fn main()->R<()>{run(&mut io::stdin().lock(),&mut io::stdout().lock())}
#[cfg(test)]
mod tests{
    use super::*;
    fn bits(x:f64)->String{format!("{:016x}",x.to_bits())}
    #[test] fn native_session_opens_only_needed_sector(){
        let g=format!("{} {} 1 2","03".repeat(32),"09".repeat(32));
        let row=|tag:&str,x:&[f64]|format!("{} {}\n",tag,x.iter().map(|&v|bits(v)).collect::<Vec<_>>().join(" "));
        let input=format!("ISSUE {g} 8\n{}{}QUERY {g} {}\n{}{}CLOSE\n",
            row("X",&[0.,0.,0.,0.,2.,3.,1.,1.]),row("W",&[3.,4.,1.,1.,5.,7.,0.,0.]),
            bits(1e-9),row("X",&[2.,3.]),row("W",&[5.,7.]));
        let mut out=vec![];run(&mut input.as_bytes(),&mut out).unwrap();
        let s=String::from_utf8(out).unwrap();
        assert!(s.contains("OPEN 2\n"));assert_eq!(s.matches("OPEN ").count(),1);
        assert!(s.contains(&format!("PASS {}",bits(31.))));
        assert!(s.ends_with("CLOSED\n"));
    }

    #[test] fn owned_protocol_no_trusted_mask_or_external_openings(){
        let g=format!("{} {} 1 2","03".repeat(32),"09".repeat(32));
        let next=format!("{} {} 2 2","03".repeat(32),"09".repeat(32));
        let row=|tag:&str,x:&[f64]|format!("{} {}\n",tag,x.iter().map(|&v|bits(v)).collect::<Vec<_>>().join(" "));
        let input=format!("ISSUE_OWNED {g} 8\n{}{}ADVANCE_OWNED {g} {next}\n{}{}QUERY_OWNED {next} {}\nCLOSE\n",
            row("X",&[0.,0.,0.,0.,2.,3.,0.,0.]),row("W",&[1.;8]),
            row("X",&[0.,0.,0.,0.,6.,7.,-0.,0.]),row("W",&[1.;8]),bits(1e-8));
        let mut out=vec![];run(&mut input.as_bytes(),&mut out).unwrap();
        let s=String::from_utf8(out).unwrap();
        assert!(s.starts_with("READY SL-SPECTRAL-OWNED-V1\nADVANCED_OWNED 12\n"));
        assert!(s.contains(&format!("PASS_OWNED {}",bits(13.))));
        assert!(!s.contains("REPLACE "));assert!(!s.contains("OPEN "));
        assert!(s.ends_with("CLOSED\n"));
    }

    #[test] fn session_replaces_only_declared_sector(){
        let g=format!("{} {} 1 2","03".repeat(32),"09".repeat(32));
        let next=format!("{} {} 2 2","03".repeat(32),"09".repeat(32));
        let row=|tag:&str,x:&[f64]|format!("{} {}\n",tag,x.iter().map(|&v|bits(v)).collect::<Vec<_>>().join(" "));
        let input=format!("ISSUE {g} 8\n{}{}ADVANCE {g} {next} 4\n{}{}QUERY {next} {}\n{}{}CLOSE\n",
            row("X",&[0.,0.,0.,0.,2.,3.,0.,0.]),row("W",&[1.;8]),
            row("X",&[6.,7.]),row("W",&[1.,1.]),bits(1e-8),row("X",&[6.,7.]),row("W",&[1.,1.]));
        let mut out=vec![];run(&mut input.as_bytes(),&mut out).unwrap();
        let s=String::from_utf8(out).unwrap();
        assert!(s.contains("REPLACE 2\nADVANCED\nOPEN 2\n"));
        assert_eq!(s.matches("REPLACE ").count(),1);
        assert!(s.contains(&format!("PASS {}",bits(13.))));
    }
    #[test] fn owned_future_protocol_refuses_small_budget_then_opens_exact_pairs(){
        let g=format!("{} {} 1 2","03".repeat(32),"09".repeat(32));
        let row=|tag:&str,x:&[f64]|format!("{} {}\n",tag,x.iter().map(|&v|bits(v)).collect::<Vec<_>>().join(" "));
        let actor="12 5 2 3 0 1 6 7";
        let input=format!("ISSUE_OWNED {g} 8\n{}{}FUTURE_OWNED {g} 1 1 {actor}\nFUTURE_OWNED {g} 2 1 {actor}\nCLOSE\n",
            row("X",&[1.,2.,3.,4.,5.,6.,7.,8.]),row("W",&[0.,0.,0.,0.,1.,0.,0.,0.]));
        let mut out=vec![];run(&mut input.as_bytes(),&mut out).unwrap();
        let s=String::from_utf8(out).unwrap();
        assert_eq!(s,format!("READY SL-SPECTRAL-OWNED-V1\nREFUSE_FUTURE\nFUTURE 4 5 1 2\nPAIR 0 {} {}\nPAIR 2 {} {}\nCLOSED\n",
            bits(1.),bits(2.),bits(5.),bits(6.)));
    }
    #[test] fn owned_future_protocol_stale_generation_refuses(){
        let g=format!("{} {} 1 2","03".repeat(32),"09".repeat(32));
        let stale=format!("{} {} 0 2","03".repeat(32),"09".repeat(32));
        let row=|tag:&str,x:&[f64]|format!("{} {}\n",tag,x.iter().map(|&v|bits(v)).collect::<Vec<_>>().join(" "));
        let input=format!("ISSUE_OWNED {g} 8\n{}{}FUTURE_OWNED {stale} 4 0\n",row("X",&[1.;8]),row("W",&[1.;8]));
        let mut out=vec![];
        assert!(run(&mut input.as_bytes(),&mut out).is_err());
        assert_eq!(String::from_utf8(out).unwrap(),"READY SL-SPECTRAL-OWNED-V1\n");
    }

    #[test] fn future_word_protocol_pulls_fixed_covector(){
        let g=format!("{} {} 1 2","03".repeat(32),"09".repeat(32));
        let row=|tag:&str,x:&[f64]|format!("{} {}\n",tag,x.iter().map(|&v|bits(v)).collect::<Vec<_>>().join(" "));
        let input=format!("ISSUE_OWNED {g} 8\n{}{}FUTURE_WORD_OWNED {g} 2 1 12 5 2 3 0 1 6 7 1 0\nCLOSE\n",
            row("X",&[1.,2.,3.,4.,5.,6.,7.,8.]),row("W",&[0.,0.,0.,0.,2.,-3.,0.,0.]));
        let mut out=vec![];run(&mut input.as_bytes(),&mut out).unwrap();
        let s=String::from_utf8(out).unwrap();
        assert!(s.contains(&format!("FUTURE_WORD 4 5 1 2\nPAIR 0 {} {}\nPAIR 2 {} {}\nADJOINT 0 {} {}\n",
            bits(-5.),bits(6.),bits(1.),bits(2.),bits(2.),bits(-3.))));
        assert!(s.ends_with("CLOSED\n"));
    }

}
