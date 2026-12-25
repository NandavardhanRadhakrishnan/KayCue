package kaycue

import (
	"database/sql/driver"
	"encoding/json"
	"maps"
	"math"
	"reflect"
	"slices"
	"strconv"
	"time"
)

// AccessRule decides what one user may read in one table. Create it with [Where] or [AllRows].
// The zero value is not a valid rule, and [KayCue.ForUser] rejects it.
type AccessRule struct {
	allRows    bool
	conditions []Condition
	hide       []string
}

// Where allows the rows that meet every condition. Users cannot remove the conditions. At
// least one is required.
func Where(conditions ...Condition) AccessRule {
	return AccessRule{conditions: slices.Clone(conditions)}
}

// AllRows allows every row.
func AllRows() AccessRule {
	return AccessRule{allRows: true}
}

// Hide returns a copy of the rule that also hides columns from the user. Conditions can still
// use them.
func (r AccessRule) Hide(columns ...string) AccessRule {
	r.hide = slices.Concat(r.hide, columns)
	return r
}

// Condition is a mandatory row filter. Create it with [Equals] or [In]. The zero value is not a
// valid condition.
type Condition struct {
	column string
	test   message
	err    error
}

// Equals allows the rows in which a column has a value.
//
// The value must match the column's type. It must be a bool, a string, an integer, or a finite floating-point number, or have a
// type that is based on one of these. For a real column, use a floating-point number. Every
// other value is a mistake that [KayCue.ForUser] reports, including nil and pointers.
func Equals(column string, value any) Condition {
	wire, err := wireValue(value)
	return Condition{column, message{"equals": wire}, err}
}

// In allows the rows in which a column has any of the values, which follow the rules of
// [Equals]. An empty or nil slice matches no rows.
func In[T any](column string, values []T) Condition {
	if _, ok := any(values).([]byte); ok {
		// This is text from a database driver, and not a list of numbers.
		return Condition{column: column, err: configErrorf("[]byte is not supported, so convert the value first")}
	}
	wire := make([]message, len(values))
	for i, value := range values {
		var err error
		if wire[i], err = wireValue(value); err != nil {
			return Condition{column: column, err: err}
		}
	}
	return Condition{column: column, test: message{"in": wire}}
}

func wireValue(value any) (message, error) {
	switch value.(type) {
	case nil:
		// This often means that a user has no tenant.
		return nil, configErrorf("the value is nil")
	case driver.Valuer, time.Duration:
		// A database would not see the underlying value of these types.
		return nil, configErrorf("the type %T is not supported, so convert the value first", value)
	}
	v := reflect.ValueOf(value)
	switch v.Kind() {
	case reflect.Bool:
		return message{"bool": v.Bool()}, nil
	case reflect.String:
		return message{"string": v.String()}, checkText(v.String())
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64:
		return message{"bigInt": strconv.FormatInt(v.Int(), 10)}, nil
	case reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		// The core rejects a value that does not fit in an int64.
		return message{"bigInt": strconv.FormatUint(v.Uint(), 10)}, nil
	case reflect.Float32, reflect.Float64:
		if f := v.Float(); !math.IsNaN(f) && !math.IsInf(f, 0) {
			return message{"number": f}, nil
		}
		return nil, configErrorf("the number is not finite")
	}
	return nil, configErrorf("the value must be a bool, string, integer, or floating-point number, but its type is %T", value)
}

// encodeAccess checks the rules and writes them as JSON.
func encodeAccess(rules map[string]AccessRule) (rawJSON, error) {
	if rules == nil {
		return nil, configErrorf("The access rules are nil.")
	}
	wire := []message{}
	for _, table := range slices.Sorted(maps.Keys(rules)) {
		rule := rules[table]
		if err := checkText(append([]string{table}, rule.hide...)...); err != nil {
			return nil, err
		}
		var rows any = "all"
		if !rule.allRows {
			if len(rule.conditions) == 0 {
				return nil, configErrorf("The access rule for '%s' needs either Where with at least one condition, or AllRows.", table)
			}
			filters := []message{}
			for _, c := range rule.conditions {
				if c.err == nil && c.test == nil {
					c.err = configErrorf("create the condition with Equals or In")
				}
				if c.err == nil {
					c.err = checkText(c.column)
				}
				if c.err != nil {
					return nil, configErrorf("The access rule for '%s': '%s': %v.", table, c.column, c.err)
				}
				filters = append(filters, message{"column": c.column, "test": c.test})
			}
			rows = message{"where": filters}
		}
		wire = append(wire, message{"table": table, "rows": rows, "hide": append([]string{}, rule.hide...)})
	}
	return json.Marshal(wire)
}
