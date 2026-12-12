"""Test C: are k = c*sqrt(|V|) relaxation rounds enough on a weighted grid? (plaintext)

A k-round Bellman-Ford-style algorithm returns the true shortest cost for (s, t) exactly when
SOME shortest s-t path has at most k hops. So per pair we record:
  hops_min   fewest hops over all shortest paths (decides whether k rounds give the right COST)
  hops_tie   hops of the path the repo's Dijkstra returns (common/src/dijkstra.rs tie-breaking:
             lowest index wins the argmin, a strictly smaller candidate replaces d[v])
"Our algorithm" is not in the repo yet, so there is no code formula for k to check against.

Grids: random 4-neighbour grids, undirected, weights uniform in 1..W with W = 20 (the max_cost the
client uses). Vertex id = row * cols + col. 200 grids per size; all (s, t) pairs on small grids,
500 random pairs on large ones. Plus one adversarial snake-corridor maze per size.
hops_min uses scipy's Dijkstra on lexicographic weights w*BIG + 1 (cost*BIG + hops, exact in
float64 here). hops_tie runs the repo's O(V^2) rule in numpy, so on grids with |V| >= 256 it is
computed on the first TIE_GRIDS grids only (it does not affect whether the cost is correct).

Output: results/plaintext/k_sufficiency.csv
"""
import math
from pathlib import Path

import numpy as np
import pandas as pd
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import dijkstra as sp_dijkstra
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from paths import PLAIN  # noqa: E402

W = 20
INF = (1 << 15) - 1          # common/src/graph.rs (working tree)
WALL = 1000                  # maze wall weight
SIDES = [3, 4, 6, 8, 10, 16, 32]
GRIDS = 200
MAX_PAIRS = 500
TIE_GRIDS = 3
CS = [1, 1.5, 2, 3]
rng = np.random.default_rng(50877)


def grid(rows, cols, weight_fn):
    n = rows * cols
    w = np.full((n, n), np.iinfo(np.int64).max // 4, dtype=np.int64)
    np.fill_diagonal(w, 0)
    for r in range(rows):
        for c in range(cols):
            v = r * cols + c
            if c + 1 < cols:
                w[v, v + 1] = w[v + 1, v] = weight_fn(r, c, "h")
            if r + 1 < rows:
                w[v, v + cols] = w[v + cols, v] = weight_fn(r, c, "v")
    return w


def dijkstra_dense(w, s, key_hops=False):
    """O(V^2) Dijkstra with the repo's tie-breaking. With key_hops, minimises (cost, hops)."""
    n = len(w)
    big = np.iinfo(np.int64).max // 4
    d = np.full(n, big, dtype=np.int64)
    hops = np.zeros(n, dtype=np.int64)
    d[s] = 0
    visited = np.zeros(n, dtype=bool)
    for _ in range(n - 1):
        key = np.where(d < big, d * (n + 1) + hops, big * 2) if key_hops else d.copy()
        key[visited] = np.iinfo(np.int64).max
        u = int(np.argmin(key))          # first minimum = lowest index, like the repo
        visited[u] = True
        if d[u] >= big:
            break
        row = w[u]
        ok = row < big
        cand = np.where(ok, d[u] + row, big)
        ch = hops[u] + 1
        if key_hops:
            better = ok & ((cand < d) | ((cand == d) & (ch < hops))) & ~visited
        else:
            better = ok & (cand < d)
        d = np.where(better, cand, d)
        hops = np.where(better, ch, hops)
    return d, hops


def pairs_for(n):
    allp = [(s, t) for s in range(n) for t in range(n) if s != t]
    if len(allp) <= MAX_PAIRS:
        return allp
    idx = rng.choice(len(allp), MAX_PAIRS, replace=False)
    return [allp[i] for i in idx]


def evaluate(w, pairs, tie=True):
    n = len(w)
    big = np.iinfo(np.int64).max // 4
    BIG = n + 1
    lex = np.where((w < big) & (w > 0), w * BIG + 1, 0).astype(np.float64)
    g = csr_matrix(lex)
    srcs = sorted({s for s, _ in pairs})
    dist = sp_dijkstra(g, directed=True, indices=srcs)
    row_of = {s: i for i, s in enumerate(srcs)}
    hmin = np.array([int(round(dist[row_of[s], t])) % BIG for s, t in pairs])
    htie = []
    if tie:
        by_src = {}
        for s, t in pairs:
            by_src.setdefault(s, []).append(t)
        for s, ts in by_src.items():
            d1, h_tie = dijkstra_dense(w, s)
            for t in ts:
                assert int(round(dist[row_of[s], t])) // BIG == d1[t]  # same shortest cost
            htie += [int(h_tie[t]) for t in ts]
    return hmin, np.array(htie)


def snake_maze(side):
    # Corridor: every row is open (weight 1); vertical links are walls except at alternating ends,
    # so the only cheap route from (0,0) to the last row zig-zags through all |V| vertices.
    def wf(r, c, d):
        if d == "h":
            return 1
        open_col = side - 1 if r % 2 == 0 else 0
        return 1 if c == open_col else WALL
    return grid(side, side, wf)


def main():
    rows = []
    for side in SIDES:
        n = side * side
        sq = math.sqrt(n)
        hmins, hties = [], []
        for gi in range(GRIDS):
            w = grid(side, side, lambda r, c, d: int(rng.integers(1, W + 1)))
            hmin, htie = evaluate(w, pairs_for(n), tie=(n < 256 or gi < TIE_GRIDS))
            hmins.append(hmin)
            hties.append(htie)
        hmin, htie = np.concatenate(hmins), np.concatenate(hties)
        row = {"case": "random", "side": side, "V": n, "grids": GRIDS, "pairs": len(hmin),
               "max_hops_min": int(hmin.max()), "max_hops_tie": int(htie.max()),
               "p99_hops_min": float(np.percentile(hmin, 99)),
               "manhattan_max": 2 * (side - 1),
               "inf_ok": (n - 1) * W < INF}
        for c in CS:
            k = math.ceil(c * sq)
            row[f"k_c{c}"] = k
            row[f"pct_ok_c{c}"] = 100 * float((hmin <= k).mean())
            row[f"pct_tie_ok_c{c}"] = 100 * float((htie <= k).mean())
        rows.append(row)
        print(f"random {side}x{side}: max hops {hmin.max()} (tie {htie.max()}), "
              + ", ".join(f"c={c}: {row[f'pct_ok_c{c}']:.2f}%" for c in CS))

        # adversarial maze, corner to opposite end of the corridor (and 500 random pairs)
        w = snake_maze(side)
        end = (side - 1) * side + (side - 1 if side % 2 == 1 else 0)
        hmin, htie = evaluate(w, [(0, end)])
        mrow = {"case": "maze_corner", "side": side, "V": n, "grids": 1, "pairs": 1,
                "max_hops_min": int(hmin.max()), "max_hops_tie": int(htie.max()),
                "p99_hops_min": float(hmin.max()), "manhattan_max": 2 * (side - 1),
                "inf_ok": (n - 1) * WALL < INF}
        hmin_all, _ = evaluate(w, pairs_for(n), tie=False)
        for c in CS:
            k = math.ceil(c * sq)
            mrow[f"k_c{c}"] = k
            mrow[f"pct_ok_c{c}"] = 100 * float((hmin_all <= k).mean())
            mrow[f"pct_tie_ok_c{c}"] = float("nan")
        mrow["corner_ok_c3"] = bool(hmin.max() <= math.ceil(3 * sq))
        rows.append(mrow)
        print(f"maze   {side}x{side}: corner-to-end hops {hmin.max()}, "
              + ", ".join(f"c={c}: {mrow[f'pct_ok_c{c}']:.1f}% of pairs" for c in CS))

    pd.DataFrame(rows).to_csv(PLAIN / "k_sufficiency.csv", index=False)


if __name__ == "__main__":
    main()
