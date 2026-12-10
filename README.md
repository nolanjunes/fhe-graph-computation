Amazing Readme we're so back
Right now this is just a template for the repo with a quick demo for the server and client files, working on more algorithms that aren't here yet

Running Rust Files:

I lowkey still need to do a Rust vs Python Speed test to see if it actually matters loll

Make sure u have rust installed, can be installed here:
https://rust-lang.org/tools/install/


To run files (with file test.rs)
rustc test.rs
./test

You do need Virtual Studio Build Tools, can be downloaded here: (at least for Windows Machines)
https://visualstudio.microsoft.com/downloads/


The Repo Itself:

Right now at a high level it's 3 separate folders:
idk how to do bullet points in markdown so assume this is a bulletted list loll

Client: Handles basic querying and encrpyting of the endpoints


Common: Basic Functions

Will host the graphs we're testing on, plus the ground truth solution for the algorithms

Server: Party that holds the encrypted graph and does the computation.

Will end up having different rust files for each algorithm



WIP:
Right now I just have it set up to test the communication between commands and getting used to Rust (11/30) (shh I'm not procrastinating I swear)



For testing this you need to run:

cargo build --release #Takes a bit from compiling tfhe

And in separate terminals
./target/release/server
./target/release/client 3 3 1 1   # Set up to just run a random graph with # nodes, # edges, seed, #k

Oblivious Dijkstra (12/4):

Same client/server setup as Bellman-Ford, the client picks the algorithm with an optional first word:

./target/release/client 8 12 1 7 0 7            # Bellman-Ford, same as before (n, edges, seed, k, s, t)
./target/release/client dijkstra 8 12 1 0 7     # Dijkstra: n, edges, seed, s, t (no k, always n-1 rounds)

Dijkstra results go to results_dijkstra.csv (same columns, bf_ms = server compute time).
The server prints the time of each round and of each phase (init, main_loop, read, route).

Files:
common/src/dijkstra.rs  plaintext mirror (dijkstra_normal), used by the client to check the encrypted answer exactly
server/src/dijkstra.rs  encrypted version (dijkstra_encrypted), same inputs/outputs as bf_encrypted

How it works (control flow only depends on n, so the server learns nothing from timing or access pattern):
- n-1 rounds, no early stop since the destination is secret
- each round: encrypted argmin over unvisited vertices (tournament, log n depth), one-hot of the winner,
  oblivious lookup of that vertex's row of W (the O(n^2) part), relax all n edges
- route is always n entries, padded with the source, so path length is hidden (decode_route strips it)
- one-hot picks use if_then_zero + bitwise OR instead of select-with-0 + add (cheaper, no carries)

Tests:
cargo test --release -p common                                  # plaintext, checks vs bf_normal on all s,t pairs
cargo test --release -p server -- --ignored --nocapture         # real FHE on size_4_graph, ~1.5 min
