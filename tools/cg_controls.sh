#!/usr/bin/env bash
# The controls of the generator's checks (CODEGEN.md, "Deciding and
# printing", and step 10.5's differential): one-line breaks of the
# generator, each of which must be caught, and by the check meant for it:
#
#   reading   what was printed does not read back as the tree (codegen/read.rs;
#             the build script stops)
#   build     rustc refuses the module
#   deciding  the differential: the tree itself differs from the runtime
#   printing  the differential: the tree gives the runtime's verdict, the
#             code does not
#   reports   the differential: every verdict is the runtime's, a report of
#             `validate` or `validate_with` is not (step 10.4)
#   tests     another test (the near-bound tests, the suite, the cases, the
#             golden output); not the pinned sources, which any change of the
#             text fails
#
# For each control: a copy of this checkout (its tracked sources as they
# stand, the dependencies beside it shared) under OUT/<name>, the break
# applied with sed (the copy must then differ from the checkout in exactly
# the lines the control names), and codegen-tests' tests run in it.
# OUT/controls.txt gets a line a control: what caught it, NOT CAUGHT, or
# NOT AS MEANT. JSC_CG_DIFF, if set, gives the differential's parts (then
# the differential alone runs, and the controls meant for `tests` cannot be
# caught). Run it where cargo builds the validator (the maintainer's
# container):
#
#   tools/cg_controls.sh OUT PARALLEL [CONTROL...]     (default: all)
set -uo pipefail
[ $# -ge 2 ] || { sed -n '2,25p' "$0" >&2; exit 2; }
out=$1 par=$2
mkdir -p "$out"
out=$(realpath "$out")
root=$(cd "$(dirname "$0")/.." && pwd)
shift 2

D=src/codegen/decide.rs
L=src/codegen/plan.rs
T=src/codegen/tree.rs
P=src/codegen/print.rs
R=src/codegen/rt.rs
M=src/codegen/mod.rs
# name, file, the number of lines the break changes, what must catch it, sed
# script.
CONTROLS=(
  # A wrong decision.
  "operand|$D|1|deciding|s/Some(Node::Count(Rel::Le, m))/Some(Node::Count(Rel::Le, m + 1))/"
  "branches|$D|1|deciding|s/then: branch(th),/then: branch(el),/"
  "dispatch-type|$D|1|deciding|s/types: b.types,/types: 0,/"
  "dispatch-tag|$D|1|deciding|s/tag: (tagged && (b.required/tag: (false \&\& (b.required/"
  "table-required|$D|1|deciding|s/^                required: !spec.required.is_empty(),/                required: false,/"
  "required-dropped|$D|1|deciding|s/Required::Word(spec.required_mask)/Required::Word(0)/"
  # Functions that differ in their lead types alone are shared. (Every call made
  # the function's own, the break until step 10.5c, gives functions that only
  # call themselves, which rustc refuses before the differential runs.)
  "shared|$L|1|deciding|s/else { group\[&n\] });$/else { group[\&n] }); if let Code::Value(v) = \&mut code { v.lead = None; }/"
  # Member arms merged (step 10.5d) though they ask something else, though they
  # enter one function at different depths, or with their slots lost.
  "arms-unequal|$T|1|deciding|s/find(|(_, a)| \*a == ask)/find(|(_, a)| a.patterns == ask.patterns \&\& a.other == ask.other)/"
  "arms-deeper|$T|1|tests|s/find(|(_, a)| \*a == ask)/find(|(_, a)| *a == ask || matches!((\&a.own, \&ask.own), (Some(Use::Call(x)), Some(Use::Call(y))) if x.f == y.f))/"
  "arm-dropped|$T|1|deciding|s/Some((same, _)) => same.extend(ks),/Some(_) => drop(ks),/"
  # A name left out of its switch (step 10.8), or looked for by another byte
  # than the one its names are grouped by.
  "switch-lost|$D|1|deciding|s/^            lengths.entry(n.len()).or_default().push(k as u32);$/            if k + 1 < names.len() { lengths.entry(n.len()).or_default().push(k as u32); }/"
  "switch-byte|$D|1|deciding|s/(len, Among::Byte { at, bytes })/(len, Among::Byte { at: at.saturating_sub(1), bytes })/"
  # A wrong decision on the depth: the near-bound tests'; but a check
  # dropped leaves a function that can only call itself, which rustc refuses.
  "ref-hops|$D|1|tests|s/chain((hops > 0).then_some(hops))/chain(None)/"
  "check-dropped|$D|1|build|s/check: on_cycle.then(/check: (false \&\& on_cycle).then(/"
  "margin|$D|1|tests|s/const MARGIN: u32 = 32;/const MARGIN: u32 = 0;/"
  "h-short|$D|1|tests|s/\(check: on_cycle.then(|| self.g.h\[t as usize\]\)),/\1.saturating_sub(1)),/"
  "margin-h|$D|2|tests|s/const MARGIN: u32 = 32;/const MARGIN: u32 = 0;/; s/\(check: on_cycle.then(|| self.g.h\[t as usize\]\)),/\1.saturating_sub(1)),/"
  "margin-20|$D|1|tests|s/const MARGIN: u32 = 32;/const MARGIN: u32 = 20;/"
  # `propertyNames` on the name (round 79): a type without `string` taken as
  # asking a string nothing; a `const` dropped (the random schemas hold none:
  # the trees' test and the suite catch it); a name's list printed as `!=`, and
  # past eight strings the switch's answer the other way round.
  "pn-leaf|$D|1|deciding|s/_ if s.leaf != 0 => return (s.leaf & types::STRING != 0).then(Vec::new),/_ if s.leaf != 0 => return Some(Vec::new()),/"
  "pn-const|$D|1|tests|s/Constant::Str(s) => lists.push(vec!\[s.to_string()\]),/Constant::Str(_) => {}/"
  "pn-in|$P|1|printing|s/|w, s| put!(w; \"key == \", Lit(s))/|w, s| put!(w; \"key != \", Lit(s))/"
  "pn-switch|$P|1|printing|s/\"(key) != u32::MAX\"/\"(key) == u32::MAX\"/"
  # A wrong name, number or string printed.
  "name|$P|1|reading|s/Name::Sub(t, true) => format!(\"f{t}_a\"),/Name::Sub(t, true) => format!(\"f{t}\"),/"
  "number|$P|1|reading|s/sign(\*rel), \" \", \*n, \")/sign(*rel), \" \", *n + 1, \")/"
  "places|$P|1|reading|s/\"(\", \*lo, \" <= i \&\& i <= \", \*hi,/\"(\", *hi, \" <= i \&\& i <= \", *lo,/"
  "string|$P|1|reading|s/^            '.n' => out.push_str(\"..n\"),$/            '\\\\n' => out.push_str(\"\\\\\\\\t\"),/"
  "unmarked|$P|1|reading|s/sign(\*rel), \" \", \*n, \")/sign(*rel), \" \", n.to_string().as_str(), \")/"
  # A wrong form.
  "sign|$P|1|printing|s/^        Rel::Ge => \">=\",/        Rel::Ge => \">\",/"
  "dup-dropped|$P|1|printing|s/\"if rt::is_container(val) { \");/\"if rt::is_container(val) { if slot != u32::MAX \&\& def[..n].iter().any(|e| e.is_some_and(|e| e.0 == slot)) { continue; } \");/"
  "one-of-two|$P|1|printing|s/\" { if n { return false; } n = true; \"/\" { n = true; \"/"
  "contains-count|$P|1|printing|s/\"if contained < \", c.least/\"if contained + 1 < \", c.least/"
  "uneval-mark|$P|1|printing|s/let set = if marks { \"a.props.set(j); \" } else/let set = if marks { \"\" } else/"
  "pattern-matched|$P|1|printing|s/{ \"matched = true; \" }/{ \"\" }/"
  "frame-depth|$P|1|tests|s/\"let d = d + 1;.n\"/\"let d = d;\\\\n\"/"
  # A switch on the characters, not the bytes, and one that takes a string of
  # a name's length and no name's byte for the first name.
  "switch-chars|$P|1|printing|s/match key.len() {/match key.chars().count() {/"
  "switch-rest|$P|1|printing|s/\"            _ => u32::MAX,.n        }\"/\"            _ => 0u32,\\\\n        }\"/"
  # A wrong answer of the support module.
  "rest-dropped|$R|1|printing|s/^    if n >= v.len() {/    if n > 0 {/"
  "fewest|$R|1|printing|s/(s.len() as u64).div_ceil(4)/(s.len() as u64).div_ceil(2)/"
  # The name table (round 81), which since round 83 the table form alone walks
  # (designs `bt` and `pt`; the others find a name by its switch, whose controls
  # are `switch-*` and `pn-switch`): a name over 16 bytes taken for another of
  # its length whose first and last eight bytes it shares (the long comparison
  # dropped); names of four to seven bytes read by their first four alone
  # (one length class of `KeyHead::of`, which the generator's table, the
  # lookup and the trees' own evaluator read: the trees differ too, so it is
  # caught by deciding). The differential's `wide` part holds such names past
  # eight in an object (`codegen-tests/diff/mod.rs`, `WIDE_KEYS`).
  "table-long|$R|1|printing|s/(k.len <= 16 || self.names\[i\] == key)/true/"
  "head-short|$R|1|deciding|s/^                u64::from(u32::from_le_bytes(\*t)),/                u64::from(u32::from_le_bytes(*h)),/"
  # `uniqueItems` by hash (round 79): a 64-bit integer's key its bits, not its
  # `f64`'s (`1` and `1.0` apart; the differential sees it, as generated code
  # alone runs the support module); an object's hash its members' order (only
  # the support test's objects past 16 items, members in another order).
  "hash-int|$R|1|printing|s/^        Some(i) => i as f64,/        Some(i) => f64::from_bits(i as u64),/"
  "hash-order|$R|1|tests|s/sum = sum.wrapping_add(mix(text_hash(k), item_hash(y)));/sum = mix(sum, mix(text_hash(k), item_hash(y)));/"
  # `multipleOf` by a prepared divisor (round 79): a decimal's exponent one
  # off; a float's exponent against the divisor's one off; a float with a
  # fraction taken as an integer's multiple. The support module's faults show
  # as printing: the tree's evaluator decides by the library's own routines.
  "mult-dec|$D|1|deciding|s/Ok(m) => Divisor::Dec(m, e),/Ok(m) => Divisor::Dec(m, e + 1),/"
  "mult-float|$R|1|printing|s/let d = i64::from(fe) - i64::from(e);/let d = i64::from(fe) - i64::from(e) + 1;/"
  "mult-frac|$R|1|printing|s/(None, Num::Float(f)) if f.fract() != 0.0 => false,/(None, Num::Float(f)) if f.fract() != 0.0 => true,/"
  # A wrong report: the runtime asked with other options, or not where it
  # must be, or made from other documents, another root or another dialect.
  # (Of another root or documents the verdicts are wrong too that are the
  # runtime's, those near the depth bound and of a dynamic scope; the
  # differential names no dialect.)
  "options|$M|1|reports|s/runtime().validate_with(instance, opts)/runtime().validate_with(instance, rt::Options::default())/"
  "first-only|$M|1|reports|s/self.validate_with(instance, rt::Options::default())/self.validate_with(instance, rt::Options { all_errors: false, formats: false })/"
  "formats-lost|$M|1|reports|s/if OWN \&\& !opts.formats \&\& verdict(instance)/if OWN \&\& verdict(instance)/"
  "always-valid|$M|1|reports|s/if OWN \&\& !opts.formats \&\& verdict(instance)/if OWN \&\& !opts.formats/"
  "root|$M|1|printing|s/rt::runtime_registry(BUNDLED, DOCS)), ROOT, DIALECT)/rt::runtime_registry(BUNDLED, DOCS)), 0, DIALECT)/"
  "document|$R|1|printing|s/^    registry(bundled, docs)$/    registry(bundled, \&docs[usize::from(docs.len() > 1)..])/"
  "dialect|$R|1|tests|s/^    compile(reg, root, dialect)$/    compile(reg, root, dialect.and(None))/"
  # Each of step 10.5's fixes undone: the module does not build. An `enum`'s
  # values are written once; undone for its strings that does no harm since
  # step 10.5c (a chain of `==` compares twice and finds the first, in a switch
  # too), so no check could catch it and it is no control.
  "unfix-int128|$P|1|build|/^impl Put for i128/,/^}/ s/            i => w.mark(/            i if i == i64::MIN.into() => w.mark(\"i64::MIN\"), i => w.mark(/"
  "ints-twice|$D|1|build|s/ints: ints.filter(|_| !numbers.is_empty()).map(distinct),/ints: ints.filter(|_| !numbers.is_empty()),/"
  "unfix-bounds|$D|1|build|s/(Rel::Le, i64::MAX) | (Rel::Ge, i64::MIN) => IntTest::Const(true),/(Rel::Le, i64::MAX) | (Rel::Ge, i64::MIN) if false => IntTest::Const(true),/"
  "literal-bidi|$P|1|build|s/^            '.u{202a}'..='.u{202e}' | '.u{2066}'..='.u{2069}' => {$/            _ if false => {/"
)

names=("$@")
if [ ${#names[@]} -eq 0 ]; then
  for c in "${CONTROLS[@]}"; do names+=("${c%%|*}"); done
fi

one() {
  local name=$1 spec="" c
  for c in "${CONTROLS[@]}"; do [ "${c%%|*}" = "$name" ] && spec=$c; done
  [ -n "$spec" ] || { echo "$name: no such control" >> "$out/controls.txt"; return; }
  IFS='|' read -r _ file lines meant script <<< "$spec"
  local d=$out/$name
  rm -rf "$d"
  mkdir -p "$d/json-schema-check"
  (cd "$root" && cp -r Cargo.toml Cargo.lock rust-toolchain.toml src metaschemas "$d/json-schema-check/" \
     && mkdir -p "$d/json-schema-check/codegen-tests" "$d/json-schema-check/tests" \
     && cp -r tests/shared "$d/json-schema-check/tests/" \
     && cp -r codegen-tests/Cargo.toml codegen-tests/Cargo.lock codegen-tests/*.rs codegen-tests/schemas \
          codegen-tests/src codegen-tests/tests codegen-tests/diff codegen-tests/pinned "$d/json-schema-check/codegen-tests/")
  ln -s "$(realpath "$root/data")" "$d/json-schema-check/data"
  sed -i "$script" "$d/json-schema-check/$file"
  local changed
  changed=$(diff "$root/$file" "$d/json-schema-check/$file" | grep -c '^>')
  if [ "$changed" != "$lines" ]; then
    echo "$name: the break changed $changed lines, not $lines: not run" >> "$out/controls.txt"
    return
  fi
  diff "$root/$file" "$d/json-schema-check/$file" > "$d/break.diff"
  local log=$d/test.log by how="" only=()
  [ -z "${JSC_CG_DIFF:-}" ] || only=(--test diff)
  if ! (cd "$d/json-schema-check/codegen-tests" && cargo build --release --locked --tests \
        --target-dir "$d/target") > "$log" 2>&1; then
    if grep -q 'does not read back' "$log"; then
      by=reading how=$(grep -m1 -o 'does not read back.*' "$log")
    else
      by=build how=$(grep -m1 -E '^error' "$log")
    fi
  elif (cd "$d/json-schema-check/codegen-tests" && cargo test --release --locked \
        --target-dir "$d/target" --no-fail-fast "${only[@]}" -- --nocapture --skip pinned_sources) >> "$log" 2>&1; then
    by="NOT CAUGHT"
  else
    # The differential's two halves, over its parts (a break may end it
    # before its total: a function that calls itself for ever).
    local halves reports
    reports=$(grep -oE '^diff .*@.*reports [0-9]+' "$log" | awk '{ r += $NF } END { print r + 0 }')
    halves=$(grep -oE '^diff .*@.*deciding [0-9]+, printing [0-9]+' "$log" | awk '{ p += $NF; sub(/,$/, "", $(NF - 2)); d += $(NF - 2) }
      END { printf "deciding %d, printing %d", d, p }')
    case $halves in
      "deciding 0, printing 0") [ "$reports" = 0 ] && by=tests || by=reports ;;
      *", printing 0") by=deciding ;;
      "deciding 0,"*) by=printing ;;
      *) by="deciding and printing" ;;
    esac
    how=$(grep -E '^test [a-z0-9_:]+ \.\.\. FAILED|^     Running|error: test failed' "$log" \
      | awk '/Running/ { t = $2 } /FAILED/ { print t ": " $2 }' | sort -u | tr '\n' ' ')
    how+="disagreements: $halves, reports $reports"
  fi
  if [ "$by" = "$meant" ]; then by="caught by $by"; else by="NOT AS MEANT (by $meant): $by"; fi
  [ "$by" != "NOT AS MEANT (by $meant): NOT CAUGHT" ] || by="NOT CAUGHT"
  echo "$name: $by${how:+ ($how)}" >> "$out/controls.txt"
  rm -rf "$d/target"
}

# One control, in a process of its own (`--one`), PARALLEL at a time.
if [ "${names[0]}" = --one ]; then
  one "${names[1]}"
  exit 0
fi
: > "$out/controls.txt"
printf '%s\n' "${names[@]}" | xargs -P "$par" -n 1 "$0" "$out" "$par" --one
sort "$out/controls.txt"
! grep -q 'NOT CAUGHT\|NOT AS MEANT\|not run\|no such' "$out/controls.txt"
