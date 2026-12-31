using System.IO;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace Todo;

public sealed class Store : IDisposable
{
    private const string Library = "winsqlite3.dll";
    private const int Row = 100;
    private const int Done = 101;
    private nint database;

    public Store(string path)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path))!);
        try
        {
            Check(sqlite3_open16(path, out database));
            Execute("CREATE TABLE IF NOT EXISTS state (id INTEGER PRIMARY KEY, cards TEXT NOT NULL)");
        }
        catch
        {
            Dispose();
            throw;
        }
    }

    public List<Card> Load()
    {
        string? json = Execute("SELECT cards FROM state WHERE id=1");
        if (json == null) return [new Card()];
        var cards = JsonSerializer.Deserialize<List<Card>>(json);
        if (cards is not { Count: > 0 } || cards.Any(card => card?.Items == null))
            throw new InvalidDataException("待办数据格式异常");
        return cards;
    }

    public void Save(List<Card> cards) => Execute("INSERT OR REPLACE INTO state VALUES(1, ?)",
        JsonSerializer.Serialize(cards));

    private string? Execute(string sql, string? data = null)
    {
        Check(sqlite3_prepare16_v2(database, sql, -1, out var statement, 0));
        try
        {
            if (data != null) Check(sqlite3_bind_text16(statement, 1, data, -1, -1));
            int result = sqlite3_step(statement);
            if (result == Row)
                return Marshal.PtrToStringUni(sqlite3_column_text16(statement, 0)) ?? throw new InvalidDataException();
            if (result != Done) Check(result);
            return null;
        }
        finally
        {
            sqlite3_finalize(statement);
        }
    }

    private static void Check(int code)
    {
        if (code != 0) throw new IOException($"SQLite 错误 {code}");
    }

    public void Dispose()
    {
        if (database != 0) sqlite3_close(database);
        database = 0;
    }

    [DllImport(Library, CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern int sqlite3_open16(string path, out nint database);
    [DllImport(Library, CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern int sqlite3_prepare16_v2(nint database, string sql, int bytes, out nint statement, nint tail);
    [DllImport(Library, CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern int sqlite3_bind_text16(nint statement, int index, string value, int bytes, nint destructor);
    [DllImport(Library)] private static extern nint sqlite3_column_text16(nint statement, int column);
    [DllImport(Library)] private static extern int sqlite3_step(nint statement);
    [DllImport(Library)] private static extern int sqlite3_finalize(nint statement);
    [DllImport(Library)] private static extern int sqlite3_close(nint database);
}
