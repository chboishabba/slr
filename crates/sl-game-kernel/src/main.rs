#[cfg(feature="allocation-telemetry")]
mod alloc_meter;
#[cfg(feature="allocation-telemetry")]
#[global_allocator]
static ALLOCATOR:alloc_meter::Metered=alloc_meter::Metered;
use std::str::FromStr;
use sl_game_kernel::{frontier::Frontier,dag::{Dag,Limits,ResourceConfig},chess_adapter::perft,sudoku::Sudoku,history::{HistoryChess,Session},frame::{Frame,Snapshot,Receiver,Delta,read_next}};
use chess::Board;
fn main()->Result<(),String>{
    #[cfg(feature="allocation-telemetry")]
    let _allocator_report=alloc_meter::Report(std::env::var("DASHI_GAME_ALLOC_TELEMETRY").as_deref()==Ok("1"));
    let args:Vec<String>=std::env::args().skip(1).collect();
    let usage="go-proof MODE SIZE KOMI2 DEPTH STEPS TARGET [POINT|pass ...] | verify-go-proof | gtp DEPTH STEPS | uci | mate-reach BUDGET FEN | dead-board BUDGET FEN | export-dead-proof STEPS FEN | verify-dead-proof WORK FEN | perft DEPTH [FEN] | chess DEPTH BUDGET [FEN] | go-tile-stream SIZE KOMI2 [POINT|pass|undo ...] | tile-stream | stage-demo | session DEPTH EXPANSIONS [UCI ...|undo] | history DEPTH EXPANSIONS [UCI ...] | bench DEPTH EXPANSIONS [UCI ...] | frames|delta-frames STREAM_HEX [UCI ...|undo] | verify-frames | view-frames | sudoku 81_DIGITS NODES [FIELD PROJECTION CONDITIONAL] | sudoku-certified 81_DIGITS VISITS [CONDITIONAL BAND] | verify-sudoku 81_DIGITS VISITS | sudoku-reference 81_DIGITS STEPS | chess-proof DEPTH STEPS PROOF_NODES [FEN] | export-chess-proof DEPTH STEPS [startpos|fen ... moves ...] | verify-chess-proof DEPTH PROOF_NODES [startpos|fen ... moves ...] | go|go-bench SIZE KOMI2 DEPTH STEPS [POINT|pass ...] | go-capture|go-capture-quotient|go-capture-envelope SIZE KOMI2 DEPTH STEPS TARGET [POINT|pass ...]";
    let cmd=args.first().ok_or(usage)?;
    fn cap(name:&str,default:usize)->Result<usize,String>{
        match std::env::var(name){
            Ok(v)=>v.parse().map_err(|_|format!("invalid {name}")),
            Err(std::env::VarError::NotPresent)=>Ok(default),
            Err(e)=>Err(e.to_string())
        }
    }
    let defaults=Limits::default();
    let limits=Limits{nodes:cap("DASHI_GAME_MAX_NODES",defaults.nodes)?,
        edges:cap("DASHI_GAME_MAX_EDGES",defaults.edges)?};
    let resources=ResourceConfig{payload_cap:cap("DASHI_GAME_MAX_PAYLOAD_BYTES",ResourceConfig::default().payload_cap)?,
        external_reserved:cap("DASHI_GAME_EXTERNAL_RESERVE_BYTES",0)?};
    let scratch=cap("DASHI_GAME_STEP_SCRATCH_BYTES",0)?;
    let proof_scans=cap("DASHI_GAME_PROOF_SCAN_EDGES",0)?;
    match cmd.as_str(){
        "go-tile-stream"=>{
            use sl_game_kernel::{go::Move,go_runtime::{GoRuntime,GoReceiver,GoAction,GoEvent},render_tiles::GoRaster};
            let n=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid size")?;
            let k=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid komi")?;
            let mut r=GoRuntime::new(n,k,[0;16],1,limits,resources,args.len().max(1))?;
            r.configure_scratch(scratch);
            let t=r.stage_checkpoint()?;
            let recv=GoReceiver::read_checkpoint(&mut r.staged_bytes(t).ok_or("missing checkpoint")?)
                .map_err(|e|e.to_string())?;
            r.complete_staging(t)?;
            let mut raster=GoRaster::new(recv);let mut w=std::io::stdout().lock();
            raster.write_acceptance(&mut w).map_err(|e|e.to_string())?;
            for token in &args[3..]{
                let a=if token=="undo"{GoAction::Undo}else{GoAction::Play(if token=="pass"{Move::Pass}else{Move::Place(token.parse().map_err(|_|"invalid point")?)})};
                let e=r.apply(a)?;let t=r.stage_event(&e)?;
                let wire=GoEvent::read(&mut r.staged_bytes(t).ok_or("missing event")?).map_err(|e|e.to_string())?;
                raster.accept(wire)?;
                if !raster.dense_matches(){return Err("Go raster dense mismatch".into());}
                raster.write_acceptance(&mut w).map_err(|e|e.to_string())?;
                // Synchronous host replay only. Device fixture runs separately.
                r.complete_staging(t)?;
            }
            r.dag().audit_payload()?;r.dag().audit_graph(limits.nodes,limits.edges)?;
        }
        "go-proof"=>{
            use sl_game_kernel::{go::Move,go_proof::{GoProof,ProofMode}};
            let mode=match args.get(1).map(String::as_str){Some("full")=>ProofMode::Full,Some("quotient")=>ProofMode::Quotient,Some("life-quotient")=>ProofMode::LifeQuotient,_=>return Err(usage.into())};
            let n=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid size")?;
            let k=args.get(3).ok_or(usage)?.parse().map_err(|_|"invalid komi")?;
            let h=args.get(4).ok_or(usage)?.parse().map_err(|_|"invalid depth")?;
            let steps=args.get(5).ok_or(usage)?.parse().map_err(|_|"invalid steps")?;
            let target=args.get(6).ok_or(usage)?.parse().map_err(|_|"invalid target")?;
            let mut log=Vec::new();
            for t in &args[7..]{log.push(if t=="pass"{Move::Pass}else{Move::Place(t.parse().map_err(|_|"invalid point")?)});}
            let p=GoProof::acquire(mode,n,k,target,h,log,steps,limits,resources,scratch)?;
            p.write(&mut std::io::stdout().lock()).map_err(|e|e.to_string())?;
        }
        "verify-go-proof"=>{
            use std::io::Read;
            let mut input=std::io::stdin().lock();
            let p=sl_game_kernel::go_proof::GoProof::read(&mut input).map_err(|e|e.to_string())?;
            let mut trailing=[0;1];if input.read(&mut trailing).map_err(|e|e.to_string())?!=0{return Err("trailing proof bytes".into());}
            match p.verify_independent(cap("DASHI_GO_PROOF_AUDIT_WORK",100_000_000)?){
                sl_game_kernel::go_oracle::Audit::Accepted=>{},
                sl_game_kernel::go_oracle::Audit::Rejected=>return Err("independent capture proof rejected".into()),
                sl_game_kernel::go_oracle::Audit::WorkLimit=>return Err("independent proof work limit; unresolved".into()),
            }
            if !p.verify(){return Err("native capture proof correspondence failed".into());}
            println!("verified_capture={} horizon={} target={} mode={:?}",p.value,p.depth,p.target,p.mode);
        }
        "gtp"=>{
            let depth:u16=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid depth")?;
            let steps:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid steps")?;
            if args.len()!=3||!(1..=12).contains(&depth){return Err(usage.into());}
            sl_game_kernel::go_protocol::run_with_scratch(std::io::stdin().lock(),std::io::stdout().lock(),depth,steps,limits,resources,scratch)?;
        }
        "perft"|"chess"=>{
            let depth:u16=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid depth")?;
            if depth>12{return Err("depth must be <=12".into());}
            let offset=if cmd=="chess"{3}else{2};
            let b=if args.len()>offset{
                Board::from_str(&args[offset..].join(" ")).map_err(|_|"invalid FEN")?
            }else{Board::default()};
            if cmd=="perft"{println!("perft={}",perft(&b,depth as u8));}
            else{
                let budget:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
                let state=if args.len()>offset{HistoryChess::from_fen(&args[offset..].join(" "))?}else{HistoryChess::start()};
                println!("scope=finite-horizon material/checkmate; earlier history known={}",state.state_key().complete_history);
                let mut f=Dag::with_resources(state,depth,limits,resources)?;f.configure_scratch(scratch);f.configure_proof_order(proof_scans);f.refine(budget);
                println!("bounds={:?} stop={:?} meter={:?} ledger={:?}",f.bounds(),f.last_stop(),f.meter(),f.payload());
                for (m,b) in f.alternatives(){println!("{:?} {} {}",m,b.lower(),b.upper());}
                if let Some(m)=f.certified(){println!("certified_horizon_action={:?}",m);}
                else{println!("certified_horizon_move=unresolved");}
            }
        }
        "go"|"go-bench"|"go-capture"|"go-capture-quotient"|"go-capture-envelope"=>{
            use sl_game_kernel::go::{Go,Move};
            let n:usize=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid size")?;
            let komi2:i32=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid twice-komi")?;
            let depth:u16=args.get(3).ok_or(usage)?.parse().map_err(|_|"invalid depth")?;
            if depth>12{return Err("depth must be <=12".into());}
            let budget:u64=args.get(4).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
            let mut s=Go::new(n,komi2).map_err(|e|format!("{e:?}"))?;
            let target=if matches!(cmd.as_str(),"go-capture"|"go-capture-quotient"|"go-capture-envelope"){Some(args.get(5).ok_or(usage)?.parse::<usize>().map_err(|_|"invalid target")?)}else{None};
            let offset=if target.is_some(){6}else{5};
            for token in &args[offset..]{
                let m=if token=="pass"{Move::Pass}else{Move::Place(token.parse().map_err(|_|"invalid row-major point")?)};
                s.play(m).map_err(|e|format!("illegal move {token}: {e:?}"))?;
            }
            println!("scope=positional superko, pass-exempt, no suicide, two-pass raw area; finite horizon; score units={}",if target.is_some(){"binary first-capture"}else{"half points"});
            if let Some(target)=target{
                use sl_game_kernel::go::CaptureQuery;
                if cmd=="go-capture-envelope"{
                    let q=CaptureQuery::new(s,target).ok_or("capture target must be occupied")?;
                    let report=q.envelope(depth,budget,limits,resources,scratch,100_000)?;
                    println!("regional_envelope={report:?}");return Ok(());
                }
                if cmd=="go-capture-quotient"{
                    use sl_game_kernel::{Game,go::CaptureQuotient};
                    use std::time::Instant;
                    let full=CaptureQuery::new(s.cold_cache_clone(),target).ok_or("capture target must be occupied")?;
                    let quotient=CaptureQuotient::new(CaptureQuery::new(s.cold_cache_clone(),target).ok_or("capture target must be occupied")?,depth);
                    let diagnostic=CaptureQuery::new(s.cold_cache_clone(),target).expect("validated target");
                    let diag=CaptureQuotient::new(diagnostic.clone(),depth);let parts=diag.partition();
                    let full_count=if depth==0{0}else{diagnostic.moves().len()};
                    println!("root_full_actions={} root_classes={} root_covered={} geometric_cut={:?} history_full_retained={:?}",full_count,parts.len(),parts.iter().map(|p|p.members.len()).sum::<usize>(),diag.terminal(),diag.history_counts());
                    drop(parts);drop(diag);drop(diagnostic);
                    let t=Instant::now();
                    let baseline={
                        let mut d=Dag::with_resources(full,depth,limits,resources)?;d.configure_scratch(scratch);d.configure_proof_order(proof_scans);
                        d.enable_geometry_order();d.refine(budget);
                        println!("full bounds={:?} stop={:?} meter={:?} ledger={:?} elapsed_us={}",d.bounds(),d.last_stop(),d.meter(),d.payload(),t.elapsed().as_micros());
                        d.bounds()
                    };
                    let t=Instant::now();
                    let mut d=Dag::with_resources(quotient.clone(),depth,limits,resources)?;d.configure_scratch(scratch);d.configure_proof_order(proof_scans);
                    d.enable_geometry_order();d.refine(budget);
                    println!("quotient bounds={:?} stop={:?} meter={:?} ledger={:?} elapsed_us={}",d.bounds(),d.last_stop(),d.meter(),d.payload(),t.elapsed().as_micros());
                    let proof_budget=100_000;
                    let t=Instant::now();
                    let proof=d.binary_proof(proof_budget).map(|(v,p)|(v,quotient.verify(v,&p,proof_budget)));
                    println!("quotient_proof={proof:?} export_and_verify_us={}",t.elapsed().as_micros());
                    if matches!(proof,Some((_,false)))||baseline.lower()>d.bounds().upper()||d.bounds().lower()>baseline.upper(){
                        return Err("capture quotient correspondence failed".into());
                    }
                    return Ok(());
                }
                let q=CaptureQuery::new(s,target).ok_or("capture target must be occupied")?;
                let mut d=Dag::with_resources(q.clone(),depth,limits,resources)?;d.configure_scratch(scratch);d.configure_proof_order(proof_scans);d.enable_geometry_order();d.refine(budget);
                let proof_budget=100_000;
                let accepted=d.binary_proof(proof_budget).map(|(v,p)|(v,q.verify(depth,v,&p,proof_budget)));
                println!("capture_within_horizon bounds={:?} stop={:?} proof={accepted:?} meter={:?}",d.bounds(),d.last_stop(),d.meter());
                if matches!(accepted,Some((_,false))){return Err("capture proof replay failed".into());}
            }else if cmd=="go-bench"{
                use sl_game_kernel::{analyze,memo::GoMemo};
                use std::time::Instant;
                let t=Instant::now();let base=analyze(&s.cold_cache_clone(),depth,budget);
                println!("baseline bounds={:?} meter={:?} elapsed_us={}",base.bounds,base.meter,t.elapsed().as_micros());
                let t=Instant::now();let mut f=Frontier::new(s.cold_cache_clone(),depth);f.refine(budget);
                println!("tree bounds={:?} meter={:?} elapsed_us={}",f.bounds(),f.meter(),t.elapsed().as_micros());
                let t=Instant::now();let plain=s.cold_cache_clone();let mut d=Dag::with_resources(plain.clone(),depth,limits,resources)?;d.configure_scratch(scratch);d.configure_proof_order(proof_scans);d.refine(budget);
                println!("dag bounds={:?} stop={:?} meter={:?} nodes={} edges={} elapsed_us={}",d.bounds(),d.last_stop(),d.meter(),d.resident_nodes(),d.resident_edges(),t.elapsed().as_micros());
                println!("dag_plain_cache={:?} payload_diagnostic={:?} ledger={:?}",plain.regional_stats(),d.accounted_payload(),d.payload());
                let geo=s.cold_cache_clone();let t=Instant::now();let mut gd=Dag::with_resources(geo.clone(),depth,limits,resources)?;gd.configure_scratch(scratch);gd.configure_proof_order(proof_scans);
                gd.enable_geometry_order();gd.refine(budget);
                println!("dag_geometry bounds={:?} stop={:?} meter={:?} cache={:?} payload_diagnostic={:?} ledger={:?} elapsed_us={}",gd.bounds(),gd.last_stop(),gd.meter(),geo.regional_stats(),gd.accounted_payload(),gd.payload(),t.elapsed().as_micros());
                let mut memo=GoMemo::default();let t=Instant::now();let (v,m)=memo.analyze(&s.cold_cache_clone(),depth,budget);
                println!("memo bounds={v:?} meter={m:?} entries={} elapsed_us={}",memo.len(),t.elapsed().as_micros());
                let bounds=[base.bounds,f.bounds(),d.bounds(),gd.bounds(),v];
                if bounds.iter().map(|b|b.lower()).max()>bounds.iter().map(|b|b.upper()).min(){return Err("same-horizon intervals disagree".into());}
                println!("all_exact={}",bounds.iter().all(|b|b.is_exact()));
            }else{
                use sl_game_kernel::go::Color;
                for c in [Color::Black,Color::White]{
                    let life=s.pass_alive(c);println!("pass_alive {c:?} stones={:?} regions={:?}",life.stones(),life.regions());
                }
                let mut d=Dag::with_resources(s,depth,limits,resources)?;d.configure_scratch(scratch);d.configure_proof_order(proof_scans);d.enable_geometry_order();d.refine(budget);
                println!("bounds={:?} meter={:?} nodes={}",d.bounds(),d.meter(),d.resident_nodes());
                for (m,b) in d.alternatives(){println!("{m:?} {} {}",b.lower(),b.upper());}
                println!("certified_horizon_move={:?}",d.certified());
            }
        }
        "bench"=>{
            use std::time::Instant;
            use sl_game_kernel::{analyze,memo::Memo};
            let depth:u16=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid depth")?;
            if depth>12{return Err("depth must be <=12".into());}
            let budget:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
            let mut state=HistoryChess::start();
            for m in &args[3..]{state=state.try_uci(m)?;}
            println!("budget_unit=baseline/frontier/memo visits; dag expand-or-attach steps; compare receipts and elapsed time, not equal work");
            let t=Instant::now();let baseline=analyze(&state,depth,budget);
            println!("baseline bounds={:?} meter={:?} elapsed_us={}",baseline.bounds,baseline.meter,t.elapsed().as_micros());
            let t=Instant::now();let mut frontier=Frontier::new(state.clone(),depth);frontier.refine(budget);
            println!("frontier bounds={:?} meter={:?} elapsed_us={}",frontier.bounds(),frontier.meter(),t.elapsed().as_micros());
            let mut memo=Memo::default();let t=Instant::now();
            let (cold,stats)=memo.analyze(&state,depth,budget);
            println!("memo_cold bounds={:?} stats={:?} entries={} elapsed_us={}",cold,stats,memo.len(),t.elapsed().as_micros());
            let t=Instant::now();let (warm,stats)=memo.analyze(&state,depth,budget);
            println!("memo_warm bounds={:?} stats={:?} entries={} elapsed_us={}",warm,stats,memo.len(),t.elapsed().as_micros());
            let t=Instant::now();let mut dag=Dag::with_resources(state,depth,limits,resources)?;dag.configure_scratch(scratch);dag.configure_proof_order(proof_scans);dag.refine(budget);
            println!("dag bounds={:?} stop={:?} meter={:?} nodes={} edges={} ledger={:?} elapsed_us={}",dag.bounds(),dag.last_stop(),dag.meter(),dag.resident_nodes(),dag.resident_edges(),dag.payload(),t.elapsed().as_micros());
            let bounds=[baseline.bounds,frontier.bounds(),cold,warm,dag.bounds()];
            if bounds.iter().map(|b|b.lower()).max()>bounds.iter().map(|b|b.upper()).min(){
                return Err("nonintersecting bounds for same horizon".into());
            }
            println!("all_exact={}",bounds.iter().all(|b|b.is_exact()));
        }
        "export-dead-proof"|"verify-dead-proof"=>{
            use sl_game_kernel::dead_board::{self,Verified};
            let budget:u64=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
            let s=HistoryChess::from_fen(&args.get(2..).ok_or(usage)?.join(" "))?;
            if cmd=="verify-dead-proof"{
                let v=dead_board::receive_certificate(&mut std::io::stdin().lock(),s.board(),
                    usize::try_from(budget).unwrap_or(usize::MAX)).map_err(|e|e.to_string())?;
                println!("verified_board_geometry={}",match v{Verified::Dead(_)=>"dead",Verified::MatePossible=>"mate_possible"});
            }else{
                let (o,w)=dead_board::decide(*s.board(),budget,limits.nodes.min(dead_board::MAX_CERT_STATES));
                dead_board::write_certificate(&mut std::io::stdout().lock(),s.board(),&o).map_err(|e|e.to_string())?;
                eprintln!("board_proof_work={w:?}");
            }
        }
        "dead-board"=>{
            use sl_game_kernel::dead_board::{decide,verify_dead,verify_mate,Outcome};
            let budget:u64=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
            let s=HistoryChess::from_fen(&args.get(2..).ok_or(usage)?.join(" "))?;
            let (result,work)=decide(*s.board(),budget,limits.nodes);
            match result{
                Outcome::Dead(c)=>{if !verify_dead(s.board(),&c){return Err("closure receiver refused".into());}
                    println!("board_geometry=dead closure={} work={work:?}",c.len());}
                Outcome::MatePossible(m)=>{if !verify_mate(s.board(),&m){return Err("mate receiver refused".into());}
                    println!("board_geometry=mate_possible line={:?} work={work:?}",m.iter().map(ToString::to_string).collect::<Vec<_>>());}
                Outcome::Budget=>println!("board_geometry=unresolved stop=Budget work={work:?}"),
                Outcome::Residency=>println!("board_geometry=unresolved stop=Residency work={work:?}"),
            }
        }
        "mate-reach"=>{
            let budget:u64=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
            let fen=args.get(2..).ok_or(usage)?.join(" ");
            let q=sl_game_kernel::mate_reach::MateReach::new(HistoryChess::from_fen(&fen)?);
            let horizon=q.horizon()?;let mut d=Dag::with_resources(q,horizon,limits,resources)?;
            d.configure_scratch(scratch);d.configure_proof_order(proof_scans);d.refine(budget);
            println!("cooperative_mate horizon={} bounds={:?} stop={:?} meter={:?}",horizon,d.bounds(),d.last_stop(),d.meter());
        }
        "uci"=>return sl_game_kernel::uci::run(limits,resources,scratch,proof_scans),
        "stage-demo"=>{
            let mut r=sl_game_kernel::runtime::Runtime::with_resources(HistoryChess::start(),[0;16],1,limits,resources)?;
            r.configure_scratch(scratch);
            let a=r.stage_checkpoint()?;
            let transition=r.play_uci("e2e4")?;
            let b=r.stage_transition(&transition)?;
            println!("host_staged_bytes={} checkpoint={} delta={} ledger={:?}",r.staged_payload(),
                r.staged_bytes(a).unwrap().len(),r.staged_bytes(b).unwrap().len(),r.dag().payload());
            // Synchronous host consumption only; not a GPU fence.
            assert!(r.staged_bytes(a).is_some()&&r.staged_bytes(b).is_some());
            r.complete_staging(b)?;r.complete_staging(a)?;
            r.dag().audit_payload()?;
            println!("host_retired_bytes={} ledger={:?}",r.staged_payload(),r.dag().payload());
        }
        "session"=>{
            let depth:u16=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid depth")?;
            if depth>12{return Err("depth must be <=12".into());}
            let budget:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
            // CLI-local stream, not exported to another producer.
            let mut r=sl_game_kernel::runtime::Runtime::with_resources(HistoryChess::start(),[0;16],depth,limits,resources)?;
            r.configure_scratch(scratch);
            r.refine(budget);
            println!("initial bounds={:?} stop={:?} nodes={} edges={} ledger={:?}",r.dag().bounds(),r.dag().last_stop(),r.dag().resident_nodes(),r.dag().resident_edges(),r.dag().payload());
            for m in &args[3..]{
                let t=if m=="undo"{r.undo()?}else{r.play_uci(m)?};
                if !r.view().dense_matches(){return Err("incremental/dense mismatch".into());}
                r.refine(budget);
                println!("seq={} delta_bytes={} refresh={:?} reused={} nodes={} edges={} bounds={:?} stop={:?} ledger={:?}",
                    t.frame.seq,t.delta.encoded_len(),t.refresh,t.search_reused,
                    r.dag().resident_nodes(),r.dag().resident_edges(),r.dag().bounds(),r.dag().last_stop(),r.dag().payload());
            }
        }
        "history"=>{
            let depth:u16=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid depth")?;
            if depth>12{return Err("depth must be <=12".into());}
            let budget:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
            let mut s=HistoryChess::start();
            for m in &args[3..]{s=s.try_uci(m)?;}
            println!("repetitions={} end={:?}",s.repetitions(),s.end());
            let mut f=Dag::with_resources(s,depth,limits,resources)?;f.configure_scratch(scratch);f.configure_proof_order(proof_scans);f.refine(budget);
            println!("bounds={:?} stop={:?} meter={:?} certified={:?}",f.bounds(),f.last_stop(),f.meter(),f.certified());
        }
        "frames"|"delta-frames"=>{
            let id=args.get(1).ok_or(usage)?;
            if id.len()!=32 || !id.bytes().all(|b|b.is_ascii_hexdigit()){return Err("expected 32 hex digits".into());}
            let mut stream=[0;16];
            for (i,b) in stream.iter_mut().enumerate(){*b=u8::from_str_radix(&id[2*i..2*i+2],16).map_err(|_|"invalid hex")?;}
            let mut s=Session::new(HistoryChess::start());
            let mut f=Frame::initial(stream,Snapshot::chess(s.current()));
            let mut w=std::io::stdout().lock();
            f.write(&mut w).map_err(|e|e.to_string())?;
            for m in &args[2..]{
                if m=="undo"{if !s.undo(){return Err("cannot undo initial state".into());}}
                else{s.uci(m)?;}
                let next=f.next(Snapshot::chess(s.current())).ok_or("sequence overflow")?;
                if cmd=="delta-frames"{Delta::between(&f,&next).and_then(|d|d.write(&mut w)).map_err(|e|e.to_string())?;}
                else{next.write(&mut w).map_err(|e|e.to_string())?;}
                f=next;
            }
        }
        "tile-stream"=>{
            use std::io::BufRead;
            let mut reader=std::io::BufReader::new(std::io::stdin().lock());
            let mut view=sl_game_kernel::view::BoardView::new();
            let mut raster=sl_game_kernel::render_tiles::Raster::new();
            let mut output=std::io::stdout().lock();let mut count=0;
            while !reader.fill_buf().map_err(|e|e.to_string())?.is_empty(){
                let f=read_next(&mut reader,view.current()).map_err(|e|e.to_string())?;
                let receipt=view.accept(f)?;let dirty=raster.update(&view,&receipt)?;
                if !raster.dense_matches(){return Err("native raster dense mismatch".into());}
                raster.write_acceptance(&mut output,dirty).map_err(|e|e.to_string())?;count+=1;
            }
            if count==0{return Err("empty frame stream".into());}
        }
        "view-frames"=>{
            use std::io::BufRead;
            let mut reader=std::io::BufReader::new(std::io::stdin().lock());
            let mut view=sl_game_kernel::view::BoardView::new();let mut count=0;
            while !reader.fill_buf().map_err(|e|e.to_string())?.is_empty(){
                let f=read_next(&mut reader,view.current()).map_err(|e|e.to_string())?;
                let r=view.accept(f)?;
                if !view.dense_matches(){return Err("incremental/dense mismatch".into());}
                let f=view.current().unwrap();
                println!("seq={} dirty={:016x} refresh={:?} outcome={}",f.seq,f.dirty,r,f.snapshot.outcome);
                print!("{}",view.ascii());count+=1;
            }
            if count==0{return Err("empty frame stream".into());}
        }
        "verify-frames"=>{
            use std::io::BufRead;
            let mut reader=std::io::BufReader::new(std::io::stdin().lock());
            let mut receiver=Receiver::new();
            let mut count=0u64;
            while !reader.fill_buf().map_err(|e|e.to_string())?.is_empty(){
                let f=read_next(&mut reader,receiver.current()).map_err(|e|e.to_string())?;
                receiver.accept(f)?;
                count+=1;
            }
            if count==0{return Err("empty frame stream".into());}
            println!("validated_frames={}",count);
        }
        "sudoku-certified"|"verify-sudoku"=>{
            use std::io::{Read,Write};
            use sl_sudoku::{Status,certified::Proof,solve_certified_banded,verify_proof};
            const MAX_WIRE:u64=64*1024*1024;
            let digits=args.get(1).ok_or(usage)?.as_bytes();
            if digits.len()!=81||!digits.iter().all(u8::is_ascii_digit){return Err("expected 81 ASCII digits".into());}
            let clues:Vec<usize>=digits.iter().map(|d|usize::from(*d-b'0')).collect();
            let budget:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid visit budget")?;
            if cmd=="verify-sudoku"{
                let mut bytes=Vec::new();
                std::io::stdin().lock().take(MAX_WIRE+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
                if bytes.len() as u64>MAX_WIRE{return Err("proof wire cap".into());}
                let p=Proof::decode(&bytes).ok_or("proof decode refused")?;
                let (status,witnesses)=verify_proof(3,&clues,&p,budget).ok_or("proof replay refused or exhausted")?;
                for w in &witnesses{
                    println!("solution={}",w.iter().map(|v|char::from(b'0'+*v as u8)).collect::<String>());
                }
                println!("verified_sudoku={status:?} witnesses={}",witnesses.len());
            }else{
                let read=|i:usize|->Result<u64,String>{args.get(i).map_or(Ok(0),|v|v.parse().map_err(|_|"invalid acquisition budget".into()))};
                let r=solve_certified_banded(3,&clues,budget,read(3)?,read(4)?).map_err(|e|format!("{e:?}"))?;
                let Some(p)=r.proof else{
                    assert_eq!(r.status,Status::BudgetExhausted);return Err("sudoku certificate unresolved".into());
                };
                let wire=p.encode().ok_or("proof wire cap")?;
                eprintln!("producer_sudoku={:?} work={:?} wire_bytes={}",r.status,r.work,wire.len());
                std::io::stdout().lock().write_all(&wire).map_err(|e|e.to_string())?;
            }
        }
        "export-chess-proof"|"verify-chess-proof"=>{
            use sl_game_kernel::{chess_proof,uci,chess_geometry::GeometryChess};
            let depth:u16=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid depth")?;
            if depth>chess_proof::MAX_DEPTH{return Err("proof depth cap".into());}
            let budget:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
            let words:Vec<_>=args[3..].iter().map(String::as_str).collect();
            let state=if words.is_empty(){HistoryChess::start()}else{uci::position(&words)?};
            if cmd=="verify-chess-proof"{
                let v=chess_proof::receive(&mut std::io::stdin().lock(),&state,depth,usize::try_from(budget).unwrap_or(usize::MAX)).map_err(|e|e.to_string())?;
                println!("verified_chess_value={v} depth={depth}");
            }else{
                let mut d=Dag::with_resources(GeometryChess::new(state.clone()),depth,limits,resources)?;
                d.configure_scratch(scratch);d.configure_proof_order(proof_scans);d.refine(budget);
                let p=d.value_proof(chess_proof::MAX_NODES).ok_or("concrete chess proof unresolved")?;
                chess_proof::write(&mut std::io::stdout().lock(),&state,depth,&p).map_err(|e|e.to_string())?;
                eprintln!("producer_chess_value={} depth={depth}",p.value);
            }
        }
        "chess-proof"=>{
            use sl_game_kernel::{chess_geometry::GeometryChess,dag::verify_value};
            let depth:u16=args.get(1).ok_or(usage)?.parse().map_err(|_|"invalid depth")?;
            if depth>12{return Err("depth must be <=12".into());}
            let steps:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid steps")?;
            let proof_nodes:usize=args.get(3).ok_or(usage)?.parse().map_err(|_|"invalid proof budget")?;
            let state=if args.len()>4{HistoryChess::from_fen(&args[4..].join(" "))?}else{HistoryChess::start()};
            let state=GeometryChess::new(state);
            let mut d=Dag::with_resources(state.clone(),depth,limits,resources)?;
            d.configure_scratch(scratch);d.configure_proof_order(proof_scans);d.refine(steps);
            let graph=d.audit_graph(proof_nodes,proof_nodes)?;
            println!("graph_audit_detached_exact={graph} bounds={:?} stop={:?}",d.bounds(),d.last_stop());
            if let Some(p)=d.value_proof(proof_nodes){
                if !verify_value(&state,depth,&p,proof_nodes){return Err("signed proof replay refused".into());}
                println!("verified_chess_value={} depth={depth}",p.value);
            }else{println!("chess_proof=unresolved");}
        }
        "sudoku"=>{
            let digits=args.get(1).ok_or(usage)?.as_bytes();
            if digits.len()!=81||!digits.iter().all(u8::is_ascii_digit){return Err("expected 81 ASCII digits".into());}
            let clues:Vec<usize>=digits.iter().map(|d|usize::from(*d-b'0')).collect();
            let budget:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid node budget")?;
            let read_budget=|i:usize|->Result<u64,String>{args.get(i).map_or(Ok(0),|v|v.parse().map_err(|_|"invalid acquisition budget".into()))};
            let r=sl_sudoku::solve_conditioned(3,&clues,budget,read_budget(3)?,read_budget(4)?,read_budget(5)?)
                .map_err(|e|format!("{e:?}"))?;
            for w in &r.witnesses{
                if !sl_sudoku::verify(3,&clues,w){return Err("independent witness rejection".into());}
                println!("solution={}",w.iter().map(|v|char::from(b'0'+*v as u8)).collect::<String>());
            }
            println!("sudoku_status={:?} witnesses={} metrics={:?}",r.status,r.witnesses.len(),r.metrics);
            // Owner has separate node/field/projection/conditional budgets;
            // graph quota is not advertised as an exact-cover memory bound.
        }
        "sudoku-reference"=>{
            let chars=args.get(1).ok_or(usage)?.as_bytes();
            if chars.len()!=81 || !chars.iter().all(u8::is_ascii_digit){return Err("expected 81 ASCII digits".into());}
            let mut cells=[0;81];for (i,c) in chars.iter().enumerate(){cells[i]=*c-b'0';}
            let s=Sudoku::new(cells).ok_or("invalid givens")?;
            let budget:u64=args.get(2).ok_or(usage)?.parse().map_err(|_|"invalid budget")?;
            let mut f=Dag::with_resources(s,81,limits,resources)?;f.configure_scratch(scratch);f.configure_proof_order(proof_scans);f.refine(budget);
            println!("existential_bounds={:?} stop={:?} meter={:?}",f.bounds(),f.last_stop(),f.meter());
            if let Some(m)=f.certified(){println!("certified_horizon_assignment={:?}",m);}
            else{println!("certified_horizon_assignment=unresolved");}
            if f.bounds().lower()==1 {
                // Reopen only if an exact value survived but the concrete
                // witness was evicted; use the same total acquisition budget.
                while f.certified_leaf().is_none() && f.meter().steps<budget {
                    let Some(expected)=f.reopen_exact_successor() else{break;};
                    let remaining=budget.saturating_sub(f.meter().steps);
                    f.refine(remaining);
                    if f.bounds().lower()>expected||f.bounds().upper()<expected{
                        return Err("reopened witness value mismatch".into());
                    }
                    if !f.bounds().is_exact(){break;}
                }
                if let Some(w)=f.certified_leaf(){
                    if w.cells().iter().any(|v|*v==0){return Err("incomplete solution witness".into());}
                    println!("solution={}",w.cells().iter().map(|v|char::from(b'0'+*v)).collect::<String>());
                }else{println!("solution_witness=deferred");}
            }
        }
        _=>return Err(usage.into())
    }
    Ok(())
}
