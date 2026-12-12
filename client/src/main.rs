use std::error::Error;
use std::net::TcpStream;
use std::time::Instant;
use common::*;
use tfhe::prelude::*;
use tfhe::safe_serialization::{safe_deserialize, safe_serialize};
use tfhe::{generate_keys, ConfigBuilder, FheBool, FheUint16, FheUint8, ServerKey};
use common::graph::*;
use encrypt::{encrypt_graph, encrypt_query};

use common::bf::{bf_normal, decode_route};
use common::dijkstra::dijkstra_normal;

mod encrypt;


type Res<T> = Result<T, Box<dyn Error>>;

// Columns of results.csv / results_dijkstra.csv.
//   upload_ms  sending key + graph + query, counted from when the server starts serving us
//   queue_ms   waiting for the server to finish earlier clients (not part of any cost)
//   bf_ms      server compute time; init/loop/read/route_ms split it by phase
//   *_bytes    bytes on the wire, including the 8-byte length prefix of each message
const HEADER: &str = "variant,n,edges,seed,k,s,t,cost,route,correct,keygen_ms,encrypt_ms,upload_ms,bf_ms,wait_ms,\
queue_ms,init_ms,loop_ms,read_ms,route_ms,key_bytes,graph_bytes,query_bytes,resp_bytes";


// Usage:
//   client [bf] <n> <edges> <seed> <k> [variant] [s] [t]   Bellman-Ford, k hops (default)
//                       variant: 0 = baseline, 1 = rayon, 2 = tree
//   client dijkstra <n> <edges> <seed> [s] [t]               Oblivious Dijkstra, always n-1 rounds
fn main() -> Res <()>{
    let mut raw: Vec<String> = std::env::args().skip(1).collect();
    let algo = match raw.first().map(String::as_str) {
        Some("dijkstra") => { raw.remove(0); ALGO_DIJKSTRA }
        Some("bf") => { raw.remove(0); ALGO_BF }
        _ => ALGO_BF,
    }; //Gets the values that are in the command and takes the first one for the algorithm
    let mut args: Vec<usize> = raw.iter().map(|a| a.parse()).collect::<Result<_, _>>()?;
    if algo == ALGO_DIJKSTRA {
        // No hop limit for Dijkstra: slot in k = n-1 so the rest of the
        // pipeline (route of k+1 entries, CSV columns) stays the same.
        args.insert(3, args[0] - 1);
        // Variant only applies to Bellman-Ford; slot in 0 so s and t keep their positions.
        args.insert(4, 0);
    }

    let (n, e, seed, k) = (args[0], args[1], args[2] as u64, args[3]); //Gets n, e, seed, and k as the first 4 values
    let variant = *args.get(4).unwrap_or(&0); //the next is the variant, falling back to 0 if it doesn't exist

    let s = *args.get(5).unwrap_or(&0); //Source  node
    let t = *args.get(6).unwrap_or(&(n - 1)); //desintation node
    let g = random_graph(n, e, 20, seed); //Makes a random graph with the given parametnres

    // Check the CSV before the (possibly hours-long) run, not after it.
    let csv = if algo == ALGO_DIJKSTRA { "results_dijkstra.csv" } else { "results.csv" };
    check_csv_header(csv)?;

    let t0 = Instant::now(); //starts timing
    let (ck, sk) = generate_keys(ConfigBuilder::default().build()); //generates keys for tFHE
    let keygen_ms = t0.elapsed().as_millis(); //records key generation time, minimal in most cases

    let d0 = source_vec(n, s); //gets the sourece
    let e_t = target_onehot(n, t); //and the target vector
    
    let t0 = Instant::now(); //Then starts another timer to view the encryption steps, still negligible but grows as |V| does
    let w_enc = encrypt_graph(&g, &ck); //encrypts the graph
    let (d0_enc, e_t_enc) = encrypt_query(&d0, &e_t, &ck); //encrypts the queries
    let encrypt_ms = t0.elapsed().as_millis(); //records the encryption time

    let mut stream = TcpStream::connect(ADDR)?; //Connects to the stream to the server using TCP
    let t0 = Instant::now();
    recv_bytes(&mut stream)?; // server's "ready" signal
    let queue_ms = t0.elapsed().as_millis();

    //Sends all of the values over, counting the bytes of each part
    let t0 = Instant::now();
    let key_bytes = send_server_key(&mut stream, &sk)?;
    send_setup(&mut stream, n, k, algo, variant)?;
    let graph_bytes = send_graph(&mut stream, &w_enc)?;
    let query_bytes = send_query(&mut stream, &d0_enc, &e_t_enc)?;
    let upload_ms = t0.elapsed().as_millis();


    let t0 = Instant::now(); //Starts a timer after sending
    let (cost_enc, route_enc, no_route_enc, resp_bytes) = recv_response(&mut stream, k)?; //just waits for a response and gets the algorithm result
    let bf_ms = recv_u64(&mut stream)?; //the second value sent is the elapsed time
    let wait_ms = t0.elapsed().as_millis();
    // then the server time of each phase: init, main loop, read, route
    let mut phases = [0u64; 4];
    for p in phases.iter_mut() {
        *p = recv_u64(&mut stream)?;
    }
    let [init_ms, loop_ms, read_ms, route_ms] = phases;

    let cost: u16 = cost_enc.decrypt(&ck); //decrypts the cost
    let route: Vec<u8> = route_enc.iter().map(|r| r.decrypt(&ck)).collect(); //decrypts the route one by one
    let no_route: bool = no_route_enc.decrypt(&ck); //and checks if a valid route was found

    //Compare the value to the one gotten from the plaintext versions of the graph
    let expected = if algo == ALGO_DIJKSTRA { 
        dijkstra_normal(&g, &d0, &e_t)
    } else {
        bf_normal(&g, &d0, &e_t, k)
    };

    //Checks if they are even
    let correct = (cost, route.clone(), no_route) == expected;
    let route_str = if no_route {
        "none".to_string()
    } else {
        decode_route(&route).iter().map(|v| v.to_string()).collect::<Vec<_>>().join("-")
    }; //Then it decodes the route by dropping duplicates and makes it nice to print

    //Some csv formatting stuff for the results
    let line = format!(
        "{variant},{n},{e},{seed},{k},{s},{t},{cost},{route_str},{correct},{keygen_ms},{encrypt_ms},{upload_ms},{bf_ms},{wait_ms},\
{queue_ms},{init_ms},{loop_ms},{read_ms},{route_ms},{key_bytes},{graph_bytes},{query_bytes},{resp_bytes}"
    );
    println!("{line}");
    // Same columns for both; bf_ms holds the server compute time of whichever ran.
    append_csv(csv, &line)?;
    Ok(())
}


// Refuse to append to a CSV written by an older client with different columns.
fn check_csv_header(path: &str) -> Res<()> {
    match std::fs::read_to_string(path) {
        Ok(text) => match text.lines().next() {
            Some(first) if first.trim_end() != HEADER => Err(format!(
                "{path} has different columns from this client; rename or move it and rerun"
            ).into()),
            _ => Ok(()),
        },
        Err(_) => Ok(()), // no file yet
    }
}

//Writing to a csv file for the results
//Yeah this was also pretty much an AI function, I had no clue how to manipulate csvs in Rust
fn append_csv(path: &str, line: &str) -> Res<()> {
    use std::io::Write;
    let new_file = std::fs::metadata(path).map(|m| m.len() == 0).unwrap_or(true);
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    if new_file {
        writeln!(f, "{HEADER}")?;
    }
    writeln!(f, "{line}")?;
    Ok(())
}

// More TCP Communication Functions

//Sending over the server key
// All of these follow really the same thing, and it's just sending bytes over

//Reads one u64 sent by the server (timings)
fn recv_u64(stream: &mut TcpStream) -> Res<u64> {
    Ok(u64::from_le_bytes(recv_bytes(stream)?.as_slice().try_into()?))
}

//Sends one serialized message and returns its size on the wire (+8 for the length prefix)
fn send_counted(stream: &mut TcpStream, buf: &[u8]) -> Res<usize> {
    send_bytes(stream, buf)?;
    Ok(buf.len() + 8)
}

//This sends the key over
fn send_server_key(stream: &mut TcpStream, sk: &ServerKey) -> Res<usize> {
    let mut buf = Vec::new();
    safe_serialize(sk, &mut buf, KEY_LIMIT)?;
    send_counted(stream, &buf)
}

//This one has the n, e, k, algorithm, and variant
fn send_setup(stream: &mut TcpStream, n: usize, k: usize, algo: u64, variant: usize) -> Res<()> {
    send_bytes(stream, &(n as u64).to_le_bytes())?;
    send_bytes(stream, &(k as u64).to_le_bytes())?;
    send_bytes(stream, &algo.to_le_bytes())?;
    send_bytes(stream, &(variant as u64).to_le_bytes())?;
    Ok(())
}

//This one sends the graph  by iterating over all cells
fn send_graph(stream: &mut TcpStream, w: &[Vec<FheUint16>]) -> Res<usize> {
    let mut total = 0;
    for row in w {
        for cell in row {
            let mut buf = Vec::new();
            safe_serialize(cell, &mut buf, CT_LIMIT)?;
            total += send_counted(stream, &buf)?;
        }
    }
    Ok(total)
}

//This one iterates over all values in d0 and e_t and sends them all
fn send_query(stream: &mut TcpStream, d0: &[FheUint16], e_t: &[FheBool]) -> Res<usize> {
    let mut total = 0;
    for x in d0 {
        let mut buf = Vec::new();
        safe_serialize(x, &mut buf, CT_LIMIT)?;
        total += send_counted(stream, &buf)?;
    }
    for b in e_t {
        let mut buf = Vec::new();
        safe_serialize(b, &mut buf, CT_LIMIT)?;
        total += send_counted(stream, &buf)?;
    }
    Ok(total)
}

//This one receives the values from the server, and returns the path infromation
fn recv_response(stream: &mut TcpStream, k: usize) -> Res<(FheUint16, Vec<FheUint8>, FheBool, usize)> {
    let mut total = 0; //bytes received
    let bytes = recv_bytes(stream)?; //getting the respose
    total += bytes.len() + 8;
    let cost: FheUint16 = safe_deserialize(bytes.as_slice(), CT_LIMIT)?; //The first result is the cost of the graph, but encrypted
    let mut route = Vec::new(); //For the route
    for _ in 0..k + 1 { //in the range from 0 to k+1 as there's k hops
        let bytes = recv_bytes(stream)?; //get the value
        total += bytes.len() + 8;
        let node: FheUint8 = safe_deserialize(bytes.as_slice(), CT_LIMIT)?; //and store the  number as a FheUint8
        route.push(node); //and push it to the route
    }
    let bytes = recv_bytes(stream)?; //finally get the validity flag, same as before except a Bool
    total += bytes.len() + 8;
    let no_route: FheBool = safe_deserialize(bytes.as_slice(), CT_LIMIT)?;
    Ok((cost, route, no_route, total))
}