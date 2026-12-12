"""Test B: exact homomorphic-operation counts and a cost model for the encrypted algorithms.

Every loop bound in server/src/bf.rs and server/src/dijkstra.rs depends only on |V| (and k),
never on encrypted data, so the operation counts below are exact functions of |V|. They follow
the encrypted code loop by loop (line references in the comments); the plaintext mirrors in
common/ are NOT used, because bf_normal still has the min(INF) clamp and the u == v relaxation
that the encrypted Bellman-Ford dropped.

Cost model ("work/span"): the code is a sequence of regions. A sequential region costs the sum of
its ops' latencies. A rayon region costs max(work x per-op throughput cost, span x latency), where
work is all ops in the region and span is the ops one rayon item runs in sequence.

Inputs : results/microbench/op_costs.csv (Test A), results/encrypted_runs/results*.csv (measured runs)
Outputs: results/model/{op_counts, predicted_time, model_validation, comparison_check}.csv
"""
import math
from collections import Counter, defaultdict
from pathlib import Path

import pandas as pd
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from paths import MICRO, MODEL, RUNS  # noqa: E402

SIZES = [4, 8, 12, 16, 25, 36, 64, 100, 256, 1024, 4096]
PHASES = ["init", "loop", "read", "route"]
COMPARISONS = {"lt16", "eq16_scalar", "eq8_scalar", "min16_scalar"}
EXPENSIVE = {"lt16", "eq16_scalar", "eq8_scalar", "min16_scalar", "add16", "add8",
             "select16", "select8", "select8_trivial"}  # carry-propagating / full-width PBS


def lg(m):
    return math.ceil(math.log2(m)) if m > 1 else 0


class Trace:
    """Collects regions: (phase, work Counter, span Counter, parallel?, repeats)."""

    def __init__(self):
        self.regions = []

    def seq(self, phase, ops, repeats=1):
        c = Counter(ops)
        self.regions.append((phase, c, c, False, repeats))

    def par(self, phase, work, span, repeats=1):
        self.regions.append((phase, Counter(work), Counter(span), True, repeats))

    def counts(self):
        out = defaultdict(Counter)
        for phase, work, _, _, rep in self.regions:
            for op, c in work.items():
                out[phase][op] += c * rep
        return out

    def time(self, lat, thr, use_parallel=True):
        t = defaultdict(float)
        for phase, work, span, par, rep in self.regions:
            if par and use_parallel:
                w = sum(c * thr[op] for op, c in work.items())
                s = sum(c * lat[op] for op, c in span.items())
                t[phase] += rep * max(w, s)
            else:
                t[phase] += rep * sum(c * lat[op] for op, c in work.items())
        return t


def scale(ops, k):
    return {op: c * k for op, c in ops.items()}


# ---------------------------------------------------------------- Bellman-Ford (server/src/bf.rs)
def bellman_ford(n, k, variant):
    tr = Trace()
    if variant in ("baseline", "rayon"):
        # relax_chain: for u != v: cand = d[u] + w[u][v]; better = cand.lt(dv); 2 selects
        item = scale({"add16": 1, "lt16": 1, "select16": 1, "select8": 1}, n - 1)
        if variant == "baseline":
            tr.seq("loop", scale(item, n), repeats=k)
        else:
            tr.par("loop", scale(item, n), item, repeats=k)
    else:  # tree: relax_tree
        cand = {"add16": 1, "min16_scalar": 1}  # (d[u] + w[u][v]).min(INF), par over u != v
        work = scale(cand, n - 1)
        span = dict(cand)
        m = n  # tournament over n candidates, ceil(log2 n) levels
        for _ in range(lg(n)):
            pairs = m // 2
            work = Counter(work) + Counter(scale({"lt16": 1, "select16": 1, "select8": 1}, pairs))
            span = Counter(span) + Counter({"lt16": 1, "select16": 1, "select8": 1})
            m = m - pairs
        tr.par("loop", scale(work, n), span, repeats=k)
    # read (sequential): cost += e_t[v].select(d[v], 0); no_route = cost.eq(INF);
    #                    cur += e_t[v].select(trivial v, trivial 0)
    tr.seq("read", {"select16": n, "add16": n, "eq16_scalar": 1, "select8_trivial": n, "add8": n})
    # route (sequential): k steps x n x (cur.eq(v), select(pred, 0), add)
    tr.seq("route", {"eq8_scalar": n, "select8": n, "add8": n}, repeats=k)
    return tr


# ---------------------------------------------------------- Oblivious Dijkstra (server/src/dijkstra.rs)
def or_tree(m, op):
    """or_tree over m values: m-1 ORs, ceil(log2 m) levels."""
    return {op: m - 1}, {op: lg(m)}


def dijkstra(n):
    tr = Trace()
    for _ in range(n - 1):
        # 1. keys: visited[v].select(visited_key, d[v]), par over v
        tr.par("loop", {"select16": n}, {"select16": 1})
        # argmin: tournament, one rayon region per level
        m = n
        while m > 1:
            pairs = m // 2
            tr.par("loop", scale({"lt16": 1, "select16": 1, "select8": 1}, pairs),
                   {"lt16": 1, "select16": 1, "select8": 1})
            m -= pairs
        # 2. sel[x] = u.eq(x), visited[x] |= sel[x]
        tr.par("loop", {"eq8_scalar": n}, {"eq8_scalar": 1})
        tr.par("loop", {"or_bool": n}, {"or_bool": 1})
        # 3. row[v] = or_tree(sel[x].if_then_zero(w[x][v]) for x): par over v
        ow, osp = or_tree(n, "or16")
        tr.par("loop", Counter({"if_then_zero16": n * n}) + Counter(scale(ow, n)),
               Counter({"if_then_zero16": n}) + Counter(osp))
        # 4. relax: cand = (best + row[v]).min(INF); better = cand.lt(d[v]); 2 selects
        tr.par("loop", scale({"add16": 1, "min16_scalar": 1, "lt16": 1, "select16": 1, "select8": 1}, n),
               {"add16": 1, "min16_scalar": 1, "lt16": 1, "select16": 1, "select8": 1})
    # read: cost = or_tree(e_t[v].if_then_zero(d[v])); no_route = cost.eq(INF); cur likewise (8-bit)
    for itz, orop in (("if_then_zero16", "or16"), ("if_then_zero8", "or8")):
        ow, osp = or_tree(n, orop)
        tr.par("read", Counter({itz: n}) + Counter(ow), Counter({itz: 1}) + Counter(osp))
    tr.seq("read", {"eq16_scalar": 1})
    # route: n-1 steps; each = or_tree(cur.eq(v).if_then_zero(pred[v]))
    ow, osp = or_tree(n, "or8")
    tr.par("route", Counter({"eq8_scalar": n, "if_then_zero8": n}) + Counter(ow),
           Counter({"eq8_scalar": 1, "if_then_zero8": 1}) + Counter(osp), repeats=n - 1)
    return tr


ALGOS = {
    "bf_base": lambda n: bellman_ford(n, n - 1, "baseline"),
    "bf_rayon": lambda n: bellman_ford(n, n - 1, "rayon"),
    "bf_tree": lambda n: bellman_ford(n, n - 1, "tree"),
    "dijkstra": dijkstra,
}


def load_costs():
    c = pd.read_csv(MICRO / "op_costs.csv")
    full = c[c["threads"] == c["threads"].max()]
    one = c[c["threads"] == 1]
    lat = dict(zip(full[full["mode"] == "latency"]["op"], full[full["mode"] == "latency"]["mean_s"]))
    thr = dict(zip(full[full["mode"] == "throughput"]["op"], full[full["mode"] == "throughput"]["mean_s"]))
    lat1 = dict(zip(one[one["mode"] == "latency"]["op"], one[one["mode"] == "latency"]["mean_s"])) if len(one) else None
    return lat, thr, lat1


def main():
    lat, thr, lat1 = load_costs()
    count_rows, pred_rows, check_rows = [], [], []
    for algo, build in ALGOS.items():
        for n in SIZES:
            tr = build(n)
            counts = tr.counts()
            for phase in PHASES:
                for op, c in sorted(counts[phase].items()):
                    count_rows.append((algo, n, phase, op, c))
            model = tr.time(lat, thr, use_parallel=True)
            serial = tr.time(lat, thr, use_parallel=False)
            single = tr.time(lat1, lat1, use_parallel=False) if lat1 else {}
            for phase in PHASES:
                pred_rows.append((algo, n, phase, model.get(phase, 0.0), serial.get(phase, 0.0),
                                  single.get(phase, float("nan")) if lat1 else float("nan")))
            comps = sum(c for ph in counts.values() for op, c in ph.items() if op in COMPARISONS)
            if algo == "dijkstra":
                expect, formula = (n - 1) * (5 * n - 1) + 1, "(V-1)(5V-1)+1 [paper]"
            else:
                expect, formula = (n - 1) * (2 * n * n + n) + 1, "(V-1)(2V^2+V)+1 [paper]"
            check_rows.append((algo, n, comps, expect, formula, comps == expect))

    pd.DataFrame(count_rows, columns=["algo", "V", "phase", "op", "count"]).to_csv(MODEL / "op_counts.csv", index=False)
    pred = pd.DataFrame(pred_rows, columns=["algo", "V", "phase", "pred_model_s", "pred_serial_s", "pred_1thread_s"])
    pred.to_csv(MODEL / "predicted_time.csv", index=False)
    pd.DataFrame(check_rows, columns=["algo", "V", "comparisons_counted", "comparisons_formula", "formula", "match"]) \
        .to_csv(MODEL / "comparison_check.csv", index=False)

    # Validation against the measured encrypted runs (same laptop)
    meas = []
    bf = pd.read_csv(RUNS / "results.csv")
    bf["algo"] = bf["variant"].map({0: "bf_base", 1: "bf_rayon", 2: "bf_tree"})
    dj = pd.read_csv(RUNS / "results_dijkstra.csv")
    dj["algo"] = "dijkstra"
    m = pd.concat([bf, dj])
    m = m[m["correct"]].groupby(["algo", "n"], as_index=False).mean(numeric_only=True)
    for _, r in m.iterrows():
        for phase, col in (("loop", "loop_ms"), ("read", "read_ms"), ("route", "route_ms"), ("total", "bf_ms")):
            p = pred[(pred.algo == r.algo) & (pred.V == r.n)]
            p = p if phase == "total" else p[p.phase == phase]
            ps = p["pred_model_s"].sum()
            ms = r[col] / 1000
            meas.append((r.algo, int(r.n), phase, round(ms, 3), round(ps, 3), round(ps / ms, 3) if ms else float("nan")))
    val = pd.DataFrame(meas, columns=["algo", "V", "phase", "measured_s", "predicted_s", "pred_over_meas"])
    val.to_csv(MODEL / "model_validation.csv", index=False)
    print(val[val.phase == "total"].to_string(index=False))


if __name__ == "__main__":
    main()
