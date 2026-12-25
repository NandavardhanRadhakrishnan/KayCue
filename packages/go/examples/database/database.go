// Package database opens connection pools that are set up the way KayCue needs.
package database

import (
	"context"
	"database/sql"
	"database/sql/driver"
	"fmt"
	"net/url"
	"strings"
	"time"

	"github.com/NandavardhanRadhakrishnan/KayCue/packages/go"
	"github.com/go-sql-driver/mysql"
	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/jackc/pgx/v5/stdlib"
	_ "modernc.org/sqlite"
)

// Open opens a sqlite:, postgres://, or mysql:// address.
func Open(address string, k *kaycue.KayCue) (*sql.DB, kaycue.Dialect, error) {
	scheme, rest, _ := strings.Cut(address, ":")
	switch scheme {
	case "sqlite":
		db, err := OpenSQLite(rest)
		return db, kaycue.SQLite, err
	case "postgres":
		db, err := OpenPostgres(address, k)
		return db, kaycue.Postgres, err
	case "mysql":
		db, err := OpenMySQL(address, k)
		return db, kaycue.MySQL, err
	}
	return nil, "", fmt.Errorf("the database address must start with sqlite:, postgres://, or mysql://")
}

// OpenSQLite opens a file, or ":memory:". SQLite has no setting for a query timeout. Use a
// context with a timeout for each query instead.
func OpenSQLite(file string) (*sql.DB, error) {
	db, err := sql.Open("sqlite", file)
	if err == nil && file == ":memory:" {
		// Each connection would have its own empty database.
		db.SetMaxOpenConns(1)
	}
	return db, err
}

// OpenPostgres uses pgx through database/sql.
func OpenPostgres(address string, k *kaycue.KayCue) (*sql.DB, error) {
	config, err := pgx.ParseConfig(address)
	if err != nil {
		return nil, err
	}
	// Without this, some datetimes would use the server's time zone.
	setup, err := k.SessionSetup(kaycue.Postgres)
	if err != nil {
		return nil, err
	}
	// Stop slow queries, because a valid query can still be expensive.
	config.RuntimeParams["statement_timeout"] = "5000"
	return stdlib.OpenDB(*config, stdlib.OptionAfterConnect(func(ctx context.Context, conn *pgx.Conn) error {
		_, err := conn.Exec(ctx, setup)
		return err
	})), nil
}

// OpenPgxPool uses pgx without database/sql.
func OpenPgxPool(ctx context.Context, address string, k *kaycue.KayCue) (*pgxpool.Pool, error) {
	config, err := pgxpool.ParseConfig(address)
	if err != nil {
		return nil, err
	}
	setup, err := k.SessionSetup(kaycue.Postgres)
	if err != nil {
		return nil, err
	}
	config.ConnConfig.RuntimeParams["statement_timeout"] = "5000"
	config.AfterConnect = func(ctx context.Context, conn *pgx.Conn) error {
		_, err := conn.Exec(ctx, setup)
		return err
	}
	return pgxpool.NewWithConfig(ctx, config)
}

// OpenMySQL takes a mysql:// address, which the driver itself does not understand.
func OpenMySQL(address string, k *kaycue.KayCue) (*sql.DB, error) {
	u, err := url.Parse(address)
	if err != nil {
		return nil, err
	}
	config := mysql.NewConfig()
	config.Net = "tcp"
	config.Addr = u.Host
	config.User = u.User.Username()
	config.Passwd, _ = u.User.Password()
	config.DBName = strings.TrimPrefix(u.Path, "/")
	// Read datetimes as time.Time values in UTC, and not as text.
	config.ParseTime = true
	config.Loc = time.UTC
	// The driver sets these variables on each new connection. The time is in milliseconds.
	config.Params = map[string]string{"max_execution_time": "5000"}
	connector, err := mysql.NewConnector(config)
	if err != nil {
		return nil, err
	}
	setup, err := k.SessionSetup(kaycue.MySQL)
	if err != nil {
		return nil, err
	}
	return sql.OpenDB(setupConnector{connector, setup}), nil
}

// setupConnector runs a statement on each new connection.
type setupConnector struct {
	driver.Connector
	setup string
}

func (c setupConnector) Connect(ctx context.Context) (driver.Conn, error) {
	conn, err := c.Connector.Connect(ctx)
	if err != nil {
		return nil, err
	}
	if _, err := conn.(driver.ExecerContext).ExecContext(ctx, c.setup, nil); err != nil {
		conn.Close()
		return nil, err
	}
	return conn, nil
}
