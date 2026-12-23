#!/usr/bin/env bash
# The proof trial of stage 10's generator (CODEGEN-PROOF.md). Not a merge
# check.
#
#   proof-trial/run.sh split      step 10.5b's shape in small (split/): the
#                                 theorem for every program, and one module
#                                 the generator wrote proved against it
#   proof-trial/run.sh forms      which printed Rust forms Verus takes
#   proof-trial/run.sh gen        the larger proof (gen/): the emitters of
#                                 the three object forms, the depth counted
#   proof-trial/run.sh controls   copies of it, each broken in one place,
#                                 that Verus must reject
#   proof-trial/run.sh run        the proved compile step run on four
#                                 programs, its tree printed as Rust
#   proof-trial/run.sh modules    the fallback: per-module proofs by size
#   proof-trial/run.sh all
#
# Needs the prebuilt Verus 0.2026.10.04.426d8b0 that smalti-json and es-regex
# pin, at VERUS_DIR, and rustc 1.98.1 by rustup. Works offline. Output goes
# to OUT (bench/out/pfw/run by default).
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
OUT="${OUT:-$HERE/../../../pfw/run}"
VERUS_DIR="${VERUS_DIR:-$HOME/verus/verus-0.2026.10.04.426d8b0}"
THREADS="${THREADS:-2}"
[ ! -f "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"
export RUSTUP_AUTO_INSTALL=0 VERUS_Z3_PATH="$VERUS_DIR/z3"
export http_proxy=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9
export HTTP_PROXY=$http_proxy HTTPS_PROXY=$https_proxy
mkdir -p "$OUT"

VERUS=(nice -n 19 "$VERUS_DIR/verus" --edition=2021 --num-threads "$THREADS" --triggers-mode silent)
verus() { "${VERUS[@]}" "$@"; }

# report <label> <file> <flags..>: the result and the solver's resource units.
report() {
    local label=$1 f=$2; shift 2
    verus "$f" --crate-type=lib --time --output-json "$@" > "$OUT/$label.json" 2> "$OUT/$label.err"
    perl -0ne 'my ($v)=/"verified":\s*(\d+)/; my ($e)=/"errors":\s*(\d+)/; my ($r)=/"rlimit-run":\s*(\d+)/; my ($s)=/"smt-run":\s*(\d+)/; printf "%-24s %4s verified %3s errors  %9.2f M units  %7d ms solver\n", "'"$label"'", $v//"-", $e//"-", ($r//0)/1e6, $s//0;' "$OUT/$label.json"
}

split() {
    report split "$HERE/split/lib.rs"
    for m in program step rt order; do report "split: $m" "$HERE/split/lib.rs" --verify-only-module $m; done
    # The module proved is the accepted text: without the proof's lines and
    # arguments, the same code.
    bash "$HERE/module/forms.sh" "$OUT/forms" "${VERUS[@]}" > "$OUT/forms.txt"
    sed '1,/^\/\/ ---- the module ----$/d; /\/\/ +$/d; s/, Tracked(nr): Tracked<&mut bool>//; s/Tracked(nr): Tracked<&mut bool>//; s/, Tracked(&mut nr)//; s/, Tracked(nr)//g; s/Tracked(nr)//g; s/ -> (r: bool)$/ -> bool/; /^} \/\/ verus!$/d' "$HERE/split/order.rs" | squeeze > "$OUT/order.stripped"
    squeeze < "$OUT/forms/accepted" > "$OUT/order.accepted"
    if cmp -s "$OUT/order.stripped" "$OUT/order.accepted"; then echo "ok    the module proved is the accepted text"; else echo "FAIL  the module proved is not the accepted text"; fi
}
# The code without blanks and attributes, a function a line, sorted.
squeeze() { tr -d ' \n' | sed 's/#\[cold\]//g; s/#\[inline\((never)\)\?\]/\n/g; s/^\/\/\/Theverdict\.//; s/\/\/\/Near[a-z:]*\x27s\.//' | sort; }

forms() {
    bash "$HERE/module/forms.sh" "$OUT/forms" "${VERUS[@]}" | cut -c1-200
    bash "$HERE/forms/forms.sh" "$OUT/f" "${VERUS[@]}"
}

gen() { report gen "$HERE/gen/lib.rs"; }

# c <name> <file> <perl substitution> <what is wrong>: must be rejected.
c() {
    local src=${FROM:-gen} d="$OUT/controls/${FROM:-gen}-$1"
    rm -rf "$d"; mkdir -p "$d"; cp "$HERE/$src"/*.rs "$d/"
    perl -0pi -e "$3" "$d/$2"
    if cmp -s "$d/$2" "$HERE/$src/$2"; then echo "FAIL  $1 did not apply"; return; fi
    local log="$d/log"
    if verus "$d/lib.rs" --crate-type=lib > "$log" 2>&1; then
        echo "${5:-FAIL } $1: accepted: $4"
    elif grep -q '^verification results::.* [1-9][0-9]* errors' "$log"; then
        printf 'ok    %-22s rejected (%s): %s\n' "$1" "$(grep -E '^error: ' "$log" | grep -v aborting | sort -u | sed 's/^error: //' | paste -sd';')" "$4"
    else
        echo "FAIL  $1: no verification result"; grep -E '^error' "$log" | head -3
    fi
}

controls() {
    FROM=split
    c step_other     step.rs    's/Box::new\(use_opt\(p, o\.other\)\), o\.required\)/Box::new(Node::True), o.required)/' 'THE WRONG COMPILE STEP: `additionalProperties` forgotten'
    c step_required  step.rs    's/use_opt\(p, o\.other\)\), o\.required\)/use_opt(p, o.other)), o.required.drop_last())/' 'the step drops a required name'
    c step_ref       step.rs    's/Op::Ref\(u\) => Node::Call\(u, 2\)/Op::Ref(u) => Node::True/' 'the step lets a lone `$ref` hold'
    c step_not       step.rs    's/Op::Not\(c\) => Node::Not\(Box::new\(use_of\(p, c\)\)\)/Op::Not(c) => use_of(p, c)/' 'the step forgets a `not`'
    c cert_flat      step.rs    's/g\.rank\[f\] < g\.rank\[t\]\)\n\}/g.rank[f] <= g.rank[t])\n}/' 'a cycle allowed without a check'
    c cert_code      step.rs    's/rank\[f\] < rank\[t\]\) \{ return false/rank[f] <= rank[t]) { return false/' 'the certificate checker lets an equal rank pass'
    c text_type      order.rs   's/type_matches\(16, val\)/type_matches(32, val)/' 'printed: another type'
    c text_mask      order.rs   's/if !\(seen & 0x3 == 0x3\)/if !(seen \& 0x1 == 0x1)/' 'printed: a required name missing from the mask'
    c text_near      order.rs   's/if d \+ 2 >= 4064 \{ return near\(Tracked\(nr\)\); \}/if d + 2 >= 4064 { return false; }/' 'printed: the bound fails without the flag'
    c text_check     order.rs   's/if d \+ 2 >= 4064 \{ return near\(Tracked\(nr\)\); \}\n//' "printed: a cycle's depth check left out"
    c text_depth     order.rs   's/f0\(item, d \+ 1, Tracked/f0(item, d - 1, Tracked/' 'printed: the depth does not grow round the cycle'
    c text_arm       order.rs   's/if !\(f4\(val, d, Tracked\(nr\)\)\)/if !(f3(val))/' "printed: an arm calls another member's function"
    c text_name      order.rs   's/if key == "id" \{ 1u32 \}/if key == "ld" { 1u32 }/' 'printed: a name misspelt'
    c text_rest      order.rs   's/\{ v\.len\(\) \} else \{ rest \}\)/{ v.len() } else { rest + 1 })/' 'printed: the fifth container skipped'
    c text_len       order.rs   's/if v\.len\(\) < 2 \{/if v.len() < 3 {/' 'printed: the early length test one too high'
    FROM=gen
    c two_required   compile.rs 's/other: Box::new\(other\), required: copy_ids\(&o\.required\), defer: o\.required\.len\(\) > 0 \};\n    proof \{ lemma_two/other: Box::new(other), required: { let mut r = copy_ids(&o.required); r.pop(); r }, defer: o.required.len() > 0 };\n    proof { lemma_two/' 'two stages: one name of `required` dropped'
    c arms_required  compile.rs 's/required: copy_ids\(&o\.required\), defer: o\.required\.len\(\) > 0 \};\n    proof \{ lemma_arms/required: { let mut r = copy_ids(&o.required); r.pop(); r }, defer: o.required.len() > 0 };\n    proof { lemma_arms/' 'arms: one name of `required` dropped'
    c table_required compile.rs 's/rest: Box::new\(rest\), required: copy_ids\(&o\.required\)/rest: Box::new(rest), required: { let mut r = copy_ids(&o.required); r.pop(); r }/' 'table: one name of `required` dropped'
    c two_slot       compile.rs 's/ks\.push\(k\);\n                arms\.push\(\(ks, body\)\);/ks.push(0);\n                arms.push((ks, body));/' 'two stages: a shared arm given another slot'
    c two_merge      compile.rs 's/\*f == \*f2 && \*hops == \*h2 &&/*f == *f2 \&\&/' 'two stages: arms shared though their `$ref` hops differ'
    c arms_wrong     compile.rs 's/let c = member\(p, g, Ghost\(top\), o, Some\(k\)\);\n        arms\.push/let c = member(p, g, Ghost(top), o, None);\n        arms.push/' "arms: a member's arm runs the code of any other name"
    c table_wrong    compile.rs 's/codes\.push\(member\(p, g, Ghost\(top\), o, Some\(k\)\)\)/codes.push(member(p, g, Ghost(top), o, None))/' "table: a member's code is any other name's"
    c call_hops      compile.rs 's/Node::Call \{ f: u, hops, carry: g\.carries\[u\] \}/Node::Call { f: u, hops: 0, carry: g.carries[u] }/' 'a call does not count the `$ref`s it passes through'
    c call_depth     compile.rs 's/Node::Call \{ f: u, hops, carry: g\.carries\[u\] \}/Node::Call { f: u, hops, carry: false }/' 'a call leaves out the depth its function takes'
    c check_dropped  compile.rs 's/check: if g\.on_cycle\[t\] \{ Some\(g\.h\[t\]\) \} else \{ None \}/check: None/' "a cycle's function does not check the depth"
    c h_short        compile.rs 's/below >= g\.h\[t\]/below > g.h[t]/' "the graph's certificate accepts an \`h\` one short"
    c root_check     compile.rs 's/ \|\| g\.h\[p\.root\] >= LIMIT//' "the root's own paths are not checked against the bound"
    c ref_loop       compile.rs 's/None => return Node::False,/None => return Node::True,/' 'a loop of `$ref`s alone holds'
    c not_dropped    compile.rs 's/let n = Node::Not\(Box::new\(c\)\);/let n = c;/' '`not` forgotten'
    c any_short      compile.rs 's/let n = Node::Any\(cs\);/cs.pop(); let n = Node::Any(cs);/' '`anyOf` without its last branch'
    c flag_by_not    tree.rs    's/Out \{ r: !o\.r, near: o\.near \}/Out { r: !o.r, near: false }/' 'the flag is lost below a `not`'
    c no_flag        tree.rs    's/Out \{ r: false, near: true \}/Out { r: false, near: false }/' '`near()` fails without setting the flag'
    c find_head      table.rs   's/\(k\.2 <= 16 \|\| self\.names\[i\]\.as_str\(\) == key\)/true/' 'a lookup compares the heads of long names alone'
    c build_probe    table.rs   's/t\.slots\.set\(h, i as u32 \+ 1\);/t.slots.set(h0_exec, i as u32 + 1);/; s/let mut h = \(x >> t\.shift\) as usize;\n        let ghost h0/let mut h = (x >> t.shift) as usize; let h0_exec = h;\n        let ghost h0/' 'a name is written over the one in its bucket'
    c build_shift    table.rs   's/let shift = \(64 - b\) as u32;/let shift = (63 - b) as u32;/' "the table's shift one short"
    c walk_bit       walk.rs    's/seen = seen \| \(1u64 << s\);/seen = seen | (1u64 << (s & 31));/' "the loop sets another slot's bit"
    c walk_mask      walk.rs    's/if seen & required != required \{/if seen \& required == 0 {/' 'the loop asks for one required name, not all'
    c walk_fifth     walk.rs    's/                rest = j;\n//' 'a fifth deferred container is forgotten'
    c walk_rest      walk.rs    's/if j >= rest && is_container/if j > rest \&\& is_container/' 'the second walk starts one member late'
    c margin_zero    sem.rs     's/pub const LIMIT: u32 = 4064;/pub const LIMIT: u32 = 4096;/' 'the margin below the bound removed (expected: the subset has no fallback near the bound)' 'note '
}

run() {
    local d="$OUT/bin"; mkdir -p "$d"
    cp "$HERE"/gen/*.rs "$d/"; cat "$HERE/print.rs" > "$d/print.rs"
    { sed 's/^mod walk;/mod walk;\nmod print;/' "$HERE/gen/lib.rs"; cat "$HERE/main.rs"; } > "$d/main.rs"
    (cd "$d" && verus main.rs --compile -o trial > build.log 2>&1) || { tail -20 "$d/build.log"; return 1; }
    "$d/trial" ${SHOW:-}
}

modules() {
    "$HERE/modules.sh" "$OUT/modules"
    for f in "$OUT"/modules/*.rs; do report "$(basename "$f" .rs)" "$f" --rlimit 100; done
    # Each form broken twice: one member's test, one name of `required`.
    for f in two arms; do
        perl -0pe 's{(?s)(.*)type_matches\(64, val\)}{$1type_matches(16, val)}' "$OUT/modules/$f-008.rs" > "$OUT/wrong-$f-type.rs"
        perl -0pe 's/let r = seen & 0x55 == 0x55/let r = seen & 0x15 == 0x15/' "$OUT/modules/$f-008.rs" > "$OUT/wrong-$f-required.rs"
        for w in type required; do
            if cmp -s "$OUT/wrong-$f-$w.rs" "$OUT/modules/$f-008.rs"; then echo "FAIL  wrong-$f-$w did not apply"
            else report "wrong-$f-$w" "$OUT/wrong-$f-$w.rs"; fi
        done
    done
}

case "${1:-all}" in
    split|forms|gen|controls|run|modules) "$1" ;;
    all) split; forms; gen; controls; run; modules ;;
    *) sed -n '2,24p' "${BASH_SOURCE[0]}"; exit 2 ;;
esac
