// Command query runs KQL queries against a real database. By default, this is SQLite in memory.
// To use another database, set DATABASE_URL to a sqlite:, postgres://, or mysql:// address.
// It creates the table kaycue_example, and removes it at the end.
package main

import (
	"cmp"
	"context"
	"database/sql"
	"errors"
	"fmt"
	"log"
	"os"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/NandavardhanRadhakrishnan/KayCue/packages/go"
	"github.com/NandavardhanRadhakrishnan/KayCue/packages/go/examples/database"
)

func main() {
	if err := run(cmp.Or(os.Getenv("DATABASE_URL"), "sqlite::memory:")); err != nil {
		log.Fatal(err)
	}
}

func run(address string) error {
	// 1. Describe the tables once, when the application starts.
	k, err := kaycue.New(map[string]kaycue.Table{
		"Events": {
			Source: []string{"kaycue_example"},
			Columns: []kaycue.Column{
				{Name: "tenant_id", Type: kaycue.Long},
				{Name: "id", Type: kaycue.Long},
				{Name: "level", Type: kaycue.String},
				{Name: "created_at", Type: kaycue.DateTime},
				{Name: "duration", Type: kaycue.Real},
			},
		},
	})
	if err != nil {
		return err
	}
	db, dialect, err := database.Open(address, k)
	if err != nil {
		return err
	}
	defer db.Close()

	// 2. Decide what the current user may read. A real application takes this from the login session.
	user, err := k.ForUser(map[string]kaycue.AccessRule{
		"Events": kaycue.Where(kaycue.Equals("tenant_id", 42)).Hide("tenant_id"),
	}, kaycue.MaxRows(1000))
	if err != nil {
		return err
	}

	fmt.Printf("Using %s.\n", dialect)
	timestamp := map[kaycue.Dialect]string{kaycue.Postgres: "timestamptz", kaycue.MySQL: "datetime(6)", kaycue.SQLite: "text"}[dialect]
	if _, err := db.Exec(`CREATE TABLE kaycue_example
		(tenant_id bigint, id bigint, level varchar(20), created_at ` + timestamp + `, duration double precision)`); err != nil {
		return err
	}
	defer db.Exec("DROP TABLE kaycue_example")
	if _, err := db.Exec(`INSERT INTO kaycue_example VALUES
		(42, 1, 'error', '2024-01-01 10:05:00', 1.5), (42, 2, 'info', '2024-01-01 10:40:00', 0.2),
		(42, 3, 'Error', '2024-01-01 11:10:00', 2.5), (7, 4, 'error', '2024-01-01 11:20:00', 9)`); err != nil {
		return err
	}

	// 3. Translate and run what the user typed.
	for _, query := range []string{
		"Events | where level =~ 'error' | sort by duration",
		"Events | summarize count(), avg(duration) by hour = bin(created_at, 1h) | sort by hour asc",
		"Events | where levl == 'error'",
		"Events | where tenant_id == 7",
	} {
		fmt.Printf("\n> %s\n", query)
		if err := runKQL(db, user, query, dialect); err != nil {
			return err
		}
	}

	// 4. Help the user type. An editor sends the text and the cursor position.
	text := "Events | where le"
	found, err := user.Complete(text, len(text))
	if err != nil {
		return err
	}
	fmt.Printf("\nSuggestions after %q:\n", text)
	for _, item := range found.Items {
		fmt.Printf("  %s (%s)\n", item.Label, item.Detail)
	}
	return nil
}

func runKQL(db *sql.DB, user *kaycue.UserQueries, query string, dialect kaycue.Dialect) error {
	compiled, err := user.Compile(query, dialect)
	var kqlError *kaycue.KQLError
	if errors.As(err, &kqlError) {
		for _, d := range kqlError.Diagnostics {
			before := utf8.RuneCountInString(query[:d.Span.Start])
			width := max(1, utf8.RuneCountInString(query[d.Span.Start:d.Span.End]))
			fmt.Printf("  %s%s %s\n", strings.Repeat(" ", before), strings.Repeat("^", width), d.Message)
		}
		return nil
	}
	if err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	rows, err := db.QueryContext(ctx, compiled.SQL, compiled.Params...)
	if err != nil {
		return err
	}
	defer rows.Close()
	values := make([]any, len(compiled.Columns))
	targets := make([]any, len(values))
	for i, column := range compiled.Columns {
		targets[i] = &values[i]
		fmt.Printf("  %-28s", column.Name)
	}
	fmt.Println()
	for rows.Next() {
		if err := rows.Scan(targets...); err != nil {
			return err
		}
		for _, value := range values {
			switch v := value.(type) {
			case []byte:
				value = string(v)
			case time.Time:
				value = v.UTC().Format(time.RFC3339Nano)
			}
			fmt.Printf("  %-28v", value)
		}
		fmt.Println()
	}
	return rows.Err()
}
