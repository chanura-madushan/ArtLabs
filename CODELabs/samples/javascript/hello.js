// Classes, loops, array methods
class Counter {
  constructor() { this.n = 0; }
  inc() { return ++this.n; }
}
const c = new Counter();
for (let i = 0; i < 3; i++) console.log("count", c.inc());
console.log([1, 2, 3, 4].map((x) => x * x).filter((x) => x > 4));
console.log(`Done at ${new Date().toISOString()}`);
