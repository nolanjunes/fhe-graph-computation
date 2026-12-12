"""Evaluation charts for the presentation (Tests A-E). Writes PNGs (200 dpi, 8x4.5 in = 1600x900) to figures/.

Same style and per-algorithm colours as scripts/plot_comparison.py. "Ours" (the grid-specialized
algorithm) is not in the repo yet; the charts mark where it will go instead of inventing numbers.

Usage: python scripts/plot_eval.py
"""
import math
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import pandas as pd

sys.path.insert(0, str(Path(__file__).resolve().parent))
from paths import FIG, MODEL, PLAIN, RUNS  # noqa: E402
import cost_model  # noqa: E402

TEXT, TEXT2, GRID = "#191919", "#666666", "#e6e6e6"
COL = {"dijkstra": "#257de0", "bf_rayon": "#f47230", "bf_tree": "#00b894", "bf_base": "#f2a600"}
MARK = {"dijkstra": "o", "bf_rayon": "s", "bf_tree": "^", "bf_base": "D"}
NAME = {"dijkstra": "Oblivious Dijkstra", "bf_rayon": "Bellman-Ford (rayon)",
        "bf_tree": "Bellman-Ford (tree)", "bf_base": "Bellman-Ford (baseline)"}
HW = "Intel i5-1135G7 laptop (4 cores, 8 threads), TFHE-rs FheUint16"
MEASURED_NOTE = f"Measured: one run per point on an {HW}. Every run matched the plaintext reference."
OURS_PENDING = "Ours: not in the repo yet, will be added when the code is available"
FIGSIZE = (8, 4.5)


def style(ax, title, xlabel, ylabel):
    ax.set_title(title, loc="left", fontsize=12, color=TEXT, pad=10)
    ax.set_xlabel(xlabel, color=TEXT2)
    ax.set_ylabel(ylabel, color=TEXT2)
    ax.grid(True, color=GRID, linewidth=0.8)
    ax.set_axisbelow(True)
    for side in ("top", "right"):
        ax.spines[side].set_visible(False)
    for side in ("left", "bottom"):
        ax.spines[side].set_color("#bbbbbb")
    ax.tick_params(colors=TEXT2)


def foot(fig, *lines):
    fig.text(0.01, 0.01, "\n".join(lines), fontsize=7.5, color=TEXT2, va="bottom")


def fmt_time(sec):
    if sec < 120:
        return f"{sec:.0f} s"
    if sec < 2 * 3600:
        return f"{sec / 60:.0f} min"
    if sec < 2 * 86400:
        return f"{sec / 3600:.0f} h"
    if sec < 2 * 365 * 86400:
        return f"{sec / 86400:.0f} days"
    return f"{sec / (365 * 86400):,.0f} years"


def fmt_bytes(b):
    for unit, k in (("GB", 1e9), ("MB", 1e6), ("KB", 1e3)):
        if b >= k:
            return f"{b / k:,.1f} {unit}"
    return f"{b:.0f} B"


def measured():
    bf = pd.read_csv(RUNS / "results.csv")
    bf["algo"] = bf["variant"].map({0: "bf_base", 1: "bf_rayon", 2: "bf_tree"})
    dj = pd.read_csv(RUNS / "results_dijkstra.csv")
    dj["algo"] = "dijkstra"
    m = pd.concat([bf, dj])
    assert m["correct"].all(), "a measured run did not match plaintext"
    return m.groupby(["algo", "n"], as_index=False).mean(numeric_only=True)


# 1 ------------------------------------------------------------------------------------------------
def fig_k_sufficiency():
    k = pd.read_csv(PLAIN / "k_sufficiency.csv")
    rnd, maze = k[k.case == "random"], k[k.case == "maze_corner"]
    cs = [1, 1.5, 2, 3]
    ramp = ["#84b9f3", "#338ced", "#1b64be", "#0e3d7e"]  # ordinal blue ramp, light -> dark
    fig, ax = plt.subplots(figsize=FIGSIZE, dpi=200)
    ends = {}
    for c, colr in zip(cs, ramp):
        y = rnd[f"pct_ok_c{c}"]
        ax.plot(rnd.V, y, color=colr, linewidth=2, marker="o", markersize=6,
                markeredgecolor="white", markeredgewidth=1.2, label=f"random grids, k = ⌈{c}·√|V|⌉")
        ends.setdefault(f"{y.iloc[-1]:.1f}", []).append(c)
    # one end label per distinct value, spaced at least 4 points apart
    last_y = None
    for val, group in sorted(ends.items(), key=lambda e: -float(e[0])):
        y = float(val) if last_y is None else min(float(val), last_y - 4.5)
        names = " and ".join(f"{c}" for c in group)
        ax.text(rnd.V.iloc[-1] * 1.12, y, f"c = {names}: {val}%", va="center", fontsize=8.5, color=TEXT)
        last_y = y
    ax.plot(maze.V, maze["pct_ok_c3"], color="#ec4647", linestyle="none", marker="X", markersize=8,
            label="snake maze, k = ⌈3·√|V|⌉ (all pairs)")
    ax.set_xscale("log", base=2)
    ax.set_xticks(rnd.V)
    ax.set_xticklabels([f"{v}\n({int(math.isqrt(v))}×{int(math.isqrt(v))})" for v in rnd.V], fontsize=8)
    ax.set_xlim(rnd.V.min() / 1.3, rnd.V.max() * 2.6)
    ax.set_ylim(0, 104)
    style(ax, "How many rounds does a grid need?", "|V| (grid size)",
          "% of (s, t) pairs whose cost is exact")
    ax.legend(frameon=False, fontsize=8, loc="lower left")
    foot(fig, "Plaintext: 200 random 4-neighbour grids per size, weights uniform in 1..20; all pairs, or 500 "
              "random pairs when there are more.",
         "A pair counts when some shortest path has at most k hops. Maze: a weight-1 corridor that snakes "
         "through every vertex, walls weigh 1000.")
    fig.tight_layout(rect=(0, 0.07, 1, 1))
    fig.savefig(FIG / "fig_k_sufficiency.png")
    plt.close(fig)


# 2 ------------------------------------------------------------------------------------------------
def fig_runtime_measured(m):
    fig, ax = plt.subplots(figsize=FIGSIZE, dpi=200)
    ends = []
    for a in ("bf_base", "bf_rayon", "dijkstra"):
        d = m[m.algo == a].sort_values("n")
        mins = d.bf_ms / 60000
        ax.plot(d.n, mins, color=COL[a], marker=MARK[a], linewidth=2, markersize=7,
                markeredgecolor="white", markeredgewidth=1.5, label=NAME[a])
        ends.append((d.n.iloc[-1], mins.iloc[-1]))
    ax.plot([], [], color="#6a4ce2", marker="*", linestyle="none", markersize=10, label="Ours (pending)")
    placed = []
    for x, y in sorted(ends, key=lambda e: e[1]):
        ly = math.log10(y)
        for px, py in placed:
            if px == x and ly - py < 0.08:
                ly = py + 0.08
        placed.append((x, ly))
        ax.annotate(f"{y:.1f} min", (x, y), xytext=(x + 0.4, 10 ** ly), va="center", fontsize=9, color=TEXT)
    ax.set_yscale("log")
    ax.set_xticks([4, 8, 12, 16])
    ax.set_xlim(3, 17)
    ax.set_yticks([0.25, 0.5, 1, 2, 5, 10, 20])
    ax.set_yticklabels(["0.25", "0.5", "1", "2", "5", "10", "20"])
    ax.text(16, ax.get_ylim()[0] * 1.3, "|V| = 16\nnot run", ha="center", fontsize=8, color=TEXT2)
    style(ax, "Measured server time per query", "Number of vertices |V|", "Server time (minutes, log scale)")
    ax.legend(frameon=False, fontsize=9, loc="upper left")
    foot(fig, MEASURED_NOTE, OURS_PENDING + ".")
    fig.tight_layout(rect=(0, 0.06, 1, 1))
    fig.savefig(FIG / "fig_runtime_measured.png")
    plt.close(fig)


# 3 ------------------------------------------------------------------------------------------------
def fig_breakdown_v12(m):
    n = 12
    d = m[m.n == n].set_index("algo")
    keys = ["bf_base", "bf_tree", "bf_rayon", "dijkstra"]
    labels = [NAME[k] for k in keys] + ["Ours (3×4 grid)"]
    phases = [("loop_ms", "Main loop", "#257de0"), ("read_ms", "Read result", "#f47230"),
              ("route_ms", "Route extraction", "#00b894")]
    fig, ax = plt.subplots(figsize=FIGSIZE, dpi=200)
    left = [0.0] * len(keys)
    for col, name, colr in phases:
        vals = [d.loc[k, col] / 60000 for k in keys]
        ax.barh(range(len(keys)), vals, left=left, color=colr, height=0.6, edgecolor="white",
                linewidth=2, label=name)
        left = [a + b for a, b in zip(left, vals)]
    for i, tot in enumerate(left):
        share = d.loc[keys[i], "loop_ms"] / d.loc[keys[i], "bf_ms"]
        ax.text(tot, i, f"  {tot:.1f} min  (loop {share:.0%})", va="center", fontsize=9, color=TEXT)
    ax.text(0.2, len(keys), "not run yet: code not in the repo", va="center", fontsize=9,
            color=TEXT2, style="italic")
    ax.set_yticks(range(len(labels)))
    ax.set_yticklabels(labels, color=TEXT)
    ax.set_xlim(0, max(left) * 1.35)
    style(ax, f"Where the server time goes at |V| = {n}", "Server time (minutes)", "")
    ax.grid(False, axis="y")
    ax.legend(frameon=False, fontsize=9, ncol=3, loc="upper center", bbox_to_anchor=(0.4, -0.15))
    foot(fig, MEASURED_NOTE)
    fig.tight_layout(rect=(0, 0.04, 1, 1))
    fig.savefig(FIG / "fig_breakdown_v12.png")
    plt.close(fig)


# 4 ------------------------------------------------------------------------------------------------
def model_curve(algo, vs, lat, thr):
    build = cost_model.ALGOS[algo]
    return [sum(build(v).time(lat, thr).values()) for v in vs]


def fig_projection(m):
    lat, thr, _ = cost_model.load_costs()
    val = pd.read_csv(MODEL / "model_validation.csv")
    vs = sorted({int(round(2 ** (i / 8))) for i in range(16, 97)})  # 4 .. 4096
    algos = ("bf_base", "bf_rayon", "dijkstra")
    fig, ax = plt.subplots(figsize=FIGSIZE, dpi=200)
    fits, ends_p = {}, {}
    for a in algos:
        ys = model_curve(a, vs, lat, thr)
        mx = m[m.algo == a].n.max()
        inn = [(v, y) for v, y in zip(vs, ys) if v <= mx]
        out = [(v, y) for v, y in zip(vs, ys) if v >= mx]
        ax.plot(*zip(*inn), color=COL[a], linewidth=2, label=NAME[a])
        ax.plot(*zip(*out), color=COL[a], linewidth=2, linestyle="--")
        d = m[m.algo == a]
        ax.plot(d.n, d.bf_ms / 1000, color=COL[a], marker=MARK[a], linestyle="none", markersize=7,
                markeredgecolor="white", markeredgewidth=1.5)
        fits[a] = max((v for v, y in zip(vs, ys) if y <= 3600), default=None)
        ends_p[a] = ys[-1]
    for y, lab in ((3600, "1 hour"), (86400, "1 day")):
        ax.axhline(y, color="#999999", linewidth=1, linestyle=":")
        ax.text(4.2, y * 1.15, lab, fontsize=8, color=TEXT2)
    bf_lo, bf_hi = sorted((ends_p["bf_base"], ends_p["bf_rayon"]))
    ax.text(vs[-1] * 1.15, bf_hi, f"BF: {fmt_time(bf_lo)} – {fmt_time(bf_hi)}", va="center", fontsize=8.5, color=TEXT)
    ax.text(vs[-1] * 1.15, ends_p["dijkstra"] / 2.2, f"Dijkstra: {fmt_time(ends_p['dijkstra'])}",
            va="center", fontsize=8.5, color=TEXT)
    for a in algos:  # where each curve crosses 1 hour
        ax.plot([fits[a]], [3600], marker="|", markersize=12, color=COL[a], markeredgewidth=2)
    ax.text(0.99, 0.04, "Largest |V| within 1 hour (projected):\n" + "\n".join(
        f"  {NAME[a]}: {fits[a]}" for a in algos), transform=ax.transAxes, ha="right", va="bottom",
        fontsize=8.5, color=TEXT, bbox=dict(boxstyle="round,pad=0.4", fc="white", ec="#dddddd"))
    ax.set_xscale("log", base=2)
    ax.set_yscale("log")
    ax.set_xticks([4, 16, 64, 256, 1024, 4096])
    ax.set_xticklabels(["4", "16", "64", "256", "1024", "4096"])
    ax.set_xlim(3.5, 4096 * 9)
    ax.set_yticks([1, 60, 3600, 86400, 86400 * 365, 86400 * 365 * 100])
    ax.set_yticklabels(["1 s", "1 min", "1 h", "1 day", "1 year", "100 years"])
    style(ax, "Projected server time per query (cost model)", "Number of vertices |V| (log scale)",
          "Server time (log scale)")
    ax.legend(frameon=False, fontsize=9, loc="upper left")
    tot = val[val.phase == "total"]
    err = (tot.pred_over_meas - 1).abs()
    foot(fig, "Solid: measured |V| range. Dashed: PROJECTED = per-op cost (Test A) x exact op count (Test B). "
              "Dots: measured runs.",
         f"Model vs measured (|V| = 4-12): {err.mean():.0%} mean error, {err.max():.0%} max; it under-predicts, "
         "so projections are optimistic.",
         f"{HW}. Ours not in the repo yet, so no Ours/Dijkstra crossover is shown.")
    fig.tight_layout(rect=(0, 0.1, 1, 1))
    fig.savefig(FIG / "fig_projection.png")
    plt.close(fig)
    return fits


# 5 ------------------------------------------------------------------------------------------------
def fig_op_mix():
    n = 64
    c = pd.read_csv(MODEL / "op_counts.csv")
    c = c[c.V == n]
    groups = [
        ("Comparisons (lt, eq, min)", ("lt16", "eq16_scalar", "eq8_scalar", "min16_scalar"), "#257de0"),
        ("Additions", ("add16", "add8"), "#f47230"),
        ("Selects (if-then-else)", ("select16", "select8", "select8_trivial"), "#00b894"),
        ("if_then_zero (cheap)", ("if_then_zero16", "if_then_zero8"), "#f2a600"),
        ("Bitwise OR (cheap)", ("or16", "or8", "or_bool"), "#ee7fac"),
    ]
    algos = ["bf_base", "bf_rayon", "bf_tree", "dijkstra"]
    fig, ax = plt.subplots(figsize=FIGSIZE, dpi=200)
    bottoms = [0.0] * len(algos)
    for name, ops, colr in groups:
        vals = [c[(c.algo == a) & c.op.isin(ops)]["count"].sum() / 1e6 for a in algos]
        ax.bar(range(len(algos)), vals, bottom=bottoms, color=colr, width=0.6, edgecolor="white",
               linewidth=2, label=name)
        bottoms = [b + v for b, v in zip(bottoms, vals)]
    for i, tot in enumerate(bottoms):
        exp = c[(c.algo == algos[i]) & c.op.isin(cost_model.EXPENSIVE)]["count"].sum() / 1e6
        ax.text(i, tot, f"{tot:.2f} M ops\n{exp:.2f} M expensive", ha="center", va="bottom",
                fontsize=8.5, color=TEXT)
    ax.set_xticks(range(len(algos)))
    ax.set_xticklabels([NAME[a].replace(" (", "\n(") for a in algos], fontsize=9, color=TEXT)
    ax.set_ylim(0, max(bottoms) * 1.25)
    style(ax, f"Homomorphic operations per query at |V| = {n}, by type", "",
          "Operations (millions)")
    ax.grid(False, axis="x")
    ax.legend(frameon=False, fontsize=8, loc="upper right")
    foot(fig, "Exact counts from the encrypted code's loop structure (Test B); every count depends only on |V|.",
         "Expensive = carry-propagating ops (comparisons, add, select). " + OURS_PENDING + ".")
    fig.tight_layout(rect=(0, 0.07, 1, 1))
    fig.savefig(FIG / "fig_op_mix.png")
    plt.close(fig)


# 6 ------------------------------------------------------------------------------------------------
def fig_comm():
    s = pd.read_csv(MODEL / "comm_sizes.csv")
    s = s[s.object != "client_key"]
    s["label"] = s.apply(lambda r: r.object + (f" (|V| = {int(r.V)})" if pd.notna(r.V) and r.V != "" else ""), axis=1)
    order = ["server_key", "adjacency matrix", "grid edge list",
             "query", "response", "FheUint16 ciphertext", "FheUint8 ciphertext", "FheBool ciphertext"]
    s["o"] = s.object.map({k: i for i, k in enumerate(order)})
    s = s.sort_values(["o", "V"], ascending=[False, False])
    hl = {"adjacency matrix": "#f47230", "grid edge list": "#257de0"}
    colors = [hl.get(o, "#9c9c9c") for o in s.object]
    fig, ax = plt.subplots(figsize=FIGSIZE, dpi=200)
    y = range(len(s))
    ax.barh(y, s["bytes"], color=colors, height=0.65, edgecolor="white", linewidth=1.5)
    for i, (b, src) in enumerate(zip(s["bytes"], s["source"])):
        tag = ""
        ax.text(b * 1.15, i, fmt_bytes(b) + tag, va="center", fontsize=8, color=TEXT)
    ax.set_yticks(list(y))
    ax.set_yticklabels(s["label"].str.replace("server_key", "server key"), fontsize=8, color=TEXT)
    ax.set_xscale("log")
    ax.set_xlim(s["bytes"].min() / 2, s["bytes"].max() * 30)
    style(ax, "What crosses the wire (bytes, log scale)", "Bytes (log scale)", "")
    ax.grid(False, axis="y")
    foot(fig, "Key, ciphertexts: safe_serialize (as the protocol). Others: count x ciphertext size + 8 B prefix; "
              "matches bytes sent at |V| = 12.",
         "Blue: Ours' grid edge list, 4|V| weights (max 4 neighbours; missing roads = INF), sized from the "
         "design. Orange: |V|x|V| matrix.")
    fig.tight_layout(rect=(0, 0.07, 1, 1))
    fig.savefig(FIG / "fig_comm.png")
    plt.close(fig)


def main():
    m = measured()
    fig_k_sufficiency()
    fig_runtime_measured(m)
    fig_breakdown_v12(m)
    fits = fig_projection(m)
    fig_op_mix()
    fig_comm()
    print("fits in 1 hour (projected):", fits)
    print("wrote", ", ".join(p.name for p in sorted(FIG.glob("fig_*.png"))))


if __name__ == "__main__":
    main()
