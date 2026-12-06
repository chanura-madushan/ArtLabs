# EXPECT after F5: line 4 marked - ZeroDivisionError
$stdout.sync = true
puts "start"
puts 1 / 0
