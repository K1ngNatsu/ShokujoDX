//! The probes of the audits: random and wrong values for the work of a phase
//! (`docs/design/notes/testing.md`). Most of them take long and run by hand:
//! `cargo test --release -p emb-cli --test probes p21_probe -- --ignored
//! --nocapture`. Run the probes of one file at a time: some of them change
//! the folder and the panic messages of the process.

mod old_designs;
mod p18_probe;
mod p20_probe;
mod p21_probe;
mod p22_probe;
mod p23_probe;
mod p24_probe;
mod p25_probe;
mod p26_probe;
mod p27_probe;
mod p29_probe;
mod p31_probe;
mod p33b_probe;
mod p34_probe;
