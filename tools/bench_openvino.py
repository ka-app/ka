"""Smoke-test the downloaded OpenVINO model on enumerated local hardware."""
from pathlib import Path
import time
import openvino as ov
import openvino_genai as genai
root=Path(__file__).resolve().parents[1]
print("Périphériques",ov.Core().available_devices,flush=True)
start=time.perf_counter()
pipe=genai.VLMPipeline(str(root/".build/bench-models/OpenVINO"),"CPU")
print("Chargement",round(time.perf_counter()-start,2),flush=True)
for _ in range(3):
    start=time.perf_counter()
    result=pipe.generate("Le tarif du projet Rive est de 150 euros [P1]. Quel est son tarif ? Cite le passage.",max_new_tokens=70,do_sample=False)
    print(round(time.perf_counter()-start,2),str(result),flush=True)
