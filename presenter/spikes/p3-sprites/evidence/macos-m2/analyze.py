import csv,statistics as st,sys
f_=sys.argv[1]
rows=list(csv.DictReader(open(f_+".detail.csv")))
def f(x):
    try: return float(x)
    except: return float("nan")
ms=[f(r["ms"]) for r in rows]
dt=[b-a for a,b in zip(ms,ms[1:])]
late=[i+1 for i,d in enumerate(dt) if d>25 and ms[i+1]>5000]
meas=[d for i,d in enumerate(dt) if ms[i+1]>5000]
print(f_,"frames",len(rows),"measured intervals",len(meas),"late>25ms:",len(late),"median dt",round(st.median(meas),2),"max dt",round(max(meas),1))
v=sorted(f(r["encode_ms"]) for r in rows[200:] if f(r["encode_ms"])==f(r["encode_ms"]))
print("  encode_ms median %.2f p95 %.2f p99 %.2f max %.2f"%(st.median(v),v[int(len(v)*.95)],v[int(len(v)*.99)],v[-1]))
