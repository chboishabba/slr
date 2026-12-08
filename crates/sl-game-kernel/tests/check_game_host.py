"""Local host acceptance driver. No CI, Vulkan device or external network.
Dependencies must already be available to cargo --offline.
Each subprocess has its own 90-second deadline and process-group retirement.
"""
import os, sys, signal, subprocess, pathlib, json
root=pathlib.Path(__file__).resolve().parents[1]
manifest=root/"Cargo.toml"
donor=root.parent/"sl-sudoku"/"Cargo.toml"
def run(name,args,data=None):
    p=subprocess.Popen([str(a) for a in args],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,start_new_session=True,cwd=root)
    try:out,err=p.communicate(data,timeout=90)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid,signal.SIGKILL);p.communicate()
        raise RuntimeError(name+" timeout")
    print(json.dumps({"case":name,"exit":p.returncode}),file=sys.stderr,flush=True)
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
print(json.dumps({"status":"PASS_GAME_HOST","gpu_executed":False,"raster_fixture":str(out)}))
