use std::ops::BitOr;
use std::time::Instant;

use common::dijkstra::VISITED_KEY;
use common::graph::INF;
use rayon::prelude::*;
use tfhe::prelude::*;
use tfhe::{FheBool, FheUint16, FheUint8};

use crate::bf::BfResult;

// Oblivious Dijkstra on an encrypted graph with an encrypted source (d0) and an
// encrypted one-hot destination (e_t). Same inputs/outputs as bf_encrypted, so
// the client/server protocol only needs to know which one to call.
//
// The control flow depends only on n, never on encrypted data:
//   - always n-1 rounds (the destination is secret, so no early exit)
//   - the route is always n entries long, padded with the source, so its
//     length stays hidden. decode_route() strips the padding on the client.
//
// Cost per phase in homomorphic ops:
//   main loop  O(n^3)  n-1 rounds x (O(n) argmin + O(n^2) row lookup + O(n) relax)
//   read       O(n)    pick d[t] and t with the one-hot e_t
//   route      O(n^2)  n-1 predecessor lookups, each an O(n) scan
//
// Plaintext mirror: common::dijkstra::dijkstra_normal (same tie-breaking).

// One-hot sums use bitwise OR instead of +: only one term is nonzero, so the
// result is the same, and OR has no carries so it is cheaper than add.
fn or_tree<T>(mut v: Vec<T>) -> T
where
    T: Send + Sync,
    for<'a> &'a T: BitOr<&'a T, Output = T>,
{
    while v.len() > 1 {
        let carry = if v.len() % 2 == 1 { v.pop() } else { None };
        let mut next: Vec<T> = v.par_chunks(2).map(|p| &p[0] | &p[1]).collect();
        next.extend(carry);
        v = next;
    }
    v.pop().expect("or_tree of empty vector")
}

// Encrypted argmin as a tournament: same number of comparisons as a linear scan
// but log2(n) depth, and each level runs in parallel. Ties keep the left entry,
// so the lowest index wins, matching the linear scan in dijkstra_normal.
fn argmin(mut level: Vec<(FheUint16, FheUint8)>) -> (FheUint16, FheUint8) {
    while level.len() > 1 {
        let carry = if level.len() % 2 == 1 { level.pop() } else { None };
        let mut next: Vec<(FheUint16, FheUint8)> = level
            .par_chunks(2)
            .map(|p| {
                let right_smaller = p[1].0.lt(&p[0].0);
                (right_smaller.select(&p[1].0, &p[0].0), right_smaller.select(&p[1].1, &p[0].1))
            })
            .collect();
        next.extend(carry);
        level = next;
    }
    level.pop().expect("argmin of empty vector")
}

pub fn dijkstra_encrypted(w: &[Vec<FheUint16>], d0: &[FheUint16], e_t: &[FheBool]) -> BfResult {
    let n = w.len();
    assert!(n >= 1 && n <= 256, "vertex ids are FheUint8");

    // ---- init: public constants + state. d0 already hides the source.
    let t0 = Instant::now();
    let idx: Vec<FheUint8> = (0..n).map(|v| FheUint8::encrypt_trivial(v as u8)).collect();
    let visited_key = FheUint16::encrypt_trivial(VISITED_KEY);
    let mut d = d0.to_vec();
    let mut visited = vec![FheBool::encrypt_trivial(false); n];
    let mut pred = idx.clone(); // pred[v] = v means "no parent"
    let init_ms = t0.elapsed().as_millis();

    // ---- main loop
    let t0 = Instant::now();
    for round in 0..n.saturating_sub(1) {
        let tr = Instant::now();

        // 1. closest unvisited vertex u (encrypted index) and its distance best
        let keys: Vec<(FheUint16, FheUint8)> = (0..n)
            .into_par_iter()
            .map(|v| (visited[v].select(&visited_key, &d[v]), idx[v].clone()))
            .collect();
        let (best, u) = argmin(keys);

        // 2. one-hot of u, mark u visited
        let sel: Vec<FheBool> = (0..n).into_par_iter().map(|x| u.eq(x as u8)).collect();
        visited = (0..n).into_par_iter().map(|x| &visited[x] | &sel[x]).collect();

        // 3. row[v] = w[u][v]: oblivious row lookup, the O(n^2) part of each round
        let row: Vec<FheUint16> = (0..n)
            .into_par_iter()
            .map(|v| or_tree((0..n).map(|x| sel[x].if_then_zero(&w[x][v])).collect()))
            .collect();

        // 4. relax every edge out of u
        let relaxed: Vec<(FheUint16, FheUint8)> = (0..n)
            .into_par_iter()
            .map(|v| {
                let cand = (&best + &row[v]).min(INF);
                let better = cand.lt(&d[v]);
                (better.select(&cand, &d[v]), better.select(&u, &pred[v]))
            })
            .collect();
        (d, pred) = relaxed.into_iter().unzip();

        println!("  round {}/{} {} ms", round + 1, n - 1, tr.elapsed().as_millis());
    }
    let loop_ms = t0.elapsed().as_millis();

    // ---- read: d[t] and t itself, picked with the one-hot e_t
    let t0 = Instant::now();
    let cost = or_tree((0..n).into_par_iter().map(|v| e_t[v].if_then_zero(&d[v])).collect());
    let no_route = cost.eq(INF);
    let mut cur = or_tree((0..n).into_par_iter().map(|v| e_t[v].if_then_zero(&idx[v])).collect());
    let read_ms = t0.elapsed().as_millis();

    // ---- route: walk predecessors n-1 times (fixed, hides the path length)
    let t0 = Instant::now();
    let mut route = vec![cur.clone()];
    for _ in 0..n.saturating_sub(1) {
        cur = or_tree((0..n).into_par_iter().map(|v| cur.eq(v as u8).if_then_zero(&pred[v])).collect());
        route.push(cur.clone());
    }
    let route_ms = t0.elapsed().as_millis();

    println!("dijkstra phases (ms): init {init_ms}, main_loop {loop_ms}, read {read_ms}, route {route_ms}");
    let phases_ms = [init_ms, loop_ms, read_ms, route_ms].map(|x| x as u64);
    BfResult { cost, route, no_route, phases_ms }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::dijkstra::dijkstra_normal;
    use common::graph::*;
    use tfhe::{generate_keys, set_server_key, ConfigBuilder};

    // Real FHE, slow: cargo test --release -p server -- --ignored --nocapture
    #[test]
    #[ignore]
    fn encrypted_matches_plaintext() {
        let (ck, sk) = generate_keys(ConfigBuilder::default().build());
        set_server_key(sk.clone());
        rayon::broadcast(|_| set_server_key(sk.clone()));

        let g = size_4_graph();
        let n = g.len();
        for (s, t) in [(0, 2), (3, 0)] {
            let (d0, e_t) = (source_vec(n, s), target_onehot(n, t));
            let w_enc: Vec<Vec<FheUint16>> =
                g.iter().map(|r| r.iter().map(|&c| FheUint16::encrypt(c, &ck)).collect()).collect();
            let d0_enc: Vec<FheUint16> = d0.iter().map(|&x| FheUint16::encrypt(x, &ck)).collect();
            let e_t_enc: Vec<FheBool> = e_t.iter().map(|&b| FheBool::encrypt(b, &ck)).collect();

            let r = dijkstra_encrypted(&w_enc, &d0_enc, &e_t_enc);
            let cost: u16 = r.cost.decrypt(&ck);
            let route: Vec<u8> = r.route.iter().map(|c| c.decrypt(&ck)).collect();
            let no_route: bool = r.no_route.decrypt(&ck);
            assert_eq!((cost, route, no_route), dijkstra_normal(&g, &d0, &e_t));
        }
    }
}
