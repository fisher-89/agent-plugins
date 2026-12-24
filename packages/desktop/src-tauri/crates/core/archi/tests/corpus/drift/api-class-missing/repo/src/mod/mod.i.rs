pub trait Ops {
    fn new(kind: &str) -> Widget;
    fn build() -> String;
}

pub struct Widget;

impl Ops for () {
    fn new(kind: &str) -> Widget {
        super::new(kind)
    }

    fn build() -> String {
        super::build()
    }
}
