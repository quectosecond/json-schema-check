// The differential's pattern differences (bench/examples/differential/), judged
// by a third engine: V8, through Node.js, with the `u` flag. Each entry of a
// batch's "patterns" is [pattern, instance as JSON or null, json-schema-check's
// answer, jsonschema's]; null for an answer is a refusal, and an instance of
// null means that only taking the pattern is compared.
//   node bench/differential_v8.mjs OUT...
import { readdirSync, readFileSync } from "node:fs";
const n = { "json-schema-check": 0, jsonschema: 0 };
const shown = [];
for (const d of process.argv.slice(2))
  for (const f of readdirSync(d).filter((f) => f.endsWith(".json")))
    for (const [p, i, ours, theirs] of JSON.parse(readFileSync(`${d}/${f}`)).patterns ?? []) {
      let v8 = null;
      try {
        const r = new RegExp(p, "u");
        const s = i === null ? null : JSON.parse(i);
        v8 = i === null || typeof s !== "string" || r.test(s);
      } catch {}
      const side = v8 === ours ? "json-schema-check" : v8 === theirs ? "jsonschema" : "neither";
      n[side] = (n[side] ?? 0) + 1;
      if (side !== "json-schema-check") shown.push(JSON.stringify([side, p, i, ours, theirs]));
    }
console.log("V8 sides with:", n);
for (const s of new Set(shown)) console.log(s);
