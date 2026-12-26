package kaycue;

import com.dylibso.chicory.runtime.Instance;
import com.dylibso.chicory.runtime.Memory;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonNull;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.google.gson.JsonPrimitive;
import java.nio.charset.StandardCharsets;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.locks.ReentrantLock;
import kaycue.internal.Core;

/**
 * Holds the schema. Create one when the application starts, and reuse it.
 *
 * <p>It is safe to use from several threads. They take turns, because the core handles one message at a time.
 * If a thread is interrupted, its calls fail with an unchecked exception. This does not affect other threads.
 */
public final class KayCue {
    private static final long MAX_ROWS = 0xFFFF_FFFFL;

    private final JsonObject setSchema = request("setSchema");
    private final ReentrantLock lock = new ReentrantLock();

    /** Holds the schema. The lock protects it. It is null after a failure, and the next call starts a new one. */
    private Instance instance;

    /**
     * Checks the schema.
     *
     * @param tables the tables, by the names that queries use
     * @throws KayCueConfigException if the schema is not valid
     */
    public KayCue(Map<String, Table> tables) {
        if (tables == null) {
            throw new KayCueConfigException("The tables are null.");
        }
        JsonArray list = new JsonArray();
        tables.forEach((name, table) -> {
            if (table == null) {
                throw new KayCueConfigException("The table '" + name + "' is null.");
            }
            list.add(table.toWire(name));
        });
        setSchema.add("tables", list);
        call(request("sessionSetup", "dialect", new JsonPrimitive(Dialect.POSTGRES.wireName)));
    }

    /**
     * Applies one user's access rules, without a limit on the number of rows. This is cheap enough to call for each
     * request.
     *
     * @param tables the tables that the user can query. Every other table looks as if it does not exist.
     * @throws KayCueConfigException if a rule is not valid
     */
    public UserQueries forUser(Map<String, Access> tables) {
        return forUser(tables, JsonNull.INSTANCE);
    }

    /**
     * Applies one user's access rules. This is cheap enough to call for each request.
     *
     * @param tables the tables that the user can query. Every other table looks as if it does not exist.
     * @param maxRows the most rows that any query can return
     * @throws KayCueConfigException if a rule is not valid
     */
    public UserQueries forUser(Map<String, Access> tables, long maxRows) {
        if (maxRows < 0 || maxRows > MAX_ROWS) {
            throw new KayCueConfigException("'maxRows' must be from 0 to " + MAX_ROWS + ".");
        }
        return forUser(tables, new JsonPrimitive(maxRows));
    }

    private UserQueries forUser(Map<String, Access> tables, JsonElement maxRows) {
        if (tables == null) {
            throw new KayCueConfigException("The access rules are null.");
        }
        JsonArray access = new JsonArray();
        tables.forEach((table, rule) -> {
            if (rule == null) {
                throw new KayCueConfigException("The access rule for '" + table + "' is null.");
            }
            access.add(rule.toWire(table));
        });
        call(request("checkAccess", "access", access));
        return new UserQueries(this, access, maxRows);
    }

    /** The statement that must run once on each new database connection. For SQLite, it does nothing. */
    public String sessionSetup(Dialect dialect) {
        Objects.requireNonNull(dialect, "dialect");
        return call(request("sessionSetup", "dialect", new JsonPrimitive(dialect.wireName))).get("sql").getAsString();
    }

    static JsonObject request(String method) {
        JsonObject request = new JsonObject();
        request.addProperty("method", method);
        return request;
    }

    static JsonObject request(String method, String field, JsonElement value) {
        JsonObject request = request(method);
        request.add(field, value);
        return request;
    }

    JsonObject call(JsonObject request) {
        lock.lock();
        try {
            Instance current = instance;
            // If anything below fails, the state of the instance is unknown, and it is not used again.
            instance = null;
            if (current == null) {
                current = Instance.builder(Core.load()).withMachineFactory(Core::create).build();
                checkConfig(send(current, setSchema));
            }
            JsonObject response = send(current, request);
            instance = current;
            return checkConfig(response);
        } finally {
            lock.unlock();
        }
    }

    private static JsonObject checkConfig(JsonObject response) {
        if (response.has("configError")) {
            throw new KayCueConfigException(response.get("configError").getAsString());
        }
        return response;
    }

    private static JsonObject send(Instance instance, JsonObject request) {
        byte[] bytes = request.toString().getBytes(StandardCharsets.UTF_8);
        int address = unsigned(instance.export("kaycue_reserve").apply(bytes.length)[0]);
        Memory memory = instance.memory();
        memory.write(address, bytes);
        int length = unsigned(instance.export("kaycue_call").apply()[0]);
        byte[] response = memory.readBytes(unsigned(instance.export("kaycue_response").apply()[0]), length);
        return JsonParser.parseString(new String(response, StandardCharsets.UTF_8)).getAsJsonObject();
    }

    /** Reads an unsigned 32-bit integer. It fails for 2 GB or more, which is more memory than Chicory supports. */
    private static int unsigned(long value) {
        return Math.toIntExact(value & 0xFFFF_FFFFL);
    }
}
