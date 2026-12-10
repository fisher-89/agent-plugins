pub struct Widget;

impl WidgetProtocol for Widget {
    fn new(kind: String) -> Widget {
        Widget { kind }
    }

    fn build() -> String {
        String::new()
    }

    fn label(&self) -> String {
        String::new()
    }
}
