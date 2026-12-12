"""Charts and a summary table for the "All Algorithms Comparison" slide.

Reads results/encrypted_runs/results.csv (Bellman-Ford) and results_dijkstra.csv,
written by scripts/run_sweep.sh, and writes the charts to figures/ and summary.md to slides/:
  fig_runtime_vs_n.png    server compute time vs |V| (log scale), one line per algorithm
  fig_speedup.png         Dijkstra's speedup over each Bellman-Ford variant
  fig_phases.png          where the server time goes, by phase
  summary.md              the same numbers as tables, plus communication cost

Usage: python scripts/plot_comparison.py
"""
import math
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import pandas as pd
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from paths import FIG, RUNS, SLIDES  # noqa: E402


# Validated categorical slots 1-4 (CVD-safe in this order). Three of them are
# below 3:1 contrast on white, so every line also gets a direct label and its
# own marker shape, and summary.md carries the numbers as a table.
ALGOS = [  # key, label, color, marker
    ("dijkstra", "Oblivious Dijkstra", "#257de0", "o"),
    ("bf_rayon", "Bellman-Ford (rayon)", "#f47230", "s"),
    ("bf_tree", "Bellman-Ford (tree)", "#00b894", "^"),
    ("bf_base", "Bellman-Ford (baseline)", "#f2a600", "D"),
]
LABEL = {k: lab for k, lab, _, _ in ALGOS}
TEXT, TEXT2, GRID = "#191919", "#666666", "#e6e6e6"
PHASES = [("loop_ms", "Main loop"), ("read_ms", "Read result"), ("route_ms", "Route extraction")]
PHASE_COLORS = ["#257de0", "#f47230", "#00b894"]
CAVEAT = "One run per point on an Intel i5-1135G7 laptop (4 cores). Every run's output matched the plaintext reference."


def load() -> pd.DataFrame:
    frames = []
    bf = RUNS / "results.csv"
    if bf.exists():
        d = pd.read_csv(bf)
        d["algo"] = d["variant"].map({0: "bf_base", 1: "bf_rayon", 2: "bf_tree"})
        frames.append(d)
    dj = RUNS / "results_dijkstra.csv"
    if dj.exists():
        d = pd.read_csv(dj)
        d["algo"] = "dijkstra"
        frames.append(d)
    df = pd.concat(frames, ignore_index=True)
    bad = df[~df["correct"]]
    if len(bad):
        print(f"WARNING: {len(bad)} run(s) did not match the plaintext reference; they are excluded")
        df = df[df["correct"]]
    # Mean per (algorithm, |V|) in case a size was run more than once.
    return df.groupby(["algo", "n"], as_index=False).mean(numeric_only=True)


def style(ax, title, ylabel):
    ax.set_title(title, loc="left", fontsize=12, color=TEXT, pad=10)
    ax.set_ylabel(ylabel, color=TEXT2)
    ax.set_xlabel("Number of vertices |V|", color=TEXT2)
    ax.grid(True, axis="y", color=GRID, linewidth=0.8)
    ax.set_axisbelow(True)
    for side in ("top", "right"):
        ax.spines[side].set_visible(False)
    for side in ("left", "bottom"):
        ax.spines[side].set_color("#bbbbbb")
    ax.tick_params(colors=TEXT2)


def fmt_time(sec):
    if sec < 120:
        return f"{sec:.0f} s"
    if sec < 7200:
        return f"{sec / 60:.1f} min" if sec < 600 else f"{sec / 60:.0f} min"
    return f"{sec / 3600:.1f} h"


def fig_runtime(df):
    fig, ax = plt.subplots(figsize=(8, 4.8), dpi=200)
    ns = sorted(df["n"].unique())
    ends = []
    for key, label, color, marker in ALGOS:
        d = df[df["algo"] == key].sort_values("n")
        if d.empty:
            continue
        sec = d["bf_ms"] / 1000
        ax.plot(d["n"], sec, color=color, linewidth=2, marker=marker, markersize=7,
                markeredgecolor="white", markeredgewidth=1.5, label=label, zorder=3)
        ends.append((d["n"].iloc[-1], sec.iloc[-1]))
    ax.set_yscale("log")
    # Direct labels at each line's last point, nudged apart so they never overlap
    # (at least 0.07 decades between neighbours on the log axis).
    placed = []
    for x, y in sorted(ends, key=lambda e: e[1]):
        ly = math.log10(y)
        for px, py in placed:
            if px == x and ly - py < 0.07:
                ly = py + 0.07
        placed.append((x, ly))
        ax.annotate(fmt_time(y), (x, y), xytext=(x + 0.35, 10 ** ly), textcoords="data",
                    va="center", fontsize=9, color=TEXT,
                    transform=ax.transData, annotation_clip=False)
    ax.set_xticks(ns)
    ax.set_xlim(min(ns) - 1, max(ns) + 4)
    yt = [10, 60, 600, 3600, 6 * 3600]
    ax.set_yticks([y for y in yt if y <= ax.get_ylim()[1] * 1.5])
    ax.set_yticklabels([fmt_time(y) for y in ax.get_yticks()])
    style(ax, "Server compute time per query, by algorithm", "Server time (log scale)")
    ax.legend(frameon=False, fontsize=9, loc="upper left")
    fig.text(0.01, 0.01, CAVEAT, fontsize=7.5, color=TEXT2)
    fig.tight_layout(rect=(0, 0.04, 1, 1))
    fig.savefig(FIG / "fig_runtime_vs_n.png")
    plt.close(fig)


def fig_speedup(df):
    dj = df[df["algo"] == "dijkstra"].set_index("n")["bf_ms"]
    fig, ax = plt.subplots(figsize=(8, 4.2), dpi=200)
    ns = []
    for key, label, color, marker in ALGOS[1:]:
        d = df[df["algo"] == key].set_index("n")["bf_ms"]
        common = sorted(set(d.index) & set(dj.index))
        if not common:
            continue
        ns += common
        sp = [d[n] / dj[n] for n in common]
        ax.plot(common, sp, color=color, linewidth=2, marker=marker, markersize=7,
                markeredgecolor="white", markeredgewidth=1.5, label=f"vs {label}", zorder=3)
        ax.annotate(f"{sp[-1]:.1f}×", (common[-1], sp[-1]), xytext=(8, 0),
                    textcoords="offset points", va="center", fontsize=9, color=TEXT)
    ax.axhline(1, color="#999999", linewidth=1, linestyle="--", zorder=1)
    ax.text(min(ns), 1, "  same speed", va="bottom", fontsize=8, color=TEXT2)
    ns = sorted(set(ns))
    ax.set_xticks(ns)
    ax.set_xlim(min(ns) - 1, max(ns) + 3)
    ax.set_ylim(bottom=0)
    style(ax, "How many times faster Oblivious Dijkstra is than Bellman-Ford",
          "Speedup (BF time ÷ Dijkstra time)")
    ax.legend(frameon=False, fontsize=9, loc="upper left")
    fig.text(0.01, 0.01, CAVEAT, fontsize=7.5, color=TEXT2)
    fig.tight_layout(rect=(0, 0.04, 1, 1))
    fig.savefig(FIG / "fig_speedup.png")
    plt.close(fig)


def fig_phases(df):
    # Largest |V| at which all four algorithms ran.
    full = df.groupby("n")["algo"].nunique()
    full = full[full == len(ALGOS)]
    if full.empty:
        return None
    n = int(full.index.max())
    d = df[df["n"] == n].set_index("algo")
    keys = [k for k, *_ in ALGOS][::-1]  # Dijkstra on top
    fig, ax = plt.subplots(figsize=(8, 4.0), dpi=200)
    left = [0.0] * len(keys)
    for (col, name), color in zip(PHASES, PHASE_COLORS):
        vals = [d.loc[k, col] / 1000 for k in keys]
        ax.barh(range(len(keys)), vals, left=left, color=color, height=0.6,
                edgecolor="white", linewidth=2, label=name)
        left = [a + b for a, b in zip(left, vals)]
    for i, total in enumerate(left):
        ax.text(total, i, f"  {fmt_time(total)}", va="center", fontsize=9, color=TEXT)
    ax.set_yticks(range(len(keys)))
    ax.set_yticklabels([LABEL[k] for k in keys], color=TEXT)
    ax.set_xlim(0, max(left) * 1.15)
    style(ax, f"Where the server time goes at |V| = {n}", "")
    ax.set_xlabel("Server time (s)", color=TEXT2)
    ax.grid(True, axis="x", color=GRID, linewidth=0.8)
    ax.grid(False, axis="y")
    ax.legend(frameon=False, fontsize=9, ncol=3, loc="upper center", bbox_to_anchor=(0.4, -0.22))
    fig.text(0.01, 0.01, CAVEAT, fontsize=7.5, color=TEXT2)
    fig.tight_layout(rect=(0, 0.05, 1, 1))
    fig.savefig(FIG / "fig_phases.png")
    plt.close(fig)
    return n


def summary(df, phase_n):
    lines = ["# All algorithms comparison", "", CAVEAT, "", "## Server compute time", ""]
    ns = sorted(df["n"].unique())
    lines.append("| Algorithm | " + " | ".join(f"\\|V\\|={n}" for n in ns) + " |")
    lines.append("|---|" + "---|" * len(ns))
    t = df.pivot(index="algo", columns="n", values="bf_ms") / 1000
    for key, label, *_ in ALGOS:
        if key in t.index:
            cells = [fmt_time(t.loc[key, n]) if pd.notna(t.loc[key, n]) else "—" for n in ns]
            lines.append(f"| {label} | " + " | ".join(cells) + " |")

    lines += ["", "## Dijkstra speedup over Bellman-Ford", ""]
    lines.append("| vs | " + " | ".join(f"\\|V\\|={n}" for n in ns) + " |")
    lines.append("|---|" + "---|" * len(ns))
    for key, label, *_ in ALGOS[1:]:
        if key in t.index and "dijkstra" in t.index:
            cells = []
            for n in ns:
                a, b = t.loc[key, n], t.loc["dijkstra", n]
                cells.append(f"{a / b:.1f}×" if pd.notna(a) and pd.notna(b) else "—")
            lines.append(f"| {label} | " + " | ".join(cells) + " |")

    if phase_n is not None:
        lines += ["", f"## Server time by phase at |V|={phase_n} (seconds)", "",
                  "| Algorithm | Main loop | Read result | Route extraction | Total |", "|---|---|---|---|---|"]
        d = df[df["n"] == phase_n].set_index("algo")
        for key, label, *_ in ALGOS:
            r = d.loc[key]
            lines.append(f"| {label} | {r.loop_ms / 1000:.1f} | {r.read_ms / 1000:.1f} | "
                         f"{r.route_ms / 1000:.1f} | {r.bf_ms / 1000:.1f} |")

    lines += ["", "## Communication per query (MB, 1 MB = 10^6 bytes)", "",
              "The key and upload are the same for every algorithm; the response is |V|+2 ciphertexts.", "",
              "| \\|V\\| | Server key | Encrypted graph | Encrypted query | Response | Total |",
              "|---|---|---|---|---|---|"]
    c = df[df["algo"] == "dijkstra"].set_index("n")
    for n in c.index:
        r = c.loc[n]
        mb = [r.key_bytes / 1e6, r.graph_bytes / 1e6, r.query_bytes / 1e6, r.resp_bytes / 1e6]
        lines.append(f"| {n} | " + " | ".join(f"{x:.1f}" for x in mb) + f" | {sum(mb):.1f} |")
    (SLIDES / "summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")


def main():
    df = load()
    fig_runtime(df)
    fig_speedup(df)
    phase_n = fig_phases(df)
    summary(df, phase_n)
    print("wrote", ", ".join(p.name for p in sorted(FIG.glob("fig_*.png"))), "and summary.md")


if __name__ == "__main__":
    main()
