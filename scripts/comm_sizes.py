"""Test E: serialized sizes of everything that crosses the wire.

Per-object sizes come from server/src/bin/opbench.rs (results/microbench/ct_sizes.csv), measured with the
same safe_serialize the client/server protocol uses. Composite objects are count x per-object size
(every ciphertext of a type serializes to the same length) plus the protocol's 8-byte length prefix
per message, and are cross-checked against the bytes the client actually sent (results*.csv).

The padded edge list is NOT in the repo yet ("our algorithm"). Its size follows the design: a fixed grid
with at most 4 neighbours per vertex, so 4|V| encrypted weight slots (missing roads = INF weight). The grid
layout is public (only its dimensions leak), so endpoints are not sent; bidirectional search reuses the
same weights for the backward direction.

Output: results/model/comm_sizes.csv
"""
from pathlib import Path

import pandas as pd
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from paths import MICRO, MODEL, RUNS  # noqa: E402

PREFIX = 8  # send_bytes length prefix


def main():
    s = dict(pd.read_csv(MICRO / "ct_sizes.csv").values)
    c16, c8, cb = s["FheUint16"] + PREFIX, s["FheUint8"] + PREFIX, s["FheBool"] + PREFIX
    rows = [
        ("server_key", "", s["server_key"], "measured", "sent once per session"),
        ("client_key", "", s["client_key"], "measured", "never sent (reference only)"),
        ("FheUint16 ciphertext", "", s["FheUint16"], "measured", ""),
        ("FheUint8 ciphertext", "", s["FheUint8"], "measured", ""),
        ("FheBool ciphertext", "", s["FheBool"], "measured", ""),
    ]
    for n in (12, 64):
        rows += [
            ("adjacency matrix", n, n * n * c16, "computed", "|V|^2 FheUint16 (BF, Dijkstra)"),
            ("grid edge list", n, 4 * n * c16, "computed (design, code pending)",
             "4|V| FheUint16 weight slots, padded with INF; grid dimensions public"),
            ("query", n, n * c16 + n * cb, "computed", "d0 (|V| FheUint16) + one-hot e_t (|V| FheBool)"),
            ("response", n, c16 + n * c8 + cb, "computed", "cost + |V| route entries + no-route flag"),
        ]
    df = pd.DataFrame(rows, columns=["object", "V", "bytes", "source", "note"])
    df.to_csv(MODEL / "comm_sizes.csv", index=False)

    # Cross-check against what the client measured on the wire at |V| = 12.
    m = pd.read_csv(RUNS / "results_dijkstra.csv")
    m = m[m["n"] == 12].iloc[0]
    for name, col in (("adjacency matrix", "graph_bytes"), ("query", "query_bytes"), ("response", "resp_bytes")):
        calc = int(df[(df.object == name) & (df.V == 12)]["bytes"].iloc[0])
        print(f"{name:18} computed {calc:>12,}  measured on wire {int(m[col]):>12,}  "
              f"{'OK' if calc == int(m[col]) else 'MISMATCH'}")
    print(f"server key         computed {s['server_key'] + PREFIX:>12,}  measured on wire {int(m['key_bytes']):>12,}")


if __name__ == "__main__":
    main()
