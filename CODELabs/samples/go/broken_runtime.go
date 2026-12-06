package main

import "fmt"

// EXPECT after F5: line 9 marked - panic: integer divide by zero
func main() {
	zero := 0
	fmt.Println("start")
	fmt.Println(10 / zero)
}
