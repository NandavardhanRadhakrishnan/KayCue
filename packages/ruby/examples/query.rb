# frozen_string_literal: true

# Runs KQL queries against a real database. By default, this is SQLite in memory. To use another
# database, set DATABASE_URL to a sqlite:, postgres://, or mysql:// address.
# It creates the table kaycue_example, and removes it at the end.
require "kaycue"
require_relative "database"

# 1. Describe the tables once, when the application starts.
SCHEMA = KayCue::Schema.new(
  tables: {
    Events: {
      source: "kaycue_example",
      columns: { tenant_id: :long, id: :long, level: :string, created_at: :datetime, duration: :real },
    },
  },
)
db = open_database(ENV.fetch("DATABASE_URL", "sqlite::memory:"), SCHEMA)

# 2. Decide what the current user may read. A real application takes this from the login session.
user = SCHEMA.for_user(
  tables: { Events: { where: { tenant_id: 42 }, hide: [:tenant_id] } },
  max_rows: 1000,
)

# 3. Translate and run what the user typed.
run_kql = lambda do |query|
  puts "\n> #{query}"
  db.run(user.compile(query, db.dialect)).each { |row| puts "  #{row}" }
rescue KayCue::KqlError => e
  e.diagnostics.each do |error|
    puts "  #{' ' * error.span.begin}#{'^' * [1, error.span.size].max} #{error.message}"
  end
end

timestamp = { "postgres" => "timestamptz", "mysql" => "datetime(6)", "sqlite" => "text" }[db.dialect]
puts "Using #{db.dialect}."
db.execute("CREATE TABLE kaycue_example (tenant_id bigint, id bigint, level varchar(20), created_at #{timestamp}, " \
           "duration double precision)")
begin
  db.execute("INSERT INTO kaycue_example VALUES " \
             "(42, 1, 'error', '2024-01-01 10:05:00', 1.5), (42, 2, 'info', '2024-01-01 10:40:00', 0.2), " \
             "(42, 3, 'Error', '2024-01-01 11:10:00', 2.5), (7, 4, 'error', '2024-01-01 11:20:00', 9)")

  run_kql.call("Events | where level =~ 'error' | sort by duration")
  run_kql.call("Events | summarize count(), avg(duration) by hour = bin(created_at, 1h) | sort by hour asc")
  run_kql.call("Events | where levl == 'error'")
  run_kql.call("Events | where tenant_id == 7")

  # 4. Help the user type. An editor sends the text and the cursor position.
  text = "Events | where le"
  items = user.complete(text, text.length).items
  puts "\nSuggestions after \"#{text}\": #{items.map { |item| "#{item.label} (#{item.detail})" }.join(', ')}"
ensure
  db.execute("DROP TABLE kaycue_example")
  db.close
end
