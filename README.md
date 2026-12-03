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