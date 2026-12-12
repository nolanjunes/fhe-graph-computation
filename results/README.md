# Evaluation results

All measurements: Intel i5-1135G7 laptop (4 cores / 8 threads), TFHE-rs 1.8.2 default parameters, FheUint16.
Every encrypted run's output was checked against the plaintext reference (`correct` column).

| Folder | Files | Made by | What it is |
|---|---|---|---|
| `encrypted_runs/` | `results.csv`, `results_dijkstra.csv` | `scripts/run_sweep.sh scripts/jobs_comparison.txt` | Real encrypted runs, \|V\| = 4, 8, 12: total and per-phase server time, bytes on the wire |
| `microbench/` | `op_costs.csv`, `ct_sizes.csv` | `cargo run --release -p server --bin opbench` (again with `RAYON_NUM_THREADS=1`) | Test A: seconds per homomorphic op (20 reps); serialized key/ciphertext sizes |
| `model/` | `op_counts.csv`, `predicted_time.csv`, `model_validation.csv`, `comparison_check.csv` | `python scripts/cost_model.py` | Test B: exact op counts per phase, cost-model predictions, predicted/measured ratios |
| `model/` | `comm_sizes.csv` | `python scripts/comm_sizes.py` | Test E: bytes of key, graph, query, response (checked against bytes sent) |
| `plaintext/` | `k_sufficiency.csv` | `python scripts/k_sufficiency.py` | Test C: are k = c·√\|V\| rounds enough on random grids and a maze |

Charts: `figures/` (`python scripts/plot_comparison.py` and `python scripts/plot_eval.py`).
Slide text, presenter script and summary tables: `slides/`.
All folder locations are defined once in `scripts/paths.py`.

Python needs `pandas`, `numpy`, `scipy`, `matplotlib`.
