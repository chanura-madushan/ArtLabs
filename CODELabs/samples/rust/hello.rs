use std::collections::HashMap;

trait Shape {
    fn area(&self) -> f64;
}

struct Rect { w: f64, h: f64 }

impl Shape for Rect {
    fn area(&self) -> f64 { self.w * self.h }
}

fn main() {
    println!("Hello, Rust!");
    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Rect { w: 2.0, h: 3.5 })];
    for s in &shapes {
        println!("area = {:.2}", s.area());
    }
    let mut counts: HashMap<char, usize> = HashMap::new();
    for c in "hello world".chars().filter(|c| c.is_alphabetic()) {
        *counts.entry(c).or_insert(0) += 1;
    }
    println!("l appears {} times", counts[&'l']);
}
