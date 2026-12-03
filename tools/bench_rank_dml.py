"""Check actual operator placement in a disposable DirectML environment."""
import json
import statistics
import sys
import time
from collections import Counter
from pathlib import Path
import onnxruntime as ort
from tokenizers import Tokenizer
import worker
from examen_preuves import build

root=Path(__file__).resolve().parents[1]
out=root/".build/bench-speed"
key=sys.argv[1]
pack=root/{"bge":".build/models/rank","horizon":".build/bench-models/rank-horizon","lupe":".build/bench-models/lupe"}[key]
config=ort.SessionOptions()
config.enable_mem_pattern=False
config.enable_profiling=True
config.profile_file_prefix=str(out/f"placement_{key}")
config.intra_op_num_threads=6
start=time.perf_counter()
session=ort.InferenceSession(str(pack/"onnx/model_quantized.onnx"),sess_options=config,
                             providers=["DmlExecutionProvider","CPUExecutionProvider"])
tokenizer=Tokenizer.from_file(str(pack/"tokenizer.json"))
tokenizer.enable_truncation(max_length=512)
tokenizer.enable_padding(pad_id=tokenizer.token_to_id("<pad>") or 0)
worker.onnx_model=lambda _: (session,tokenizer)
load=time.perf_counter()-start
facts,questions=build()
samples=[];order=[]
for _ in range(3):
    for q in questions[:3]:
        texts=[f["passage"] for f in facts if f["value"] is not None][:20]
        begin=time.perf_counter()
        scores=worker.inference({"op":"rank","question":q["question"],"texts":texts},pack)
        samples.append(time.perf_counter()-begin)
        assert len(scores)==len(texts)
        order.append(sorted(range(len(scores)),key=lambda i:-scores[i])[:8])
trace=Path(session.end_profiling())
providers=Counter(e["args"]["provider"] for e in json.loads(trace.read_bytes()) if e.get("args",{}).get("provider"))
result=dict(providers=providers,load_s=load,median_s=statistics.median(samples),runs_s=samples,order=order)
(out/f"rank_dml_{key}.json").write_text(json.dumps(result,indent=2))
print(json.dumps({k:v for k,v in result.items() if k not in ("order","runs_s")}))
