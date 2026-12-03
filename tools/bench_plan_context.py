"""Même texte inventé, même modèle et quatre configurations du serveur livré."""
import json
import secrets
import socket
import statistics
import subprocess
import time
import urllib.error
import urllib.request
from pathlib import Path

import psutil

ROOT = Path(__file__).resolve().parents[1]

def probe(device, window):
    model = next((ROOT/"Livraison/Modeles/gemma").glob("*.gguf"))
    exe = ROOT/".build/coffre-couleurs/resources"/("llama" if device=="cpu" else "llama-gpu")/"llama-server.exe"
    with socket.socket() as s:
        s.bind(("127.0.0.1",0))
        port=s.getsockname()[1]
    token=secrets.token_hex(24)
    proc=subprocess.Popen([str(exe),"-m",str(model),"--port",str(port),"--host","127.0.0.1",
        "--api-key",token,"--ctx-size",str(window),"--parallel","1","--offline","--no-webui","--reasoning","off",
        "--n-gpu-layers","0" if device=="cpu" else "99"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    def request(path, data=None):
        body=None if data is None else json.dumps(data,ensure_ascii=False).encode()
        req=urllib.request.Request(f"http://127.0.0.1:{port}/{path}",body,
            {"Authorization":"Bearer "+token,"Content-Type":"application/json"})
        with urllib.request.urlopen(req,timeout=180) as r:return json.load(r)
    try:
        start=time.monotonic()
        while time.monotonic()-start<120 and proc.poll() is None:
            try:request("health");break
            except OSError:time.sleep(.2)
        load=time.monotonic()-start
        pairs=[]
        for n in [1600,2400]:
            messages=[dict(role="system",content="Réponds à partir des sources avec une citation."),
                dict(role="user",content=json.dumps({"question":"Quel numéro figure sur le billet ?","passages":[
                    {"id":f"P{i+1}","document":"Atelier","passage":("Le colis passe du quai au dépôt. "*100)[:n]+" Le billet porte le numéro 318."} for i in range(8)]},ensure_ascii=False))]
            prompt=request("apply-template",{"messages":messages})["prompt"]
            tokens=len(request("tokenize",{"content":prompt,"parse_special":True,"add_special":False})["tokens"])
            elapsed=[];status=200
            for _ in range(3):
                t=time.monotonic()
                try:request("v1/chat/completions",dict(messages=messages,temperature=0,max_tokens=240,cache_prompt=False))
                except urllib.error.HTTPError as e:status=e.code;break
                elapsed.append(round(time.monotonic()-t,3))
            pairs.append(dict(chars=n,tokens=tokens,status=status,seconds=elapsed))
        gpu=int(subprocess.check_output(["nvidia-smi","--query-gpu=memory.used","--format=csv,noheader,nounits","-i","0"],text=True).strip())
        return dict(device=device,window=window,load_s=load,rss_peak_mib=psutil.Process(proc.pid).memory_info().peak_wset//2**20,
                    gpu_total_used_mib=gpu,results=pairs)
    finally:
        proc.terminate();proc.wait(timeout=30)

if __name__=="__main__":
    with (ROOT/".build/examen-plan-novembre/serveur-contextes.jsonl").open("x",encoding="utf8") as log:
        for device in ["cpu","gpu"]:
            for window in [4096,8192]:
                row=probe(device,window)
                print(row,flush=True)
                log.write(json.dumps(row)+"\n");log.flush()
                assert row["results"][0]["status"]==200 and row["results"][1]["status"]==(400 if window==4096 else 200)
