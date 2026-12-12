"""Where every input and output of the evaluation scripts lives (one place to change)."""
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUNS = ROOT / "results" / "encrypted_runs"   # client CSVs from scripts/run_sweep.sh
MICRO = ROOT / "results" / "microbench"      # Test A: op_costs.csv, ct_sizes.csv (opbench)
MODEL = ROOT / "results" / "model"           # Test B + E: op counts, predictions, validation, sizes
PLAIN = ROOT / "results" / "plaintext"       # Test C: k_sufficiency.csv
FIG = ROOT / "figures"                       # every chart
SLIDES = ROOT / "slides"                     # slide text, presenter script, summary tables

for _d in (RUNS, MICRO, MODEL, PLAIN, FIG, SLIDES):
    _d.mkdir(parents=True, exist_ok=True)
