use tfhe::prelude::*;
use tfhe::{FheBool, FheUint16, FheUint8};
use common::graph::INF;
use rayon::prelude::*;


pub struct BfResult {
    pub cost: FheUint16,
    pub route: Vec<FheUint8>,
    pub no_route: FheBool,
}

#[derive(Clone, Copy, Debug)]
pub enum Variant {
    Baseline, 
    Rayon,
    Tree,
}

impl Variant {
    pub fn from_u64(x: u64) -> Variant {
        match x {
            1 => Variant::Rayon,
            2 => Variant::Tree,
            _ => Variant::Baseline,
        }
    }
}

fn trivial8(x: usize) -> FheUint8 {
    FheUint8::encrypt_trivial(x as u8)
}

pub fn bf_encrypted(w: &[Vec<FheUint16>], d0: &[FheUint16], e_t: &[FheBool], k: usize, variant: Variant) -> BfResult {
    let n = w.len();
    let mut d = d0.to_vec();
    let mut preds: Vec<Vec<FheUint8>> = Vec::new();

    for _ in 0..k {
        let d_prev = d;
        let (new_d, pred): (Vec<FheUint16>, Vec<FheUint8>) = match variant {
            Variant::Baseline => (0..n).map(|v| relax_chain(w, &d_prev, v)).unzip(),
            Variant::Rayon => (0..n).into_par_iter().map(|v| relax_chain(w, &d_prev, v)).unzip(),
            Variant::Tree => (0..n).into_par_iter().map(|v| relax_tree(w, &d_prev, v)).unzip(),
        };
        d = new_d;
        preds.push(pred);
    }

    let mut cost = FheUint16::encrypt_trivial(0u16);
    for v in 0..n{
        cost = &cost + e_t[v].select(&d[v], &FheUint16::encrypt_trivial(0u16));
    }

    let no_route = cost.eq(INF);


    let mut cur = FheUint8::encrypt_trivial(0u8);
    for v in 0..n{
        cur = &cur + e_t[v].select(&FheUint8::encrypt_trivial(v as u8), &FheUint8::encrypt_trivial(0u8));
    }

    let mut route = vec![cur.clone()];
    for i in (0..k).rev() {

        let mut next = FheUint8::encrypt_trivial(0u8);
        for v in 0..n{
            let selection = cur.eq(v as u8);
            next = &next + selection.select(&preds[i][v], &FheUint8::encrypt_trivial(0u8));
        }
        cur = next;
        route.push(cur.clone());
    }

    BfResult {cost, route, no_route}
}

fn relax_chain(w: &[Vec<FheUint16>], d_prev: &[FheUint16], v: usize) -> (FheUint16, FheUint8) {
    let mut dv = d_prev[v].clone();
    let mut pv = trivial8(v);
    for u in 0..w.len() {
        if u == v { continue; }
        let cand = &d_prev[u] + &w[u][v];
        let better = cand.lt(&dv);
        dv = better.select(&cand, &dv);
        pv = better.select(&trivial8(u), &pv);
    }
    (dv, pv)
}

fn relax_tree(w: &[Vec<FheUint16>], d_prev: &[FheUint16], v: usize) -> (FheUint16, FheUint8) {

    let mut cands: Vec<(FheUint16, FheUint8)> = vec![(d_prev[v].clone(), trivial8(v))];
    let others: Vec<(FheUint16, FheUint8)> = (0..w.len())
        .into_par_iter()
        .filter(|&u| u != v)
        .map(|u| ((&d_prev[u] + &w[u][v]).min(INF), trivial8(u)))
        .collect();
    cands.extend(others);

    while cands.len() > 1 {
        cands = cands.par_chunks(2).map(|pair| {
                if pair.len() == 1 {
                    return pair[0].clone();
                }
                let (a, b) = (&pair[0], &pair[1]);
                let take_b = b.0.lt(&a.0);
                (take_b.select(&b.0, &a.0), take_b.select(&b.1, &a.1))
            })
            .collect();
    }
    cands.pop().unwrap()
}