// EXPECT: error on line 3 - mismatched types (and line 4 - cannot find value `y`)
fn main() {
    let x: i32 = "text";
    println!("{}", y);
}
