"""Compare the numbers in two DCCs: every (refType, value, unit, U, k, p) found in
results and influence conditions. Handles si:real / si:realListXMLList and
expandedUnc / measurementUncertaintyUnivariate, so structurally different but
numerically identical certificates compare equal."""
import sys
from decimal import Decimal
from lxml import etree

NS = {"dcc": "https://ptb.de/dcc", "si": "https://ptb.de/si"}

def facts(path):
    t = etree.parse(path)
    out = []
    for q in t.xpath("//dcc:results//dcc:quantity | //dcc:influenceCondition", namespaces=NS):
        rt = q.get("refType") or ""
        for r in q.xpath(".//si:real", namespaces=NS):
            g = lambda x: (r.xpath(f"string({x})", namespaces=NS) or "").strip()
            u = g("si:expandedUnc/si:uncertainty") or g("si:measurementUncertaintyUnivariate/si:expandedMU/si:valueExpandedMU")
            k = g("si:expandedUnc/si:coverageFactor") or g("si:measurementUncertaintyUnivariate/si:expandedMU/si:coverageFactor")
            p = g("si:expandedUnc/si:coverageProbability") or g("si:measurementUncertaintyUnivariate/si:expandedMU/si:coverageProbability")
            out.append((rt, Decimal(g("si:value")), g("si:unit"), Decimal(u) if u else None, Decimal(k) if k else None, Decimal(p) if p else None))
        for r in q.xpath(".//si:realListXMLList", namespaces=NS):
            g = lambda x: (r.xpath(f"string({x})", namespaces=NS) or "").split()
            vals, units = g("si:valueXMLList"), g("si:unitXMLList")
            us = g(".//si:valueExpandedMUXMLList") or g(".//si:uncertaintyXMLList")
            ks, ps = g(".//si:coverageFactorXMLList"), g(".//si:coverageProbabilityXMLList")
            pick = lambda L, i: Decimal(L[i if len(L) > 1 else 0]) if L else None
            for i, v in enumerate(vals):
                out.append((rt, Decimal(v), units[i if len(units) > 1 else 0], pick(us, i), pick(ks, i), pick(ps, i)))
    return out

a, b = facts(sys.argv[1]), facts(sys.argv[2])
norm = lambda L: sorted((x[0], x[1].normalize(), x[2], x[3] and x[3].normalize(), x[4] and x[4].normalize(), x[5] and x[5].normalize()) for x in L)
A, B = norm(a), norm(b)
print(f"{len(A)} values in {sys.argv[1].split('/')[-1]}, {len(B)} in {sys.argv[2].split('/')[-1]}")
missing = [x for x in A if x not in B]
extra = [x for x in B if x not in A]
for x in A:
    print(("  MATCH  " if x in B else "  MISSING") + f"  {x[0]:<24} {x[1]} {x[2]}  U={x[3]} k={x[4]} p={x[5]}")
for x in extra:
    print(f"  EXTRA    {x[0]:<24} {x[1]} {x[2]}  U={x[3]} k={x[4]} p={x[5]}")
sys.exit(1 if missing else 0)
