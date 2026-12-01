use std::net::TcpStream;

use common::*;
use tfhe::prelude::*;
use tfhe::safe_serialization::{safe_deserialize, safe_serialize};
use tfhe::{generate_keys, ConfigBuilder, FheUint16};


fn main() -> Result <(), Box<dyn std::error::Error>> {
    let (ck, sk) = generate_keys(ConfigBuilder::default().build());
    let mut stream = TcpStream::connect(ADDR)?;

    let mut buf = Vec::new();
    safe_serialize(&sk, &mut buf, KEY_LIMIT)?;
    send_bytes(&mut stream, &buf)?;

    let x = FheUint16::encrypt(67u16, &ck);
    let mut buf = Vec::new();
    safe_serialize(&x, &mut buf, CT_LIMIT)?;
    send_bytes(&mut stream, &buf)?;


    let bytes = recv_bytes(&mut stream)?;
    let y: FheUint16 = safe_deserialize(bytes.as_slice(), CT_LIMIT)?;
    let result: u16 = y.decrypt(&ck);
    println!("Sent 67, got back {result}");
    Ok(())
}