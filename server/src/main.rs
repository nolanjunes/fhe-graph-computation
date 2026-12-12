use std::net::{TcpListener, TcpStream};

use common::*;
use tfhe::safe_serialization::{safe_deserialize, safe_serialize};
use tfhe::{set_server_key, FheBool, FheUint16, ServerKey};
use std::error::Error;
use std::time::Instant;

//just so I don't have to type the whole thing out every time
type Res<T> = Result<T, Box<dyn Error>>;
mod bf;
mod dijkstra;
use bf::{bf_encrypted, BfResult};
use dijkstra::dijkstra_encrypted;

//Just make a listener and then call handle_client, which does all the key and encrypting stuff
fn main() -> Res<()> {
    let listener = TcpListener::bind(ADDR).unwrap();
    println!("Currently listening on {ADDR}");
    loop {
        let (mut stream, _) = listener.accept()?;
        if let Err(e) = handle_client(&mut stream) {
            println!("run failed: {e}");
        }
    }
}

//Function for handling calls from the client
fn handle_client(stream: &mut TcpStream) -> Res <()> {
    // Tell the client we are serving it now. The server handles one client at a
    // time, so without this a queued client would count its wait as upload time.
    send_bytes(stream, &[1u8])?;

    let sk = recv_server_key(stream)?; //Gets the server key
    set_server_key(sk.clone());
    rayon::broadcast(|_| set_server_key(sk.clone())); //broadcasts it to the different cores

    let (n, k, algo, variant) = recv_setup(stream)?;
    let name = if algo == ALGO_DIJKSTRA { "dijkstra" } else { "bf" };
    println!("{name}: n = {n}, k = {k}, variant = {variant:?}");

    //Receives the encrypted graph
    let w = recv_graph(stream, n)?;

    //Receives the encrypted query
    let (d0, e_t) = recv_query(stream, n)?;

    let t = Instant::now();
    let result = match algo {
        ALGO_BF => bf_encrypted(&w, &d0, &e_t, k, variant),
        ALGO_DIJKSTRA => dijkstra_encrypted(&w, &d0, &e_t), // always n-1 rounds, k and variant unused
        other => return Err(format!("unknown algorithm id {other}").into()),
    };

    let bf_ms = t.elapsed().as_millis() as u64;

    send_response(stream, &result)?; //Sends the result to the server
    send_bytes(stream, &bf_ms.to_le_bytes())?; //Sends the timing back to the client as well for debugging
    for ms in result.phases_ms { //then the time of each phase: init, main loop, read, route
        send_bytes(stream, &ms.to_le_bytes())?;
    }
    println!("done");
    Ok(())
}

// CLIENT/SERVER HELPER FUNCTIONS
// each one has a counterpart in client/src/main.rs
// they're all really just the same, make a variable, receive the bytes, and return

// or... write into a buffer, and stream that buffer through the TCP link

// Function to get the server key
fn recv_server_key(stream: &mut TcpStream) -> Res<ServerKey> {
    let bytes = recv_bytes(stream)?; //get the bytes
    Ok(safe_deserialize(bytes.as_slice(), KEY_LIMIT)?) // deserialize
}

fn recv_setup(stream: &mut TcpStream) -> Res<(usize, usize, u64, usize)> {
    let n = u64::from_le_bytes(recv_bytes(stream)?.as_slice().try_into()?);
    let k = u64::from_le_bytes(recv_bytes(stream)?.as_slice().try_into()?);
    let algo = u64::from_le_bytes(recv_bytes(stream)?.as_slice().try_into()?);
    let variant = u64::from_le_bytes(recv_bytes(stream)?.as_slice().try_into()?);
    Ok((n as usize, k as usize, algo, variant as usize))
}

// Getting the graph
fn recv_graph(stream: &mut TcpStream, n: usize) -> Res<Vec<Vec<FheUint16>>> {
    let mut w = Vec::new(); //make an empty vector
    for _ in 0..n { //and for each row in the graph's length
        let mut row = Vec::new(); //make a new vector for that row
        for _ in 0..n { // and for each "horizontal" length
            let bytes = recv_bytes(stream)?; // get the bytes
            let cell: FheUint16 = safe_deserialize(bytes.as_slice(), CT_LIMIT)?; //and assign the weight as a FHEUint16 value
            row.push(cell); //then push this value to the row
        }
        w.push(row); //after all values have been pushed to the row, push it to the graph
    }
    Ok(w) //returns the graph
}

fn recv_query(stream: &mut TcpStream, n: usize) -> Res<(Vec<FheUint16>, Vec<FheBool>)> {
    let mut d0 = Vec::new(); //makes a new vector for the starting node
    for _ in 0..n { //for each possible n starting vectors
        let bytes = recv_bytes(stream)?; //receive the bytes and cast it to a FheUint16
        let x: FheUint16 = safe_deserialize(bytes.as_slice(), CT_LIMIT)?;
        d0.push(x); //push and repeat for all values
    }

    //Essentially the same thing for the end vector
    let mut e_t = Vec::new();
    for _ in 0..n {
        let bytes = recv_bytes(stream)?;
        let x: FheBool = safe_deserialize(bytes.as_slice(), CT_LIMIT)?;
        e_t.push(x);
    }
    Ok((d0, e_t))
}

//Wow not a rec function!!! this is just to send the results
fn send_response(stream: &mut TcpStream, r: &BfResult) -> Res<()> {

    let mut buf = Vec::new(); //Creates the buffer
    safe_serialize(&r.cost, &mut buf, CT_LIMIT)?; //Serializes the cost to the buffer
    send_bytes(stream, &buf)?; // and sends it

    for node in &r.route { //for each node in the route
        let mut buf = Vec::new(); //make a new buffer
        safe_serialize(node, &mut buf, CT_LIMIT)?; //send the serialized value
        send_bytes(stream, &buf)?; //and sends the bytes
    }

    //wait guess what this one does
    let mut buf = Vec::new(); //makes a new buffer
    safe_serialize(&r.no_route, &mut buf, CT_LIMIT)?; //serializes it
    send_bytes(stream, &buf)?; //and sends it
    Ok(())
}