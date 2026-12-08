"""Optional local rules-only GTP differential. Not run by the host gate.
Requires an explicitly supplied CPU KataGo command/config/model; do not
invoke an unadmitted Vulkan/OpenCL/CUDA backend. No genmove or training.
KataGo GTP extensions: https://github.com/lightvector/KataGo/blob/master/docs/GTP_Extensions.md
Rules: https://lightvector.github.io/KataGo/rules.html
"""
import argparse,json,os,random,select,signal,subprocess,tempfile,time
from pathlib import Path
RULES={"ko":"POSITIONAL","scoring":"AREA","suicide":False,"tax":"NONE",
       "hasButton":False,"whiteHandicapBonus":"0","friendlyPassOk":False}
COLS="ABCDEFGHJKLMNOPQRST"
class GTP:
    def __init__(self,argv,deadline):
        self.err=tempfile.TemporaryFile()
        try:
            self.p=subprocess.Popen(argv,stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                stderr=self.err,start_new_session=True,bufsize=0)
        except BaseException:
            self.err.close();raise
        self.deadline=deadline;self.buf=b"";self.id=0
    def close(self):
        try:os.killpg(self.p.pid,signal.SIGKILL)
        except ProcessLookupError:pass
        self.p.wait();self.err.close()
        self.p.stdin.close();self.p.stdout.close()
    def command(self,cmd):
        self.id+=1
        self.p.stdin.write(f"{self.id} {cmd}\n".encode());self.p.stdin.flush()
        while b"\n\n" not in self.buf:
            remaining=self.deadline-time.monotonic()
            if remaining<=0 or not select.select([self.p.stdout],[],[],remaining)[0]:
                raise TimeoutError(f"global GTP differential deadline at {cmd}")
            data=os.read(self.p.stdout.fileno(),65536)
            if not data:raise RuntimeError(f"GTP EOF at {cmd}")
            self.buf+=data.replace(b"\r",b"")
            if len(self.buf)>1048576:raise RuntimeError("oversized GTP response")
        raw,self.buf=self.buf.split(b"\n\n",1)
        head,*tail=raw.decode().splitlines()
        prefix=head[:1];rest=head[1:].split(None,1)
        if prefix not in ("=","?") or not rest or rest[0]!=str(self.id):
            raise RuntimeError(f"bad GTP response: {raw!r}")
        return prefix=="=","\n".join(rest[1:]+tail).strip()
    def require(self,cmd):
        ok,text=self.command(cmd)
        if not ok:raise RuntimeError(f"{cmd}: {text}")
        return text
def main():
    p=argparse.ArgumentParser()
    p.add_argument("--dashi",type=Path,required=True,help="exact host-accepted sl-game-kernel binary")
    p.add_argument("--seconds",type=int,default=90)
    p.add_argument("--cpu-backend-confirmed",action="store_true",required=True,
                   help="explicit CPU-only KataGo configuration; no GPU use")
    p.add_argument("katago",nargs=argparse.REMAINDER,help="-- executable gtp -config CPU_CONFIG -model MODEL")
    a=p.parse_args()
    if not 1<=a.seconds<=90:raise ValueError("deadline must be 1..90 seconds")
    cmd=a.katago[1:] if a.katago[:1]==["--"] else a.katago
    if not cmd:raise ValueError("explicit KataGo argv required")
    end=time.monotonic()+a.seconds
    engines=[];cases=0;positions=0;scores=0;rng=random.Random(369)
    try:
        d=GTP([str(a.dashi.resolve(strict=True)),"gtp","1","0"],end);engines.append(d)
        k=GTP(cmd,end);engines.append(k)
        for e in engines:
            assert e.require("protocol_version")=="2"
        k.require("kata-set-rules "+json.dumps(RULES,separators=(",",":")))
        actual=json.loads(k.require("kata-get-rules"))
        if any(actual.get(key)!=v for key,v in RULES.items()):
            raise RuntimeError(f"rules mismatch {actual!r}")
        for n in (5,9,19):
            for e in engines:
                e.require(f"boardsize {n}");e.require("clear_board");e.require("komi 0.5")
            log=[];passes=0
            for ply in range(12):
                if passes==2:break
                c="b" if ply%2==0 else "w"
                all_moves=[f"{x}{y}" for x in COLS[:n] for y in range(1,n+1)]
                # Full inventory on 5x5; deterministic sample on larger boards.
                candidates=all_moves if n==5 else rng.sample(all_moves,min(40,len(all_moves)))
                candidates=list(dict.fromkeys(candidates+[v for _,v in log if v!="pass"]+["pass"]))
                legal=[]
                for m in candidates:
                    outcomes=[e.command(f"play {c} {m}")[0] for e in engines];cases+=1
                    if outcomes[0]!=outcomes[1]:
                        raise AssertionError(f"legality disagreement n={n} log={log} move={c} {m} outcomes={outcomes}")
                    if outcomes[0]:
                        legal.append(m)
                        for e in engines:e.require("undo")
                positions+=1
                placements=[m for m in legal if m!="pass"]
                m=rng.choice(placements) if placements else "pass"
                for e in engines:e.require(f"play {c} {m}")
                log.append((c,m));passes=passes+1 if m=="pass" else 0
            while passes<2:
                c="b" if len(log)%2==0 else "w"
                for e in engines:e.require(f"play {c} pass")
                log.append((c,"pass"));passes+=1
            outcomes=[e.require("final_score") for e in engines]
            def value(x):
                if x in ("0","draw","jigo"):return 0.0
                side,amount=x.split("+",1)
                if side not in ("B","W"):raise ValueError("nonnumeric score")
                return (1 if side=="B" else -1)*float(amount)
            if value(outcomes[0])!=value(outcomes[1]):
                # Keep raw-area score mismatch separate from legality:
                # GTP final_score may apply an engine's adjudication.
                raise AssertionError(f"score disagreement n={n} log={log} scores={outcomes}")
            scores+=1
            print(json.dumps({"board":n,"positions":positions,"legality_checks":cases,
                "score_checks":scores}),flush=True)
        print(json.dumps({"status":"PASS_GO_GTP_RULES","positions":positions,
            "legality_checks":cases,"score_checks":scores,"rules":actual}),flush=True)
    except TimeoutError as e:
        print(json.dumps({"status":"INCOMPLETE_DEADLINE","positions":positions,
            "legality_checks":cases,"score_checks":scores,"reason":str(e)}),flush=True)
        raise
    finally:
        for e in reversed(engines):e.close()
if __name__=="__main__":main()
