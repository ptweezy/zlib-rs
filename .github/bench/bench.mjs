// Times the wasm module's run_braid and run_fold in Node: best of 7 batches of at least 40 ms.
import { readFileSync } from "node:fs";
const SIZES = [384, 512, 576, 640, 704, 768, 896, 1024, 1152, 1280, 1408, 1536, 2048, 4096, 16384, 65536, 1048576];
const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]), {});
const x = instance.exports;
console.log("mismatches against the bytewise CRC: " + x.mismatches());
function best(f, len) {
  let iters = 1;
  for (;;) { const t = performance.now(); f(len, iters); if (performance.now() - t > 40) break; iters *= 2; }
  let b = Infinity;
  for (let k = 0; k < 7; k++) { const t = performance.now(); f(len, iters); b = Math.min(b, (performance.now() - t) * 1e6 / iters); }
  return b;
}
// Warm up the JIT tiers before the first cell.
for (const f of [x.run_braid, x.run_fold]) for (let k = 0; k < 2000; k++) f(4096, 1);
console.log("    bytes  braid ns   fold ns  fold x");
for (const len of SIZES) {
  const a = best(x.run_braid, len), b = best(x.run_fold, len);
  console.log(String(len).padStart(9) + a.toFixed(1).padStart(10) + b.toFixed(1).padStart(10) + ((a / b).toFixed(2) + "x").padStart(8));
}
