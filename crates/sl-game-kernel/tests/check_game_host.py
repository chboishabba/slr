"""Local host acceptance driver. No CI, Vulkan device or external network.
Dependencies must already be available to cargo --offline.
Each subprocess has its own 90-second deadline and process-group retirement.
"""
import os, sys, signal, subprocess, pathlib, json
root=pathlib.Path(__file__).resolve().parents[1]
manifest=root/"Cargo.toml"
donor=root.parent/"sl-sudoku"/"Cargo.toml"
def run(name,args,data=None,expect_failure=False):
    p=subprocess.Popen([str(a) for a in args],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,start_new_session=True,cwd=root)
    try:out,err=p.communicate(data,timeout=90)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid,signal.SIGKILL);p.communicate()
        raise RuntimeError(name+" timeout")
    print(json.dumps({"case":name,"exit":p.returncode}),file=sys.stderr,flush=True)
    if expect_failure:
        if p.returncode<=0:raise RuntimeError(name+" did not reject normally")
        return out
    if p.returncode!=0:raise RuntimeError(name+"\n"+out.decode(errors="replace")+"\n"+err.decode(errors="replace"))
    return out
run("sudoku-owner-tests",["cargo","test","--offline","--manifest-path",donor])
run("game-tests",["cargo","test","--offline","--manifest-path",manifest])
run("release",["cargo","build","--offline","--release","--manifest-path",manifest])
bin=root/"target/release/sl-game-kernel"
if os.environ.get("CARGO_TARGET_DIR"):
    raise RuntimeError("run with default target directory for pinned binary path")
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
locked="4k3/8/8/p1p1p1p1/PpPpPpPp/1P1P1P1P/8/4K3 w - - 0 1"
assert b"closure=768" in run("locked-pawn-closure",[bin,"dead-board","2000",locked])
run("terminal-receiver-model",[sys.executable,root/"tests/check_terminal_receivers_model.py"])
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
print(json.dumps({"status":"PASS_GAME_HOST","gpu_executed":False,"raster_fixture":str(out),"go_raster_fixtures":go_out}))
