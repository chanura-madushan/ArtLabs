// EXPECT after F5: line 5 marked - panicked: attempt to divide by zero
fn main() {
    let zero = std::env::args().count() as i32 - 1;
    println!("start");
    println!("{}", 10 / zero);
}
