// Stand-in for Codex's coach4-datagen.exe in the dashboard's CI test: writes
// checkpoint.json as games finish, and on Ctrl+C stops new games, "drains"
// for a second, writes stats.json and COMPLETE and removes INCOMPLETE, like
// the real generator. It deliberately ignores the STOP file, so the test
// proves the Ctrl+C path. Built with Add-Type -OutputType ConsoleApplication.
using System;
using System.IO;
using System.Threading;
public static class FakeDatagen {
    static volatile bool stop = false;
    public static int Main() {
        string outDir = Environment.GetEnvironmentVariable("FAKE_DATAGEN_OUT");
        Console.CancelKeyPress += (s, e) => { e.Cancel = true; stop = true; Console.WriteLine("Ctrl+C: stopping new games; finishing in-flight games and flushing."); };
        Console.WriteLine("DATAGEN_READY: fake generator; press Ctrl+C to drain.");
        long games = 0, positions = 0;
        DateTime start = DateTime.UtcNow;
        while (!stop && (DateTime.UtcNow - start).TotalMinutes < 10) {
            Thread.Sleep(300);
            games++; positions += 77;
            double secs = (DateTime.UtcNow - start).TotalSeconds;
            string cp = "{\"counts\":{\"games\":" + games + ",\"positions\":" + positions + ",\"dedupe_skipped\":" + (games / 10) + ",\"weighted_rows\":" + (positions * 2) + "},\"lengths\":[0,0,0,0],\"next_game_id\":" + (games + 1) + ",\"generation_seconds\":" + secs.ToString(System.Globalization.CultureInfo.InvariantCulture) + "}";
            File.WriteAllText(Path.Combine(outDir, "checkpoint.json.tmp"), cp);
            File.Copy(Path.Combine(outDir, "checkpoint.json.tmp"), Path.Combine(outDir, "checkpoint.json"), true);
            if (games % 10 == 0) Console.WriteLine("DATAGEN_PROGRESS positions=" + positions + " games=" + games + " deduped=" + (games / 10));
        }
        Thread.Sleep(1000);
        File.WriteAllText(Path.Combine(outDir, "stats.json"), "{\"complete\":true}");
        File.WriteAllText(Path.Combine(outDir, "COMPLETE"), "Gracefully completed.\n");
        File.Delete(Path.Combine(outDir, "INCOMPLETE"));
        Console.WriteLine("=== COACH4 DATAGEN FINAL SUMMARY ===");
        return 0;
    }
}
