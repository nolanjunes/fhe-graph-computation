use std::io::{Read, Result, Write};
pub mod graph;
pub mod bf;
pub mod dijkstra;

// Which algorithm the server should run (sent as part of the setup message).
pub const ALGO_BF: u64 = 0;
pub const ALGO_DIJKSTRA: u64 = 1;

pub const ADDR: &str = "127.0.0.1:5877";
pub const KEY_LIMIT: u64 = 1 << 30;
pub const CT_LIMIT: u64 = 1 << 20;

//This is just the helper functions for writing bytes, we're just using 2 different ports and communicating between them

//For sending bytes, you need to broadcast the number of bytes you're sending before, then the number of bytes
pub fn send_bytes(w: &mut impl Write, bytes: &[u8]) -> Result <()>{
    w.write_all(&(bytes.len() as u64).to_le_bytes())?; 
    w.write_all(bytes)
}

//For receiving bytes
pub fn recv_bytes(r: &mut impl Read) -> Result <Vec<u8>>{
    let mut len = [0u8; 8]; //Gets thet length
    r.read_exact(&mut len)?; //Reads only that many bytes
    let mut buf = vec![0u8; u64::from_le_bytes(len) as usize]; //Makes a buffer from that gotten length
    r.read_exact(&mut buf)?; //and reads the buffer
    Ok(buf) //returns the buffer
}