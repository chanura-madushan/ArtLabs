// Type your answer in the box at the bottom of the Output panel
const readline = require("readline");
const rl = readline.createInterface({ input: process.stdin, output: process.stdout });
rl.question("Your name? ", (name) => {
  console.log(`Hello, ${name}!`);
  rl.close();
});
