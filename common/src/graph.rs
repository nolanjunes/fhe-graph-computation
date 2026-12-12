use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

pub const INF: u16 = (1 << 15) - 1;
pub type Graph = Vec<Vec<u16>>;

//Just some basic graph constructor functions

//This one just makes an empty graph of a certain size n
pub fn empty(n: usize) -> Graph {
    let mut g = vec![vec![INF; n]; n];
    for v in 0..n {
        g[v][v] = 0;
    }
    g
}

//This one makes an edge between two values, UNDIRECTED
pub fn add_edge(g: &mut Graph, u: usize, v: usize, c:u16) {
    g[u][v] = c;
    g[v][u] = c;
}
//This one makes a DIRECTED edge between 2
pub fn add_directed(g: &mut Graph, u: usize, v: usize, cost: u16) {
    g[u][v] = cost;
}

//This is the one hot encoded (kinda) start vector, where it assigns a 0 if it's the right one, a 0 otherwise
pub fn source_vec(n: usize, s: usize) -> Vec<u16> {
    (0..n).map(|v| if v == s { 0 } else { INF }).collect()
}

//This is for one hot encoding the target
pub fn target_onehot(n: usize, t: usize) -> Vec<bool> {
    (0..n).map(|v| v == t).collect()
}


// Some Test Graphs


//Worst case graph
pub fn straight_line(n: usize) -> Graph {
    let mut g = empty(n);
    for v in 0..n-1 {
        add_edge(&mut g, v, v+1, 1);
    }
    g
}

//Random graph I tested like 2 things on
pub fn star_graph(n: usize) -> Graph {
    let mut g = empty(n);
    for v in 1..n {
        add_edge(&mut g, 0, v, 1);
    }
    g
}



// Small fixed graphs used by the plaintext and encrypted Dijkstra tests
pub fn size_4_graph() -> Graph {
    let mut g = empty(4);
    add_edge(&mut g, 0, 1, 1);
    add_edge(&mut g, 0, 3, 3);
    add_edge(&mut g, 1, 2, 2);
    add_edge(&mut g, 1, 3, 5);
    add_edge(&mut g, 2, 3, 1);
    g
}

pub fn size_8_graph() -> Graph {
    let mut g = empty(8);
    add_edge(&mut g, 0, 1, 1);
    add_edge(&mut g, 0, 3, 3);
    add_directed(&mut g, 1, 2, 2);
    add_edge(&mut g, 1, 3, 5);
    add_edge(&mut g, 2, 3, 1);
    add_edge(&mut g, 4, 7, 1);
    add_edge(&mut g, 0, 4, 2);
    add_directed(&mut g, 6, 7, 3);
    add_edge(&mut g, 3, 6, 5);
    add_directed(&mut g, 2, 7, 6);
    add_edge(&mut g, 0, 5, 2);
    add_edge(&mut g, 3, 5, 4);
    add_directed(&mut g, 4, 3, 7);
    add_edge(&mut g, 1, 4, 3);
    add_edge(&mut g, 2, 6, 1);
    g
}

pub fn random_graph(n: usize, e: usize, max_cost: u16, seed:u64) -> Graph {

    //Just some safety checks, mainly on making sure the max cost was positive and edges were valid
    assert!(e <= n * (n - 1), "at most n*(n-1) directed edges fit");
    assert!(max_cost >= 1);
    
    let mut rng = StdRng::seed_from_u64(seed); //Make a random number
    let mut g = empty(n); //get an empty graph
    let mut n_added = 0; //check the number of edges added
    while n_added < e { //while you still need edges
        let u = rng.random_range(0..n); //Pick a random starting vertex
        let v = rng.random_range(0..n); //pick a random ending vertex
        if u != v && g[u][v] == INF{ //if they're not equal and hasn't already been written
            add_directed(&mut g, u, v, rng.random_range(1..=max_cost)); //add a directed graph between the two points
            n_added += 1; //and increment n_added
        }
    }
    g
}