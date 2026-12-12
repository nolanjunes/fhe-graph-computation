use crate::graph::{Graph, INF};

fn select<T: Copy>(c: bool, a:T, b:T) -> T {if c { a } else { b }}

pub fn bf_normal(w: &Graph, d0: &[u16], e_t: &[bool], k:usize) -> (u16, Vec<u8>, bool) {
    let n = w.len();
    let mut d = d0.to_vec();
    let mut preds: Vec<Vec<u8>> = Vec::new();

    //yeah I don't really  need to explain the plaintext version imo, you've seen bellman-ford before
    for _ in 0..k {
        let d_prev = d.clone();
        let mut pred: Vec<u8> = (0..n as u8).collect();
        for v in 0..n {
            for u in 0..n {
                let cand = d_prev[u].wrapping_add(w[u][v]).min(INF);
                let better = cand < d[v];
                d[v] = select(better, cand, d[v]);
                pred[v] = select(better, u as u8, pred[v]);
            }
        }
        preds.push(pred);
    }
    //gets the cost
    let mut cost = 0u16;
    for v in 0..n{
        cost += select(e_t[v], d[v], 0);
    }
    //checks if there's a valid route
    let no_route = cost == INF;

    //finds the route by backtracking through
    let mut cur = 0u8;
    for v in 0..n{
        cur += select(e_t[v], v as u8, 0);
    }
    //although this is done very similar to how the encrypted one in implemented
    let mut route = vec![cur];
    for i in (0..k).rev() {

        let mut next = 0u8;
        for v in 0..n{
            next += select(cur == v as u8, preds[i][v], 0);
        }
        cur = next;
        route.push(cur);
    }

    (cost, route, no_route)
}

//Decoding the route
pub fn decode_route(route_backward: &[u8]) -> Vec<u8> {
    let mut r = route_backward.to_vec(); //So we initially return the route backward, just as a product of how we got the predecessors
    r.dedup(); //Each route is of length k, as the server can't know the value, when a hop doesn't improve it goes back to itself, so removing the duplicates returns only when it makes a hop
    r.reverse(); // Reverse it so it goes front to back instead of back to front
    r //return the route
}