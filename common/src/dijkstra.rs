use crate::graph::{Graph, INF};

// Plaintext mirror of server/src/dijkstra.rs (Oblivious Dijkstra).
// Same operations in the same order, so the client can check the encrypted
// result exactly, route included (same tie-breaking as the encrypted version).

fn select<T: Copy>(c: bool, a: T, b: T) -> T { if c { a } else { b } }

// Key given to visited vertices in the argmin. It is larger than INF so a
// visited vertex never wins, not even against an unreachable (INF) one.
pub const VISITED_KEY: u16 = INF + 1;

pub fn dijkstra_normal(w: &Graph, d0: &[u16], e_t: &[bool]) -> (u16, Vec<u8>, bool) {
    let n = w.len();
    let mut d = d0.to_vec();
    let mut visited = vec![false; n];
    let mut pred: Vec<u8> = (0..n as u8).collect();

    // Always n-1 rounds: the destination is secret, so no early exit.
    for _ in 0..n.saturating_sub(1) {
        // Argmin over unvisited vertices. Ties go to the lowest index
        // (the encrypted tournament does the same).
        let key: Vec<u16> = (0..n).map(|v| select(visited[v], VISITED_KEY, d[v])).collect();
        let (mut best, mut u) = (key[0], 0u8);
        for v in 1..n {
            let better = key[v] < best;
            best = select(better, key[v], best);
            u = select(better, v as u8, u);
        }

        let sel: Vec<bool> = (0..n).map(|x| u == x as u8).collect();
        for x in 0..n {
            visited[x] |= sel[x];
        }

        // row[v] = w[u][v], picked with the one-hot sel
        let row: Vec<u16> = (0..n)
            .map(|v| (0..n).fold(0, |acc, x| acc | select(sel[x], w[x][v], 0)))
            .collect();

        for v in 0..n {
            let cand = best.wrapping_add(row[v]).min(INF);
            let better = cand < d[v];
            d[v] = select(better, cand, d[v]);
            pred[v] = select(better, u, pred[v]);
        }
    }

    let cost = (0..n).fold(0u16, |acc, v| acc | select(e_t[v], d[v], 0));
    let no_route = cost == INF;

    // Walk predecessors n-1 times; pred[s] = s pads the route out to n entries.
    let mut cur = (0..n).fold(0u8, |acc, v| acc | select(e_t[v], v as u8, 0));
    let mut route = vec![cur];
    for _ in 0..n.saturating_sub(1) {
        cur = (0..n).fold(0u8, |acc, v| acc | select(cur == v as u8, pred[v], 0));
        route.push(cur);
    }

    (cost, route, no_route)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bf::{bf_normal, decode_route};
    use crate::graph::*;

    fn check(g: &Graph, s: usize, t: usize) {
        let n = g.len();
        let (d0, e_t) = (source_vec(n, s), target_onehot(n, t));
        let (cost, route, no_route) = dijkstra_normal(g, &d0, &e_t);
        // Bellman-Ford with k = n-1 hops gives the true shortest distance.
        let (bf_cost, _, _) = bf_normal(g, &d0, &e_t, n - 1);
        assert_eq!(cost, bf_cost, "cost mismatch s={s} t={t}");
        assert_eq!(route.len(), n);
        if no_route {
            return;
        }
        let path = decode_route(&route);
        assert_eq!(*path.first().unwrap() as usize, s);
        assert_eq!(*path.last().unwrap() as usize, t);
        let len: u16 = path.windows(2).map(|p| g[p[0] as usize][p[1] as usize]).sum();
        assert_eq!(len, cost, "route {path:?} does not add up to cost");
    }

    fn check_all_pairs(g: &Graph) {
        for s in 0..g.len() {
            for t in 0..g.len() {
                check(g, s, t);
            }
        }
    }

    #[test]
    fn fixed_graphs() {
        check_all_pairs(&size_4_graph());
        check_all_pairs(&size_8_graph());
        check_all_pairs(&straight_line(6));
        check_all_pairs(&star_graph(6));
    }

    #[test]
    fn random_graphs() {
        for seed in 0..40u64 {
            let n = 2 + (seed as usize % 11);
            let e = (seed as usize * 7) % (n * (n - 1) + 1);
            let max_cost = [1, 3, 20][seed as usize % 3]; // max_cost 1 forces lots of ties
            check_all_pairs(&random_graph(n, e, max_cost, seed));
        }
    }
}
