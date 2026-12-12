use tfhe::prelude::*;
use tfhe::{FheBool, FheUint16, FheUint8};
use common::graph::INF;
use rayon::prelude::*;
use std::time::Instant;

// Graph result data structure
pub struct BfResult {
    pub cost: FheUint16,
    pub route: Vec<FheUint8>,
    pub no_route: FheBool,
    /// Server time per phase in ms: [init, main_loop, read, route].
    pub phases_ms: [u64; 4],
}

//Understanding some basic functions:

// let selection = cur.eq(v as u8); -> Creates a one hot encoding vector to find where the current value equals v

//  next = &next + selection.select(&preds[i][v], &FheUint8::encrypt_trivial(0u8)); -> Uses addition as all of the values where
// the "probe" value equals the true value of v, for all v iterations, only 1 actually updates it
// This same logic is the same for a couple of the other functions
//



// helper function just so I don't need to call this 20 times
fn trivial8(x: usize) -> FheUint8 {
    FheUint8::encrypt_trivial(x as u8)
}

//Main loop, takes in the graph w, the encrypted starting vector d0, destination e_t, steps k, and which variant to  use
pub fn bf_encrypted(w: &[Vec<FheUint16>], d0: &[FheUint16], e_t: &[FheBool], k: usize, variant: usize) -> BfResult {
    let n = w.len(); //Find the number of nodes in the graph
    // ---- init
    let t0 = Instant::now();
    let mut d = d0.to_vec(); //Starting vector, one_hot_encoded
    let mut preds: Vec<Vec<FheUint8>> = Vec::new(); //Just the predecessors
    let init_ms = t0.elapsed().as_millis() as u64;

    // ---- main loop
    let t0 = Instant::now();
    for _ in 0..k { //For each iteration
        let d_prev = d; //Set the previous distance to the results from the first round to compare

        ////Branch off depeding on which variant to use
        let (new_d, pred): (Vec<FheUint16>, Vec<FheUint8>) = match variant {
            0 => (0..n).map(|v| relax_chain(w, &d_prev, v)).unzip(),
            1 => (0..n).into_par_iter().map(|v| relax_chain(w, &d_prev, v)).unzip(),
            _ => (0..n).into_par_iter().map(|v| relax_tree(w, &d_prev, v)).unzip(),
        };
        d = new_d; //update the value of d
        preds.push(pred); //and push the predecessors to the predecessors array
    }
    let loop_ms = t0.elapsed().as_millis() as u64;

    //Find the total cost of the route
    // ---- read: d[t] and t, picked with the one-hot e_t
    let t0 = Instant::now();
    let mut cost = FheUint16::encrypt_trivial(0u16);

    //In order to do this oblivoiusly, we need to loop over all nodes no matter what
    //Somewhat in line with the encrypted endpoints where it adds |V| to decrypting
    //It queries e_t which is the destination OHE (one hot encoding), and if that result is valid, select that distance value
    for v in 0..n{
        cost = &cost + e_t[v].select(&d[v], &FheUint16::encrypt_trivial(0u16));
    }

    //If no route can be found, used for the k tests
    let no_route = cost.eq(INF);

    //Route finding
    let mut cur = FheUint8::encrypt_trivial(0u8);

    //Similarly we have to run this on all nodes just due to the fact of obliviousness (that's a word I swear)
    //This loop just finds the node value v which is equal to the destination OHEV
    for v in 0..n{
        cur = &cur + e_t[v].select(&FheUint8::encrypt_trivial(v as u8), &FheUint8::encrypt_trivial(0u8));
    }

    let read_ms = t0.elapsed().as_millis() as u64;

    //Initialize with the final node
    // ---- route: walk the per-round predecessors back from t
    let t0 = Instant::now();
    let mut route = vec![cur.clone()];
    for i in (0..k).rev() { //Walking backwards in all of the steps, as this could be worst case k steps
        
        let mut next = FheUint8::encrypt_trivial(0u8); //Init the next variable
        for v in 0..n{ //For every node
            let selection = cur.eq(v as u8); //See if the current node is equal to the "probe" value: cur.eq(v as u8) is a OHE of "am I at node v?"
            next = &next + selection.select(&preds[i][v], &FheUint8::encrypt_trivial(0u8)); //Selects the predecessor of that OHE at v
        }
        cur = next; //Set the current node to the next
        route.push(cur.clone()); //Add the current node to the 
    }

    let route_ms = t0.elapsed().as_millis() as u64;

    // Returns the final type to the client, still encrypted
    BfResult {cost, route, no_route, phases_ms: [init_ms, loop_ms, read_ms, route_ms]}
}


//This is for the linear parallelization, inputs are the graph and the previous iteration of distances, and the node it needs to calculate
// It then returns the distance and predecessor, essentially just implementing B-F
fn relax_chain(w: &[Vec<FheUint16>], d_prev: &[FheUint16], v: usize) -> (FheUint16, FheUint8) {
    let mut dv = d_prev[v].clone(); // Copying the value of the previous distance to that node
    let mut pv = trivial8(v); //Encrypted the value of v
    for u in 0..w.len() { //For each node in the graph
        if u == v { continue; } //Skip over the horizontal vertices
        let cand = &d_prev[u] + &w[u][v]; //Set the candidate equal to the distance from the "probe" plus the distance to the desired node
        let better = cand.lt(&dv); // Do a comparison to see if it's better than the current distance
        dv = better.select(&cand, &dv); // Select the better distance
        pv = better.select(&trivial8(u), &pv); // Select the better predecessor
    }
    (dv, pv) // Return the pair of updated distance, updated predecessor
}

//Essentially the same relaxation as above but for a tournament style comparison
//Did get some AI assistance on this one, just cuz some of these functions are kinda complicated ngl, Rust is weird
fn relax_tree(w: &[Vec<FheUint16>], d_prev: &[FheUint16], v: usize) -> (FheUint16, FheUint8) {

    let mut cands: Vec<(FheUint16, FheUint8)> = vec![(d_prev[v].clone(), trivial8(v))]; //Create the candidate sets, the first is just the distance to v and v
    
    //This is where Rust is weird imo
    let others: Vec<(FheUint16, FheUint8)> = (0..w.len()) //For all index values in the range of the graph
        .into_par_iter() // parallelize it
        .filter(|&u| u != v) // don't compare self nodes
        .map(|u| ((&d_prev[u] + &w[u][v]), trivial8(u))) // and then this is essentially a lambda function from python where it calls |u| to update the distance for theat node
        .collect(); 
    cands.extend(others); // and then collects all of the possible candidate for this one input node v 

    while cands.len() > 1 { //So while they're still possible candidates
        cands = cands.par_chunks(2).map(|pair| { //Run a long lambda function that essentially
                if pair.len() == 1 { //Checks if it's the only one
                    return pair[0].clone(); //and then returns it
                }
                let (a, b) = (&pair[0], &pair[1]); //else it maps them to variables
                let take_b = b.0.lt(&a.0); //compares them
                (take_b.select(&b.0, &a.0), take_b.select(&b.1, &a.1)) //and only return the ones that are higher, 
            })
            // For the above loop, b.0 and a.0 are the first element in the tuples created for the candidates
            // so the x.0 refers to the distance, and the x.1 representst the node, so that select is essentially just 
            // obliviously choosing which of the values to keep and which to get rid of
            .collect();
    }
    cands.pop().unwrap() //And then take the top of the stack and unwrap the values
}