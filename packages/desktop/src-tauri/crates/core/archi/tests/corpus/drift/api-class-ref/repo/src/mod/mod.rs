#[path = "mod.i.rs"]
mod api_gen;

pub use api_gen::*;

pub fn new(_kind: &str) -> Widget {
    Widget
}

pub fn build() -> String {
    String::new()
}
