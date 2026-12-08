"""Linux local subprocess admission. Hard per-process virtual address/output
bounds, not physical RSS, group aggregate or GPU memory. No CI/device dispatch.
"""
import os
import signal
import shutil
import subprocess
import tempfile
from dataclasses import dataclass

@dataclass(frozen=True)
class Result:
    code: int
    stdout: bytes
    stderr: bytes

class Deadline(RuntimeError):
    pass

def run_bounded(args, *, cwd=None, data=None, seconds=90, address_bytes=2*1024**3,
                output_bytes=64*1024**2, env=None):
    if seconds <= 0 or address_bytes <= 0 or output_bytes <= 0:
        raise ValueError('positive bounds required')
    prlimit = shutil.which('prlimit')
    if not prlimit:
        raise RuntimeError('Linux prlimit required; no unbounded fallback')
    command = [prlimit, f'--as={address_bytes}:{address_bytes}',
               f'--fsize={output_bytes}:{output_bytes}', '--', *map(str,args)]
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        p = subprocess.Popen(command, cwd=cwd, env=env, stdin=subprocess.PIPE,
                             stdout=out, stderr=err, start_new_session=True)
        try:
            p.communicate(data, timeout=seconds)
        except BaseException as exc:
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            p.communicate()
            if isinstance(exc, subprocess.TimeoutExpired):
                raise Deadline('subprocess deadline; process group killed') from exc
            raise
        out.seek(0); err.seek(0)
        return Result(p.returncode, out.read(output_bytes+1), err.read(output_bytes+1))

if __name__=='__main__':
    import sys
    py=sys.executable
    def child(code,**kwargs):
        return run_bounded([py,'-S','-c',code],**kwargs)
    r=child('print("ok")',address_bytes=128*1024**2)
    assert r.code==0 and r.stdout==b'ok\n'
    r=child('import resource; print(resource.getrlimit(resource.RLIMIT_AS))',address_bytes=128*1024**2)
    assert r.stdout==b'(134217728, 134217728)\n'
    r=child('try:\n bytearray(256*1024**2)\nexcept MemoryError:\n print("refused")',address_bytes=128*1024**2)
    assert r.code==0 and r.stdout==b'refused\n'
    r=child('import os; os.write(1,b"x"*8192); os.write(1,b"x")',output_bytes=4096)
    assert r.code!=0 and len(r.stdout)==4096
    try:child('import time; time.sleep(10)',seconds=.1)
    except Deadline:pass
    else:raise AssertionError('deadline did not fire')
    print('PASS_HOST_GUARD: normal output, exact AS limit, over-limit allocation, output limit, deadline')
