use std::net::TcpListener;

use common::*;
use tfhe::prelude::*;
use tfhe::safe_serialization::{safe_deserialize, safe_serialize};
use tfhe::{set_server_key, FheUint16, ServerKey};

fn main(){
    let listener = TcpListener::bind(ADDR).unwrap();
    println!("Currently listening on {ADDR}");
    let (mut stream, _) = listener.accept().unwrap();


    let bytes = recv_bytes(&mut stream).unwrap();
    let sk: ServerKey = safe_deserialize(bytes.as_slice(), KEY_LIMIT).unwrap();
    set_server_key(sk.clone());
    rayon::broadcast(|_| set_server_key(sk.clone()));


    let bytes = recv_bytes(&mut stream).unwrap();
    let x: FheUint16 = safe_deserialize(bytes.as_slice(), CT_LIMIT).unwrap();
    let y = (&x + 1u16).min(1u16 << 15);


    let mut out = Vec::new();
    safe_serialize(&y, &mut out, CT_LIMIT).unwrap();
    send_bytes(&mut stream, &out).unwrap();


    println!("done")
}