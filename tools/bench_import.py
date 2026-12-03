"""Bulk indexing via the packaged app; always uses the disposable QA vault."""
import json
import os
import shutil
import statistics
import time
from pathlib import Path

# Mots de passe des coffres de test jetables (10 caractères minimum depuis Ka).
TEST_PASSWORD = "0042" * 3


def bulk(page,call,tmp,root):
    import psutil
    size=int(os.environ["COFFRE_QA_CHUNKS"])
    assert size in (1000,10000)
    exe=Path(os.environ["COFFRE_TEST_EXE"]).resolve()
    app=next(p for p in psutil.Process().children() if Path(p.exe()).resolve()==exe)
    out=root/".build/bench-speed"/f"bulk_{size}.json"
    path=call("inspect")["path"]
    sid=call("create",path=path,password=TEST_PASSWORD)["session"]
    models=tmp/"packs"
    for key in ("search","entities"):
        shutil.copytree(root/".build/models"/key,models/key,copy_function=os.link)
    call("import_models",path=str(models))
    fixture=tmp/f"lot-{size}.md"
    fixture.write_text("\n\n".join(f"Compte rendu fictif numéro {i}. Lina Morin suit le dossier Rive {i}." for i in range(size)),encoding="utf8")
    start=time.perf_counter()
    added=call("import",session=sid,paths=[str(fixture)])
    ingest=time.perf_counter()-start
    assert added["added"]==1
    item=call("list",session=sid)[0]["id"]
    assert len(call("document",session=sid,id=item)["passages"])==size
    page.evaluate("""() => { window.bulkGaps=[]; let t=performance.now(); window.bulkTimer=setInterval(()=>{
        const now=performance.now();window.bulkGaps.push(now-t);t=now;
    },100) }""")
    start=time.perf_counter();batches=0;peak=0;latencies=[]
    while True:
        before=time.perf_counter()
        more=call("work",session=sid)
        latencies.append(time.perf_counter()-before)
        if not more:break
        batches+=1
        if batches==1 or batches%10==0:
            memory=0
            for p in [app,*app.children(recursive=True)]:
                try:memory+=p.memory_info().rss
                except psutil.NoSuchProcess:pass
            peak=max(peak,memory)
        if batches%100==0:print(f"{size} extraits, lot {batches}",flush=True)
    indexed=time.perf_counter()-start
    gaps=page.evaluate("() => {clearInterval(window.bulkTimer);return window.bulkGaps}")
    call("lock",session=sid)
    sid=call("unlock",path=path,password=TEST_PASSWORD)["session"]
    duplicate=call("import",session=sid,paths=[str(fixture)])
    assert duplicate["duplicates"]==1 and len(call("document",session=sid,id=item)["passages"])==size
    result=dict(chunks=size,import_s=ingest,index_s=indexed,batches=batches,median_batch_s=statistics.median(latencies),
        p95_batch_s=sorted(latencies)[int(.95*(len(latencies)-1))],sampled_sum_rss_mb=round(peak/1e6),
        webview_timer_max_gap_ms=max(gaps,default=None),duplicate_after_reopen=duplicate["duplicates"])
    out.write_text(json.dumps(result,indent=2),encoding="utf8")
    print(json.dumps(result),flush=True)


def robustness(page,call,tmp,root):
    import psutil
    import wave
    from reportlab.pdfgen.canvas import Canvas
    from examen_preuves import ROOT as fixture_root
    app=next(p for p in psutil.Process().children() if Path(p.exe()).resolve()==Path(os.environ["COFFRE_TEST_EXE"]).resolve())
    app.cpu_affinity(app.cpu_affinity()[:2])
    sid=call("create",path=call("inspect")["path"],password=TEST_PASSWORD)["session"]
    src=tmp/"packs"/"voice_hq"
    shutil.copytree(root/"Livraison/Modeles/voice_hq",src,copy_function=os.link)
    call("import_models",path=str(src.parent))
    bad=tmp/"endommagé.pdf";bad.write_bytes(b"%PDF-1.4\ninvalid xref")
    pdf=tmp/"registre.pdf";canvas=Canvas(str(pdf),invariant=True)
    for i in range(512):
        canvas.drawString(72,720,f"Registre fictif, page {i+1}. Releve de la parcelle {147+i}.")
        canvas.showPage()
    canvas.save()
    audio=tmp/"journal.wav"
    with wave.open(str(next(fixture_root.rglob("promesse.wav"))),"rb") as source,wave.open(str(audio),"wb") as dst:
        dst.setparams(source.getparams())
        voice=source.readframes(source.getnframes())
        minute=source.getframerate()*source.getnchannels()*source.getsampwidth()*60
        block=voice+bytes(minute-len(voice))
        for _ in range(60):dst.writeframesraw(block)
    results={}
    for f in (bad,pdf,audio):
        old={r["id"] for r in call("list",session=sid)}
        start=time.perf_counter()
        assert call("import",session=sid,paths=[str(f)])["added"]==1
        call("work",session=sid)
        row=next(r for r in call("list",session=sid) if r["id"] not in old)
        parts=call("document",session=sid,id=row["id"])["passages"]
        workers=[p for p in app.children(recursive=True) if "ka-worker" in p.name().lower()]
        results[f.name]=dict(status=row["status"],error=row["error"],seconds=time.perf_counter()-start,
            bytes=f.stat().st_size,chunks=len(parts),pages=len({p["page"] for p in parts if p["page"]}),
            latest_audio_s=max((p["end"] for p in parts),default=0),
            peak_worker_mb=max((p.memory_info().peak_wset/1e6 for p in workers),default=None))
        (root/".build/bench-speed"/"robustness-progress.json").write_text(json.dumps(results,indent=2,ensure_ascii=False),encoding="utf8")
        print(json.dumps(results[f.name]),flush=True)
    assert results[bad.name]["status"]=="error"
    assert results[pdf.name]["pages"]==512
    assert results[audio.name]["latest_audio_s"]>3500
    (root/".build/bench-speed"/"robustness.json").write_text(json.dumps(results,indent=2,ensure_ascii=False),encoding="utf8")
