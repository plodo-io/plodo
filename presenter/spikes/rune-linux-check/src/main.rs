use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, col, el, text};

#[derive(Default)]
struct State;

fn view(_: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let swatch = el().key("swatch").size(120.0, 80.0).radius(12.0).fill(tok::accent(0, true));
    col().w_full().h_full().center().gap(16.0).fill(t.bg)
        .child(swatch)
        .child(text("plodo rune check").font(type_::TITLE).color(t.text))
}

fn main() {
    rune::run(AppSpec::<State> {
        ..AppSpec::new("rune-linux-check", (382.0, 674.0), State::default, view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn headless_runtime_lays_out_the_swatch() {
        let mut rt = Runtime::new(State, view, (382.0, 674.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("swatch").is_some());
    }
}
