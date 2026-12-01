use talkbank_derive::SpanShift;
use talkbank_model::SpanShift as _;

struct Frozen;

#[derive(SpanShift)]
struct Active<T> {
    value: T,
}

fn main() {
    let node = Active { value: Frozen };
    let _ = node.try_map_spans(&mut |span| Ok::<_, ()>(span));
}
