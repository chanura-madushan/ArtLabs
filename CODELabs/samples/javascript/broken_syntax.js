// EXPECT: error on line 2 - Unexpected token '{'
function greet(name {
  console.log("Hi " + name);
}
greet("Ada");
