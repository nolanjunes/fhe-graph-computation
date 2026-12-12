use common::graph::Graph;
use tfhe::prelude::*;
use tfhe::{ClientKey, FheBool, FheUint16};

//This just encrypts the graph given a specific client key and returns a 2D array of encrypted integers
pub fn encrypt_graph(g: &Graph, ck: &ClientKey) -> Vec<Vec<FheUint16>> {
    g.iter() //So iterate over the graph
        .map(|row| row.iter().map(|&c| FheUint16::encrypt(c, ck)).collect()) //and act on each row by encrypting every value in the row
        .collect()
}

//For encrypting the query, takes in the source d, the destination e_t, and the client key and returns w one hot encoded vectors
pub fn encrypt_query(d0 :&[u16], e_t: &[bool], ck: &ClientKey) -> (Vec<FheUint16>, Vec<FheBool>) {
    let d0_enc = d0.iter().map(|&x| FheUint16::encrypt(x, ck)).collect();
    let e_t_enc = e_t.iter().map(|&b| FheBool::encrypt(b, ck)).collect();
    (d0_enc, e_t_enc)
}