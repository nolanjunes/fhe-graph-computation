//! Per-operation micro-benchmark (Test A) and serialized sizes (Test E).
//!
//! Times every homomorphic operation the encrypted algorithms use, with the same
//! parameters as the real runs (ConfigBuilder::default(), FheUint16 / FheUint8 / FheBool).
//!
//!   latency     one operation at a time, REPS times (TFHE-rs still parallelizes inside an op)
//!   throughput  BATCH independent copies of the op in a rayon par_iter, as the rayon/Dijkstra
//!               code runs them; reported per operation
//!
//! Usage (from the repo root):
//!   cargo run --release -p server --bin opbench            # all threads
//!   RAYON_NUM_THREADS=1 cargo run --release -p server --bin opbench
//! Appends rows to results/microbench/op_costs.csv and writes results/microbench/ct_sizes.csv
//! (pass another directory as the first argument to write elsewhere).

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use common::graph::INF;
use rayon::prelude::*;
use tfhe::prelude::*;
use tfhe::safe_serialization::safe_serialize;
use tfhe::{generate_keys, set_server_key, ConfigBuilder, FheBool, FheUint16, FheUint8};

const REPS: usize = 20;
const BATCH: usize = 32;
const BATCH_REPS: usize = 3;

fn stats(xs: &[f64]) -> (f64, f64) {
    let m = xs.iter().sum::<f64>() / xs.len() as f64;
    let v = xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / xs.len() as f64;
    (m, v.sqrt())
}

macro_rules! size_of {
    ($x:expr) => {{
        let mut buf = Vec::new();
        safe_serialize($x, &mut buf, 1 << 30).unwrap();
        buf.len()
    }};
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "results/microbench".into());
    let threads = rayon::current_num_threads();
    eprintln!("rayon threads: {threads}");

    let (ck, sk) = generate_keys(ConfigBuilder::default().build());
    set_server_key(sk.clone());
    rayon::broadcast(|_| set_server_key(sk.clone()));

    // Operands like the real ones: random-ish encrypted values, an encrypted condition,
    // and trivially encrypted constants where the algorithms use them.
    let a16 = FheUint16::encrypt(1234u16, &ck);
    let b16 = FheUint16::encrypt(321u16, &ck);
    let a8 = FheUint8::encrypt(7u8, &ck);
    let b8 = FheUint8::encrypt(3u8, &ck);
    let c = FheBool::encrypt(true, &ck);
    let c2 = FheBool::encrypt(false, &ck);
    let t8a = FheUint8::encrypt_trivial(5u8);
    let t8b = FheUint8::encrypt_trivial(0u8);

    type Op<'a> = (&'a str, Box<dyn Fn() + Sync + 'a>);
    let ops: Vec<Op> = vec![
        ("lt16", Box::new(|| { let _ = a16.lt(&b16); })),
        ("eq16_scalar", Box::new(|| { let _ = a16.eq(INF); })),
        ("eq8_scalar", Box::new(|| { let _ = a8.eq(5u8); })),
        ("min16_scalar", Box::new(|| { let _ = a16.min(INF); })),
        ("add16", Box::new(|| { let _ = &a16 + &b16; })),
        ("add8", Box::new(|| { let _ = &a8 + &b8; })),
        ("select16", Box::new(|| { let _ = c.select(&a16, &b16); })),
        ("select8", Box::new(|| { let _ = c.select(&a8, &b8); })),
        ("select8_trivial", Box::new(|| { let _ = c.select(&t8a, &t8b); })),
        ("if_then_zero16", Box::new(|| { let _ = c.if_then_zero(&a16); })),
        ("if_then_zero8", Box::new(|| { let _ = c.if_then_zero(&a8); })),
        ("or16", Box::new(|| { let _ = &a16 | &b16; })),
        ("or8", Box::new(|| { let _ = &a8 | &b8; })),
        ("or_bool", Box::new(|| { let _ = &c | &c2; })),
    ];

    let path = Path::new(&out).join("op_costs.csv");
    let new = !path.exists();
    let mut f = OpenOptions::new().create(true).append(true).open(&path).unwrap();
    if new {
        writeln!(f, "op,mode,threads,mean_s,std_s,n").unwrap();
    }

    for (name, op) in &ops {
        op(); // warm-up
        let lat: Vec<f64> = (0..REPS)
            .map(|_| { let t = Instant::now(); op(); t.elapsed().as_secs_f64() })
            .collect();
        let (m, s) = stats(&lat);
        writeln!(f, "{name},latency,{threads},{m:.6},{s:.6},{REPS}").unwrap();

        let thr: Vec<f64> = (0..BATCH_REPS)
            .map(|_| {
                let t = Instant::now();
                (0..BATCH).into_par_iter().for_each(|_| op());
                t.elapsed().as_secs_f64() / BATCH as f64
            })
            .collect();
        let (tm, ts) = stats(&thr);
        writeln!(f, "{name},throughput,{threads},{tm:.6},{ts:.6},{}", BATCH * BATCH_REPS).unwrap();
        f.flush().unwrap();
        eprintln!("{name:16} latency {m:.4}s ±{s:.4}  throughput {tm:.4}s/op");
    }

    // Serialized sizes, with the same safe_serialize the client/server protocol uses.
    let sizes = [
        ("server_key", size_of!(&sk)),
        ("client_key", size_of!(&ck)),
        ("FheUint16", size_of!(&a16)),
        ("FheUint8", size_of!(&a8)),
        ("FheBool", size_of!(&c)),
    ];
    let mut g = std::fs::File::create(Path::new(&out).join("ct_sizes.csv")).unwrap();
    writeln!(g, "object,bytes").unwrap();
    for (k, v) in sizes {
        writeln!(g, "{k},{v}").unwrap();
    }
}
