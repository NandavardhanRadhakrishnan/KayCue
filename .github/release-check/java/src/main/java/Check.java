import java.util.List;
import java.util.Map;
import kaycue.*;

public class Check {
    public static void main(String[] args) {
        KayCue kaycue = new KayCue(Map.of("T", new Table().column("id", ColumnType.LONG)));
        CompiledQuery query = kaycue.forUser(Map.of("T", Access.where("id", 42))).compile("T", Dialect.POSTGRES);
        if (!query.params().equals(List.of(42L))) {
            throw new IllegalStateException(query.sql());
        }
        System.out.println("Java works.");
    }
}
