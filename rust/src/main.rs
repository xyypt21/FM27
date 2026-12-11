#![cfg(windows)]
#![doc = include_str!("README.md")]
#![doc = include_str!("main.md")]

mod ability;
mod bridge;
mod human;
mod players;
mod upstream;

#[cfg(any(test, doc))]
mod tests;

fn main() {
    bridge::run_bridge();
}
