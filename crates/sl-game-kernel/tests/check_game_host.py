"""Local host acceptance driver. No CI, Vulkan device or external network.
Dependencies must already be available to cargo --offline.
Each subprocess has its own 90-second deadline and process-group retirement.
"""
import os, sys, pathlib, json, shutil
from host_guard import run_bounded
root=pathlib.Path(__file__).resolve().parents[1]
manifest=root/"Cargo.toml"
donor=root.parent/"sl-sudoku"/"Cargo.toml"
runtime_as=int(os.environ.get("DASHI_GAME_HOST_AS_BYTES",2*1024**3))
build_as=int(os.environ.get("DASHI_GAME_BUILD_AS_BYTES",8*1024**3))
if os.environ.get("CARGO_TARGET_DIR"):
    raise RuntimeError("run with default target directory for pinned binary path")
if not shutil.which("cargo") or not shutil.which("rustc"):
    raise RuntimeError("native toolchain unavailable; no acceptance")
def run(name,args,data=None,expect_failure=False):
    result=run_bounded(args,data=data,cwd=root,seconds=90,
                       address_bytes=build_as if str(args[0])=="cargo" else runtime_as)
    out,err=result.stdout,result.stderr
    print(json.dumps({"case":name,"exit":result.code}),file=sys.stderr,flush=True)
    if expect_failure:
        if result.code!=1 or b"Error:" not in err or b"panicked" in err:
            raise RuntimeError(name+" did not reject via ordinary Result error")
        return out
    if result.code!=0:raise RuntimeError(name+"\n"+out.decode(errors="replace")+"\n"+err.decode(errors="replace"))
    return out
run("host-guard-controls",[sys.executable,root/"tests/host_guard.py"])
run("sudoku-owner-tests",["cargo","test","--offline","--manifest-path",donor])
run("game-tests",["cargo","test","--offline","--manifest-path",manifest])
run("release",["cargo","build","--offline","--release","--manifest-path",manifest])
bin=root/"target/release/sl-game-kernel"
assert b"197281" in run("perft-start-4",[bin,"perft","4"])
sol="".join(str((i//9*3+i//27+i%9)%9+1) for i in range(81))
assert b"sudoku_status=Unique" in run("sudoku-unique",[bin,"sudoku",sol,"10000"])
multi="".join("0" if c in "12" else c for c in sol)
assert b"sudoku_status=Multiple" in run("sudoku-two-witness",[bin,"sudoku",multi,"10000"])
for name,clues,expected in [("unique",sol,b"Unique"),("multiple",multi,b"Multiple"),("unsat","11"+sol[2:],b"Unsatisfiable")]:
    proof=run("sudoku-proof-"+name,[bin,"sudoku-certified",clues,"10000"])
    assert proof and b"verified_sudoku="+expected in run("sudoku-replay-"+name,[bin,"verify-sudoku",clues,"100000"],proof)
    run("sudoku-truncated-"+name,[bin,"verify-sudoku",clues,"100000"],proof[:-1],expect_failure=True)
assert b"verified_chess_value=" in run("signed-chess-proof",[bin,"chess-proof","1","10000","10000"])
query=["startpos","moves","e2e4","e7e5"]
cp=run("chess-proof-export",[bin,"export-chess-proof","1","10000"]+query)
assert cp[:4]==b"DCP1"
assert b"verified_chess_value=" in run("chess-proof-wire",[bin,"verify-chess-proof","1","100000"]+query,cp)
run("chess-proof-wrong-query",[bin,"verify-chess-proof","1","100000","startpos"],cp,expect_failure=True)
run("chess-proof-truncated",[bin,"verify-chess-proof","1","100000"]+query,cp[:-1],expect_failure=True)
run("chess-proof-zero-budget",[bin,"verify-chess-proof","1","0"]+query,cp,expect_failure=True)
locked="4k3/8/8/p1p1p1p1/PpPpPpPp/1P1P1P1P/8/4K3 w - - 0 1"
assert b"closure=768" in run("locked-pawn-closure",[bin,"dead-board","2000",locked])
dc=run("dead-proof-export",[bin,"export-dead-proof","2000",locked])
assert dc[:4]==b"DCD1" and len(dc)==77+768*68
assert b"verified_board_geometry=dead" in run("dead-proof-replay",[bin,"verify-dead-proof","10000",locked],dc)
bad=dc[:73]+(767).to_bytes(4,"little")+dc[145:]
run("dead-proof-omitted-member",[bin,"verify-dead-proof","10000",locked],bad,expect_failure=True)
run("dead-proof-budget",[bin,"verify-dead-proof","1",locked],dc,expect_failure=True)
run("terminal-receiver-model",[sys.executable,root/"tests/check_terminal_receivers_model.py"])
run("board-wire-model",[sys.executable,root/"tests/check_game_wire_model.py"])
fen="4k3/8/8/8/8/8/8/4K3 w - - 0 1"
assert b"board_geometry=dead" in run("board-closure",[bin,"dead-board","20000",fen])
assert b"cooperative_mate" in run("mate-rank",[bin,"mate-reach","1",fen])
uci=run("uci-stop",[bin,"uci"],b"uci\nisready\nposition startpos moves e2e4\ngo depth 2 nodes 10000\nstop\nquit\n")
assert b"uciok" in uci and b"readyok" in uci
moves=[s.split()[1] for s in uci.splitlines() if s.startswith(b"bestmove ")]
legal={f"{f}7{f}{r}".encode() for f in "abcdefgh" for r in (5,6)}|{b"b8a6",b"b8c6",b"g8f6",b"g8h6"}
assert len(moves)==1 and moves[0] in legal
frames=run("compact-frames",[bin,"delta-frames","0123456789abcdef0123456789abcdef","e2e4","e7e5","undo","undo"])
assert b"validated_frames=5" in run("frame-replay",[bin,"verify-frames"],frames)
raster=run("native-raster",[bin,"tile-stream"],frames)
record=4+16+1024+16384*4
assert len(raster)==5*record and all(raster[i:i+4]==b"DGR1" for i in range(0,len(raster),record))
out=root/"target/game-raster-acceptance.dgr"
out.write_bytes(raster)
run("independent-model",[sys.executable,root/"tests/check_whole_game_cut.py"])
gtp=run("go-gtp", [bin,"gtp","1","2000"],b"1 protocol_version\n2 boardsize 3\n3 komi 0.5\n4 play b A3\n5 play b B3\n6 play w pass\n7 undo\n8 dashi_sgf\n9 quit\n")
assert b"=1 2\n\n" in gtp and b"?5 out of turn" in gtp and b";B[aa])" in gtp
proof=run("go-proof-export",[bin,"go-proof","quotient","3","0","1","2000","0","0"])
assert proof[:4]==b"DGP1"
assert b"verified_capture=0" in run("go-proof-replay",[bin,"verify-go-proof"],proof)
assert b"regional_envelope=" in run("go-envelope",[bin,"go-capture-envelope","3","0","1","2000","0","0"])
go_out=[]
for n in (3,9,19):
    seq=["1",str(n+1),str(n),"pass",str(n+2),"pass",str(2*n+1)]+["undo"]*7
    raw=run("go-native-raster-"+str(n),[bin,"go-tile-stream",str(n),"1"]+seq)
    record=64+16*n*n+1024*n*n
    assert len(raw)==15*record and all(raw[i:i+4]==b"DGR2" for i in range(0,len(raw),record))
    p=root/("target/go-raster-"+str(n)+".dgr");p.write_bytes(raw);go_out.append(str(p))
run("go-geometry-model",[sys.executable,root/"tests/check_go_p0_geometry_model.py"])
run("go-heat-model",[sys.executable,root/"tests/check_go_heat_model.py"])
run("go-raster-model",[sys.executable,root/"tests/check_go_raster_model.py"])
run("go-transition-model",[sys.executable,root/"tests/check_go_transition_model.py"])
run("go-first-event-model",[sys.executable,root/"tests/check_go_first_event_model.py"])
life_log=[]
for p in range(49):
    if p in (8,9,11,12):continue
    if life_log:life_log.append("pass")
    life_log.append(str(p))
life=run("go-life-proof",[bin,"go-proof","life-quotient","7","0","12","1","0"]+life_log)
assert life[:5]==b"DGP1\x02" and b"verified_capture=0" in run("go-life-replay",[bin,"verify-go-proof"],life)
run("go-life-legacy-tag-rejection",[bin,"verify-go-proof"],life[:4]+b"\x01"+life[5:],expect_failure=True)
print(json.dumps({"status":"PASS_GAME_HOST","gpu_executed":False,"raster_fixture":str(out),"go_raster_fixtures":go_out}))
