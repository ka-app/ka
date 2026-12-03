"""Local llama.cpp memory and passage-count probes, using the original PIAF cases."""
import argparse
import json
import random
import shutil
import socket
import statistics
import subprocess
import time
import urllib.request
from contextlib import closing

import psutil
from bench_speed import CAND, OUT, ROOT, SEED, SYSTEM, overlap_candidates, questions, words


def gpu_used():
    if not shutil.which("nvidia-smi"):
        return None
    line = subprocess.check_output(["nvidia-smi","--query-gpu=memory.used",
        "--format=csv,noheader,nounits","-i","0"], text=True, timeout=10).strip()
    return int(line)


def measure(backend, limit, count, repeats):
    pool, picked = questions(18)
    cases = []
    for i, row in enumerate(picked[:count]):
        gold = None if i % 3 == 2 else random.Random(SEED+i).randrange(8)
        texts = overlap_candidates(pool,row,8)[:8 if gold is None else 7]
        if gold is not None:
            texts.insert(gold,row["context"])
        cases.append((row,gold,texts[:limit]))
    exe = ROOT/".build/bench-runtime"/backend/"llama-server.exe"
    model = CAND/"gemma/gemma-4-E2B-it-Q4_K_M.gguf"
    with closing(socket.socket()) as probe:
        probe.bind(("127.0.0.1",0))
        port=probe.getsockname()[1]
    base=f"http://127.0.0.1:{port}"
    before=gpu_used()
    start=time.monotonic()
    path=OUT/f"context_{backend}_{limit}_{count}.json"
    flags=["--ctx-size","4096","--parallel","1","--reasoning","off","--no-webui","--offline"]
    with path.with_suffix(".log").open("w",encoding="utf8") as log:
        proc=subprocess.Popen([str(exe),"--host","127.0.0.1","--port",str(port),*flags,"-m",str(model)],
                              cwd=exe.parent,stdout=log,stderr=subprocess.STDOUT)
        try:
            while time.monotonic()-start<150:
                if proc.poll() is not None:raise RuntimeError(f"Serveur arrêté ({proc.returncode})")
                try:
                    with urllib.request.urlopen(base+"/health",timeout=2) as r:r.read()
                    break
                except OSError:time.sleep(.15)
            else:raise TimeoutError("Chargement supérieur à 150 s")
            load=time.monotonic()-start
            process=psutil.Process(proc.pid)
            samples=[gpu_used()]
            rows=[]
            for rep in range(repeats):
                for row,gold,texts in cases:
                    context=[dict(id=f"P{j+1}",document="document",passage=t) for j,t in enumerate(texts)]
                    body=dict(model="local",temperature=0,max_tokens=240,cache_prompt=False,messages=[
                        dict(role="system",content=SYSTEM),dict(role="user",content=json.dumps(
                            dict(question=row["question"],passages=context),ensure_ascii=False))])
                    req=urllib.request.Request(base+"/v1/chat/completions",json.dumps(body).encode(),
                                               {"Content-Type":"application/json"})
                    begin=time.monotonic()
                    with urllib.request.urlopen(req,timeout=240) as r:result=json.load(r)
                    delay=time.monotonic()-begin
                    answer=result["choices"][0]["message"]["content"] or ""
                    supported=gold is not None and gold<limit
                    timing=result["timings"]
                    rows.append(dict(rep=rep,question=row["question"],gold=gold,supported=supported,
                        cited=supported and f"[P{gold+1}]" in answer,
                        expected=supported and any(" "+" ".join(words(a))+" " in " "+" ".join(words(answer))+" " for a in row["answers"]["text"]),
                        refused="PAS_TROUVE" in answer,seconds=delay,read_ms=timing["prompt_ms"],
                        write_ms=timing["predicted_ms"],answer=answer))
                samples.append(gpu_used())
            run=dict(backend=backend,load_s=round(load,2),peak_working_set_mb=round(process.memory_info().peak_wset/1e6),
                gpu_before_mib=before,gpu_samples_mib=samples,game_running=any(p.info["name"].lower() in
                ("wow.exe","wowclassic.exe") for p in psutil.process_iter(["name"]) if p.info["name"]),
                median_s=round(statistics.median(r["seconds"] for r in rows),3),
                read_ms=round(statistics.median(r["read_ms"] for r in rows)),write_ms=round(statistics.median(r["write_ms"] for r in rows)),
                supported=sum(r["supported"] for r in rows),cited=sum(r["cited"] for r in rows),
                expected=sum(r["expected"] for r in rows),refused_without_support=sum(r["refused"] and not r["supported"] for r in rows),
                total=len(rows),rows=rows)
            path.write_text(json.dumps(run,ensure_ascii=False,indent=2),encoding="utf8")
            print(json.dumps({k:v for k,v in run.items() if k!="rows"}))
        finally:
            proc.terminate()
            try:proc.wait(10)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()


if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("backend",choices=["cpu","cuda","vulkan"]);p.add_argument("limit",type=int,choices=[4,8])
    p.add_argument("--count",type=int,default=18);p.add_argument("--repeats",type=int,default=3)
    args=p.parse_args()
    measure(args.backend,args.limit,args.count,args.repeats)
