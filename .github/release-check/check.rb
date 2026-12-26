require "kaycue"

schema = KayCue::Schema.new(tables: { T: { columns: { id: :long } } })
query = schema.for_user(tables: { T: { where: { id: 42 } } }).compile("T", "postgres")
raise query.inspect unless query.params == [42]

puts "Ruby works."
