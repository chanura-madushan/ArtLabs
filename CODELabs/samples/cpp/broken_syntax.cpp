// EXPECT: error on line 5 - 'undefined_var' was not declared in this scope
#include <iostream>
int main() {
    std::cout << "start\n";
    std::cout << undefined_var << "\n";
    return 0;
}
