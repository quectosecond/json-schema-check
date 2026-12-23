#!/usr/bin/env bash
# A pad of the generated validators' build: the same behaviour, the functions
# placed elsewhere (README.md, "The noise and the baseline"; METRICS.md, round
# 78). In place of `cg-sets` as GEN for `build.sh <machine> codegen`:
#
#   PAD=<1 to 6> CG_SETS=<the tree's cg-sets> GEN=$PWD/jscg_pad.sh ./build.sh <machine> codegen
#
# It lets cg-sets write the modules and puts dead functions between their
# functions, each kept by a `#[used]` static and called by nothing. How many,
# how large and where is a hash of PAD, the module and the function's place, so
# that a pad of the code before a change and one of the code after it are the
# same kind of change to both. PAD=0 adds nothing.
set -euo pipefail
"${CG_SETS:?names the cg-sets that writes the modules}" "$@"
[ "${PAD:?is 0 to 6}" = 0 ] || perl - "$PAD" "$2" <<'PERL'
use strict; use warnings;
my ($seed, $dir) = @ARGV;
# One function in how many gets a dead one before it, and the most steps of a
# dead one (a step is about 20 bytes).
my %kind = (1 => [6, 12], 2 => [40, 120], 3 => [3, 4], 4 => [12, 40], 5 => [2, 8], 6 => [100, 300]);
my ($odds, $most) = @{ $kind{$seed} // die "PAD is 0 to 6\n" };
sub h {
  my $x = 2166136261;
  $x = (($x ^ ord) * 16777619) & 0xffffffff for split //, join "/", @_;
  $x ^= $x >> 15; $x = ($x * 2246822519) & 0xffffffff;
  return $x ^ ($x >> 13);
}
my ($n, $files) = (0, 0);
for my $p (sort glob "$dir/m*.rs") {
  my ($m) = $p =~ m{([^/]+)\.rs$};
  open my $f, '<', $p or die "$p: $!"; my @l = <$f>; close $f;
  my (@o, $k);
  for my $i (0 .. $#l) {
    if ($l[$i] =~ /^\s*#\[inline(?:\((?:never|always)\))?\]$/
        && ($l[$i + 1] // '') =~ /^\s*(?:pub(?:\([a-z]+\))? )?fn [a-z]+\d+\(/) {
      $k++;
      if (h($seed, $m, $k) % $odds == 0) {
        my $steps = 1 + h($seed, $m, $k, "s") % $most; $n++;
        push @o, "#[inline(never)]\nfn pad$k(x: u64) -> u64 {\n    let mut y = x;\n",
          (map { sprintf "    y = ::std::hint::black_box(y ^ 0x%x);\n", h($seed, $m, $k, $_) } 1 .. $steps),
          "    y\n}\n", "#[used]\nstatic PAD$k: fn(u64) -> u64 = pad$k;\n";
      }
    }
    push @o, $l[$i];
  }
  open my $g, '>', $p or die "$p: $!"; print $g @o; close $g; $files++;
}
print "pad $seed: $n dead functions in $files modules\n";
PERL
