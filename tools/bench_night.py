"""Resume the local benchmark sequence; append one receipt per completed attempt."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import time
import msvcrt

ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/".build/bench-speed"
REPORT=ROOT/"docs/Rapport-nuit.md"
PY=ROOT/".build/bench-venv/Scripts/python.exe"
DML=ROOT/".build/bench-dml/Scripts/python.exe"
ALT=ROOT/".build/alt-lm/Scripts"

def trial(key,cmd,env=None,receipt=None,limit=3600):
    if shutil.disk_usage(ROOT).free < 25*1024**3:
        raise RuntimeError("Réserve disque insuffisante pour un nouvel essai")
    done=OUT/f"{key}.receipt.json"
    if done.exists():return
    if receipt and (OUT/receipt).exists():return
    log=OUT/f"{key}.log"
    started=time.monotonic()
    with log.open("w",encoding="utf8") as stream:
        process=subprocess.Popen(list(map(str,cmd)),cwd=ROOT,stdout=stream,stderr=subprocess.STDOUT,
            env={**os.environ,"PYTHONUTF8":"1","COFFRE_OFFLINE":"1",**(env or {})})
        try:code=process.wait(limit)
        except subprocess.TimeoutExpired:
            import psutil
            descendants=psutil.Process(process.pid).children(recursive=True)
            process.kill()
            for child in descendants:
                try:child.kill()
                except psutil.NoSuchProcess:pass
            process.wait()
            code="délai dépassé"
    last=log.read_text(encoding="utf8",errors="replace").strip().splitlines()[-3:]
    line=" ".join(last)[-900:]
    record={"code":code,"seconds":round(time.monotonic()-started,2),"result":line}
    if code==0:done.write_text(json.dumps(record,ensure_ascii=False),encoding="utf8")
    with REPORT.open("a",encoding="utf8") as f:
        f.write(f"\n- {key} · code {code} · {record['seconds']} s écoulées. {line}\n")
    print(key,record,flush=True)

def main():
    for backend in ("cpu","vulkan","cuda"):
        trial(f"memory-{backend}",[PY,"tools/bench_writer_context.py",backend,"8","--count","3"],receipt=f"context_{backend}_8_3.json")
    file=ROOT/".build/bench-models/litert-community/gemma-4-E2B-it.litertlm"
    for mode in ("on","off"):
        trial("litert-"+mode,[ALT/"litert-lm.exe","run",file,"--backend=gpu","--speculative-decoding="+mode,
            "--max-num-tokens=4096","--temperature=0","--prompt=Le tarif du projet Rive est 150 euros [P1]. Quel est son tarif ? Cite le passage."],limit=120)
    trial("openvino-gemma",[ALT/"python.exe","tools/bench_openvino.py"],limit=180)
    for key in ("horizon","lupe","bge"):
        trial("exam-"+key,[PY,"tools/bench_exam.py",key],receipt=f"exam_{key}.json")
    for key in ("horizon","lupe","bge"):
        trial("dml-"+key,[DML,"tools/bench_rank_dml.py",key],receipt=f"rank_dml_{key}.json",limit=300)
    for k in (4,8):
        trial(f"piaf-cuda-{k}",[PY,"tools/bench_writer_context.py","cuda",str(k)],receipt=f"context_cuda_{k}_18.json")
    env={"COFFRE_TEST_EXE":str(ROOT/".build/night-app/ka.exe")}
    for n in (1000,10000):
        trial(f"bulk-{n}",[PY,"tools/test_desktop.py"],{**env,"COFFRE_QA_SCENARIO":"bulk","COFFRE_QA_CHUNKS":str(n)},f"bulk_{n}.json",limit=7200)
    trial("robustness",[PY,"tools/test_desktop.py"],{**env,"COFFRE_QA_SCENARIO":"robustness"},"robustness.json",limit=3600)

if __name__=="__main__":
    with (OUT/"serial.lock").open("a+b") as lock:
        lock.seek(0);msvcrt.locking(lock.fileno(),msvcrt.LK_NBLCK,1)
        main()
