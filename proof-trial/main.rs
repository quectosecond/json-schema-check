
mod cases {
    use crate::compile::*;
    use crate::sem::*;

    fn object(names: &[&str], props: &[Option<usize>], additional: Option<usize>, required: &[usize]) -> Op {
        Op::Object(ObjSpec { names: names.iter().map(|n| n.to_string()).collect(), props: props.to_vec(), additional, required: required.to_vec() })
    }

    /// (name, program, graph): the graph written by hand, as `graph.rs`
    /// would give it.
    pub fn all() -> Vec<(&'static str, Program, Graph)> {
        let sub = |ops: Vec<Op>| Sub { ops };
        let names: Vec<String> = (0..12).map(|k| format!("property-{k:02}")).collect();
        let names: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        vec![
            // {"type":"object","properties":{"id":int,"name":str,"at":{"properties":{"x":num,"y":num},"required":["x","y"]}},"required":["id","at"]}
            ("small", Program { root: 0, subs: vec![
                sub(vec![Op::Type(4), object(&["id", "name", "at"], &[Some(1), Some(2), Some(3)], None, &[0, 2])]),
                sub(vec![Op::Type(64)]), sub(vec![Op::Type(32)]),
                sub(vec![object(&["x", "y"], &[Some(4), Some(4)], Some(5), &[0, 1])]),
                sub(vec![Op::Type(16)]), sub(vec![Op::False]),
            ] }, Graph { on_cycle: vec![false; 6], carries: vec![false; 6], h: vec![2, 0, 0, 1, 0, 0] }),
            // twelve names, three required, the last a nested object
            ("wide", Program { root: 0, subs: vec![
                sub(vec![object(&names, &[Some(1), Some(2), Some(1), Some(2), Some(1), None, Some(1), Some(1), Some(2), Some(1), Some(1), Some(3)], Some(2), &[0, 5, 11])]),
                sub(vec![Op::Type(64)]), sub(vec![Op::Type(32)]),
                sub(vec![object(&["x"], &[Some(1)], None, &[0])]),
            ] }, Graph { on_cycle: vec![false; 4], carries: vec![false; 4], h: vec![2, 0, 0, 1] }),
            // {"properties":{"value":int,"next":{"$ref":"#"},"kids":{"items":{"$ref":"#"}}},"required":["value"]}
            ("cycle", Program { root: 0, subs: vec![
                sub(vec![object(&["value", "next", "kids"], &[Some(1), Some(2), Some(3)], None, &[0])]),
                sub(vec![Op::Type(64)]), sub(vec![Op::Ref(0)]), sub(vec![Op::Items(2), Op::Not(1)]),
            ] }, Graph { on_cycle: vec![true, false, true, true], carries: vec![true, false, true, true], h: vec![1, 0, 1, 1] }),
            // {"$ref":"#"}: no instance is valid
            ("loop", Program { root: 0, subs: vec![sub(vec![Op::Ref(0)])] }, Graph { on_cycle: vec![true], carries: vec![true], h: vec![1] }),
        ]
    }
}

fn main() {
    use compile::{compile, Form};
    let show = std::env::args().nth(1);
    for (name, p, g) in cases::all() {
        for (form, f) in [("two stages", Form::TwoStage), ("arms", Form::Arms), ("table", Form::Table)] {
            match compile(&p, &g, f) {
                None => println!("{name}, {form}: left to the runtime"),
                Some(m) => {
                    let text = print::module(&m);
                    println!("{name}, {form}: {} functions, {} lines of Rust", m.ir.len(), text.lines().count());
                    if show.as_deref() == Some(name) {
                        println!("{text}");
                    }
                }
            }
        }
    }
}
