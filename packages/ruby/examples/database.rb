# frozen_string_literal: true

# Opens a connection that is set up the way KayCue needs. Each class shows how to run a query with one driver.
# A real application uses a connection pool, and does this setup for each new connection.
require "uri"

class SqliteDatabase
  def initialize(path)
    require "sqlite3"
    @connection = SQLite3::Database.new(path, results_as_hash: true)
    # Stop slow queries after 5 seconds, because a valid query can still be expensive.
    @connection.statement_timeout = 5000
  end

  def dialect = "sqlite"
  def execute(sql) = @connection.execute(sql)
  def run(compiled) = @connection.execute(compiled.sql, compiled.params)
  def close = @connection.close
end

class PostgresDatabase
  def initialize(url, schema)
    require "pg"
    @connection = PG.connect(url, client_encoding: "UTF8")
    # Without this, some datetimes would use the server's time zone.
    @connection.exec(schema.session_setup("postgres"))
    @connection.exec("SET statement_timeout = 5000")
    # Return Integer, Float, Time, true, and false. Without this, every value is a String.
    @connection.type_map_for_results = PG::BasicTypeMapForResults.new(@connection)
  end

  def dialect = "postgres"
  def execute(sql) = @connection.exec(sql)
  def run(compiled) = @connection.exec_params(compiled.sql, compiled.params).to_a
  def close = @connection.close
end

class MysqlDatabase
  def initialize(url, schema)
    require "mysql2"
    uri = URI(url)
    @connection = Mysql2::Client.new(
      host: uri.host,
      port: uri.port || 3306,
      username: URI.decode_uri_component(uri.user || ""),
      password: URI.decode_uri_component(uri.password || ""),
      database: uri.path.delete_prefix("/"),
      encoding: "utf8mb4",
      # Read datetimes as UTC. The default is the time zone of this machine.
      database_timezone: :utc,
      application_timezone: :utc,
    )
    @connection.query(schema.session_setup("mysql"))
    @connection.query("SET max_execution_time = 5000")
  end

  def dialect = "mysql"
  def execute(sql) = @connection.query(sql)

  # A prepared statement binds the values. `query` cannot do that.
  def run(compiled)
    statement = @connection.prepare(compiled.sql)
    statement.execute(*compiled.params).to_a
  ensure
    statement&.close
  end

  def close = @connection.close
end

def open_database(url, schema)
  case url
  when /\Asqlite:/ then SqliteDatabase.new(url.delete_prefix("sqlite:"))
  when /\Apostgres/ then PostgresDatabase.new(url, schema)
  when /\Amysql:/ then MysqlDatabase.new(url, schema)
  else raise ArgumentError, "The address must start with sqlite:, postgres://, or mysql://."
  end
end
