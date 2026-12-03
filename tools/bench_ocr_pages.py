"""Compare two offline readers on downloaded public pages with reference text."""
import io
import json
import statistics
import time
from collections import Counter

import numpy as np
import pyarrow.parquet as pq
from PIL import Image
from rapidocr import ModelType, OCRVersion, RapidOCR
from bench_speed import DATA, OUT, RES, characters, words
import worker


def samples():
    import pyarrow as pa
    for batch in pq.ParquetFile(DATA/"ocr-public.parquet").iter_batches(batch_size=1):
        row=pa.Table.from_batches([batch]).to_pylist()[0]
        if row["doc_type"] not in ("receipt","financial_table","photo_receipt"):continue
        yield row["doc_type"],row["gt_text"],Image.open(io.BytesIO(row["image"]["bytes"])).convert("RGB")
    for row in json.loads((DATA/"popp.json").read_text(encoding="utf-8-sig")):
        yield "manuscrit français",row["text"],Image.open(DATA/row["file"]).convert("RGB")


def main():
    options={"Global.use_cls":False,"Global.log_level":"error"}
    for part in ("Det","Rec"):
        options[part+".ocr_version"]=OCRVersion.PPOCRV6
        options[part+".model_type"]=ModelType.SMALL
    reader=RapidOCR(params=options)
    result={}
    for name,read in [("Tesseract",lambda im:" ".join(p["text"] for p in worker.tesseract_ocr(im,RES))),
                      ("Coffre intégré",lambda im:" ".join(p["text"] for p in worker.image_ocr(im,RES))),
                      ("PP-OCRv6 small",lambda im:" ".join(reader(np.asarray(im)).txts or []))]:
        groups={}
        for kind,gold,image in samples():
            start=time.perf_counter()
            text=read(image)
            end=time.perf_counter()
            expected,got=Counter(words(characters(gold))),Counter(words(characters(text)))
            group=groups.setdefault(kind,dict(matches=0,expected=0,predicted=0,times=[]))
            group["matches"]+=sum((expected & got).values())
            group["expected"]+=sum(expected.values());group["predicted"]+=sum(got.values())
            group["times"].append(end-start)
        for group in groups.values():
            group["median_s"]=statistics.median(group["times"])
            group["precision"]=group["matches"]/max(1,group["predicted"])
            group["recall"]=group["matches"]/max(1,group["expected"])
        result[name]=groups
        print(name,{k:round(v["recall"],3) for k,v in groups.items()},flush=True)
    (OUT/"ocr_public_integre.json").write_text(json.dumps(result,indent=2,ensure_ascii=False),encoding="utf8")


if __name__=="__main__":main()
