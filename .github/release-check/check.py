# Uses the installed Python package. The other files here do the same in their languages.
from kaycue import KayCue

kaycue = KayCue(tables={"T": {"columns": {"id": "long"}}})
query = kaycue.for_user(tables={"T": {"where": {"id": 42}}}).compile("T", "postgres")
assert query.params == (42,), query
print("Python works.")
