using KayCue;

var kaycue = new KayCueTranslator(new Dictionary<string, TableDefinition> { ["T"] = new([("id", ColumnType.Long)]) });
var user = kaycue.ForUser(new Dictionary<string, AccessRule> { ["T"] = AccessRule.Where([("id", 42)]) });
var query = user.Compile("T", Dialect.Postgres);
if (query.Params is not [42L]) throw new InvalidOperationException(query.Sql);
Console.WriteLine(".NET works.");
