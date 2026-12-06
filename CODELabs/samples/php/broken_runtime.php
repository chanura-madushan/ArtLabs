<?php
// EXPECT after F5: line 4 marked - DivisionByZeroError
echo "start\n";
echo intdiv(1, 0);
