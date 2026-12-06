#include <iostream>
#include <string>
#include <vector>

int main() {
    std::cout << std::unitbuf;  // show output immediately
    std::vector<std::string> langs = {"C++", "Rust", "Go"};
    for (const auto& l : langs) std::cout << "Hello from " << l << "\n";
    return 0;
}
