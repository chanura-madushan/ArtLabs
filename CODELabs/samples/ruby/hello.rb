$stdout.sync = true
class Greeter
  def initialize(name)
    @name = name
  end

  def hello
    "Hello, #{@name}!"
  end
end

puts Greeter.new("Ruby").hello
[1, 2, 3].each { |n| puts "#{n} squared is #{n * n}" }
